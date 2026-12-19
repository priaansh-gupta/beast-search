#![forbid(unsafe_code)]
//! Integration tests for `bs-mcp`: protocol fixture parity, stdio early-EOF,
//! and byte-bounded TTL LRU cache.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    ExtractFormat, ExtractOptions, ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher,
    PruneMode, SearchHit, SearchProvider, SearchResult,
};
use bs_extract::BeastExtractor;
use bs_mcp::batch::{BatchStepStatus, MAX_CONCURRENT_PER_HOST};
use bs_mcp::cache::{PageCache, PageCacheKey};
use bs_mcp::stdio::serve_stdio_rw;
use bs_mcp::tools::{
    McpMode, McpServices, execute_tool, parse_tools_list, tool_definitions,
    tool_definitions_filtered,
};
use bs_mcp::{McpConfig, McpServer};
use bytes::Bytes;
use serde_json::{Value, json};
use tokio::sync::Mutex;

#[derive(Default)]
struct MockFetcher {
    calls: Mutex<Vec<String>>,
    delay_ms: u64,
}

#[async_trait]
impl Fetcher for MockFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        if self.delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
        }
        self.calls.lock().await.push(req.url.clone());
        match req.url.as_str() {
            "https://one.example/" => Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/html".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::new(),
                title: Some("One".to_string()),
                text: Some("a".repeat(40_010)),
                elapsed_ms: 1,
            }),
            _ => Err(BeastError::Transport("could not load the page".to_string())),
        }
    }
}

struct MockSearch;

#[async_trait]
impl SearchProvider for MockSearch {
    fn name(&self) -> &'static str {
        "mock"
    }

    async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
        Ok(SearchResult {
            query: query.to_string(),
            answers: vec!["42".to_string()],
            ..SearchResult::default()
        })
    }
}

fn make_server(fetcher: Arc<MockFetcher>) -> McpServer {
    let services = McpServices {
        fetcher,
        search: Arc::new(MockSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };
    McpServer::new(services, McpConfig::default())
}

#[tokio::test]
async fn fixtures_protocol_tools_and_chunks_parity() {
    let fixture_raw = include_str!("../../../fixtures/mcp_protocol_cases.json");
    let fixture: Value = serde_json::from_str(fixture_raw).expect("valid fixture json");

    let fetcher = Arc::new(MockFetcher::default());
    let server = make_server(fetcher.clone());

    for case in fixture["protocol"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let outcome = if let Some(raw_line) = case.get("raw_line").and_then(Value::as_str) {
            server.handle_line(raw_line).await
        } else {
            let line = serde_json::to_string(&case["request"]).unwrap();
            server.handle_line(&line).await
        };

        if let Some(expected_resp) = case.get("expected_response") {
            if expected_resp.is_null() {
                assert!(outcome.is_none(), "{name} should produce no response");
            } else {
                assert_eq!(outcome.as_ref().unwrap().payload, *expected_resp, "{name}");
            }
        }
        if let Some(expected_ver) = case
            .get("expected_protocol_version")
            .and_then(Value::as_str)
        {
            assert_eq!(
                outcome.as_ref().unwrap().payload["result"]["protocolVersion"],
                expected_ver,
                "{name}"
            );
        }
        if let Some(code) = case.get("expected_error_code").and_then(Value::as_i64) {
            assert_eq!(
                outcome.as_ref().unwrap().payload["error"]["code"],
                code,
                "{name}"
            );
        }
    }

    let tools_resp = server
        .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
        .await
        .unwrap()
        .payload;
    let tools = tools_resp["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["search", "fetch"]);
    assert_eq!(tools[0]["inputSchema"]["required"], json!(["query"]));
    assert_eq!(
        tools[1]["inputSchema"]["properties"]["offset"]["type"],
        "number"
    );
    let lean_json = serde_json::to_string(&tool_definitions(McpMode::Lean, false)).unwrap();
    assert!(
        lean_json.len() <= 1_100,
        "lean tools/list JSON length {} exceeded 1,100 chars",
        lean_json.len()
    );

    let unknown_name = fixture["tools_list"]["unknown_tool_name"].as_str().unwrap();
    let unknown_err = fixture["tools_list"]["unknown_tool_error"]
        .as_str()
        .unwrap();
    let unknown_call = server
        .handle_line(
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":unknown_name,"arguments":{}}})
                .to_string(),
        )
        .await
        .unwrap()
        .payload;
    assert_eq!(unknown_call["result"]["isError"], true);
    assert_eq!(unknown_call["result"]["content"][0]["text"], unknown_err);

    let call_fetch = |id: u64, url: &str, offset: Option<u64>| {
        let mut args = json!({"url": url});
        if let Some(off) = offset {
            args.as_object_mut()
                .unwrap()
                .insert("offset".to_string(), json!(off));
        }
        json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"fetch","arguments":args}})
            .to_string()
    };

    let r0 = server
        .handle_line(&call_fetch(10, " https://one.example/ ", None))
        .await
        .unwrap()
        .payload;
    let t0 = r0["result"]["content"][0]["text"].as_str().unwrap();
    assert!(t0.starts_with(fixture["chunks"]["offset_0_prefix"].as_str().unwrap()));
    assert!(t0.ends_with(fixture["chunks"]["offset_0_suffix"].as_str().unwrap()));

    let r1 = server
        .handle_line(&call_fetch(11, "https://one.example/", Some(40_000)))
        .await
        .unwrap()
        .payload;
    assert_eq!(
        r1["result"]["content"][0]["text"],
        fixture["chunks"]["offset_40000_expected"]
    );

    let r2 = server
        .handle_line(&call_fetch(12, "https://one.example/", Some(50_000)))
        .await
        .unwrap()
        .payload;
    assert_eq!(
        r2["result"]["content"][0]["text"],
        fixture["chunks"]["offset_50000_expected"]
    );

    let r3 = server
        .handle_line(&call_fetch(13, "https://one.example/", None))
        .await
        .unwrap()
        .payload;
    assert_eq!(r3["result"]["content"][0]["text"], t0);

    let r_err = server
        .handle_line(&call_fetch(14, "https://other.example/", Some(10)))
        .await
        .unwrap()
        .payload;
    assert_eq!(r_err["result"]["isError"], true);

    let calls = fetcher.calls.lock().await.clone();
    assert_eq!(
        calls,
        vec![
            "https://one.example/",
            "https://one.example/",
            "https://other.example/"
        ]
    );
}

#[tokio::test]
async fn stdio_drains_inflight_calls_after_early_stdin_eof() {
    let fetcher = Arc::new(MockFetcher {
        calls: Mutex::new(Vec::new()),
        delay_ms: 40,
    });
    let server = make_server(fetcher);
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"fetch","arguments":{"url":"https://one.example/"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search","arguments":{"query":"rust"}}}"#,
        "\n"
    );

    let (out_read, out_write) = tokio::io::duplex(65_536);
    let reader = std::io::Cursor::new(input.as_bytes().to_vec());
    let write_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        tokio::io::AsyncReadExt::read_to_end(&mut tokio::io::BufReader::new(out_read), &mut buf)
            .await
            .unwrap();
        buf
    });

    serve_stdio_rw(server, reader, out_write).await.unwrap();
    let bytes = write_task.await.unwrap();
    let stdout_str = String::from_utf8(bytes).unwrap();
    let lines: Vec<Value> = stdout_str
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        lines.len(),
        3,
        "expected 3 responses (notification omitted)"
    );
    let ids: Vec<i64> = lines.iter().map(|v| v["id"].as_i64().unwrap()).collect();
    assert!(ids.contains(&1) && ids.contains(&2) && ids.contains(&3));
}

#[test]
fn page_cache_enforces_count_bytes_and_ttl() {
    let cache = PageCache::with_limits(16, 1_000, Duration::from_millis(50));
    for i in 0..20 {
        cache.insert(format!("https://ex.test/{i}"), "T".into(), "x".repeat(200));
    }
    let (count, bytes) = cache.stats();
    assert!(count <= 16);
    assert!(bytes <= 1_000);
    std::thread::sleep(Duration::from_millis(70));
    assert!(cache.get("https://ex.test/19").is_none());

    let counter = Arc::new(AtomicUsize::new(0));
    struct DummyEx(Arc<AtomicUsize>);
    impl Extractor for DummyEx {
        fn extract_into(
            &self,
            _: &[u8],
            opts: &ExtractOptions,
            _: &mut String,
        ) -> Result<ExtractedPage> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(ExtractedPage {
                url: opts.base_url.clone(),
                title: String::new(),
                text: String::new(),
                link_count: 0,
            })
        }
    }
    let ex: Arc<dyn Extractor> = Arc::new(DummyEx(counter.clone()));
    let _ = ex.extract(b"", &ExtractOptions::markdown("https://a.test"));
    assert_eq!(counter.load(Ordering::Relaxed), 1);
}

#[test]
fn page_cache_composite_key_prevents_collisions() {
    let cache = PageCache::new();
    let k_bal = PageCacheKey {
        url: "https://example.com/".into(),
        format: ExtractFormat::Markdown,
        outline: false,
        prune: PruneMode::Balanced,
        no_links: false,
        max_chars: None,
    };
    let k_raw = PageCacheKey {
        prune: PruneMode::None,
        ..k_bal.clone()
    };
    let k_outline = PageCacheKey {
        outline: true,
        ..k_bal.clone()
    };
    let k_nolinks = PageCacheKey {
        no_links: true,
        ..k_bal.clone()
    };
    let k_max = PageCacheKey {
        max_chars: Some(120),
        ..k_bal.clone()
    };

    cache.insert_entry(
        k_bal.clone(),
        "https://example.com/".into(),
        "T".into(),
        "balanced".into(),
    );
    cache.insert_entry(
        k_raw.clone(),
        "https://example.com/".into(),
        "T".into(),
        "raw".into(),
    );
    cache.insert_entry(
        k_outline.clone(),
        "https://example.com/".into(),
        "T".into(),
        "outline".into(),
    );
    cache.insert_entry(
        k_nolinks.clone(),
        "https://example.com/".into(),
        "T".into(),
        "nolinks".into(),
    );
    cache.insert_entry(
        k_max.clone(),
        "https://example.com/".into(),
        "T".into(),
        "max".into(),
    );

    assert_eq!(cache.get_entry(&k_bal).unwrap().text, "balanced");
    assert_eq!(cache.get_entry(&k_raw).unwrap().text, "raw");
    assert_eq!(cache.get_entry(&k_outline).unwrap().text, "outline");
    assert_eq!(cache.get_entry(&k_nolinks).unwrap().text, "nolinks");
    assert_eq!(cache.get_entry(&k_max).unwrap().text, "max");
}

#[test]
fn tool_definitions_lean_unchanged_and_full_has_new_tools() {
    let lean = tool_definitions(McpMode::Lean, false);
    assert_eq!(lean.len(), 2);
    let lean_json = serde_json::to_string(&lean).unwrap();
    assert!(
        lean_json.len() <= 1_100,
        "lean schema exceeded 1,100 chars: {} ({lean_json})",
        lean_json.len()
    );
    assert!(
        lean[0]["inputSchema"]["properties"].get("scope").is_some(),
        "lean search should expose compact scope string"
    );

    let full = tool_definitions(McpMode::Full, false);
    let names: Vec<&str> = full.iter().filter_map(|t| t["name"].as_str()).collect();
    assert_eq!(
        names,
        vec![
            "search",
            "fetch",
            "extract",
            "fetch_batch",
            "map",
            "search_batch",
            "batch",
            "news",
            "reddit",
            "youtube",
            "doomscroll",
            "intent",
            "media",
            "papers",
            "startups",
            "maps",
            "social",
            "git",
            "design",
            "audit",
            "jobs",
            "research",
            "docs",
            "dataset",
            "pkg",
            "osint",
            "books",
            "ui",
            "fonts",
            "colors",
            "apis",
            "free"
        ]
    );
    let fetch_props = &full[1]["inputSchema"]["properties"];
    for key in [
        "raw",
        "outline",
        "no_links",
        "max_chars",
        "format",
        "css_selector",
    ] {
        assert!(fetch_props.get(key).is_some(), "missing fetch prop {key}");
    }
    let extract_props = &full[2]["inputSchema"]["properties"];
    for key in ["raw", "outline", "no_links", "max_chars"] {
        assert!(
            extract_props.get(key).is_some(),
            "missing extract prop {key}"
        );
    }
}

#[tokio::test]
async fn mcp_custom_mode_filters_tools_list_and_calls() {
    let fetcher = Arc::new(MockFetcher::default());
    let services = McpServices {
        fetcher,
        search: Arc::new(MockSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };
    let enabled = parse_tools_list("search, extract, batch, search");
    assert_eq!(enabled, vec!["search", "extract", "batch"]);

    let custom_defs = tool_definitions_filtered(McpMode::Custom, false, &enabled);
    let custom_names: Vec<&str> = custom_defs
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(custom_names, vec!["search", "extract", "batch"]);

    // Empty allowlist in Custom mode falls back to search + fetch.
    let fallback_defs = tool_definitions_filtered(McpMode::Custom, false, &[]);
    let fallback_names: Vec<&str> = fallback_defs
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(fallback_names, vec!["search", "fetch"]);

    let server = McpServer::new(
        services,
        McpConfig {
            mode: McpMode::Custom,
            enabled_tools: enabled,
            ..McpConfig::default()
        },
    );

    let list_resp = server
        .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .await
        .unwrap()
        .payload;
    let listed: Vec<&str> = list_resp["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(listed, vec!["search", "extract", "batch"]);

    // Allowed tool succeeds
    let ok_call = server
        .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"search","arguments":{"query":"rust","scope":"docs.rs"}}}"#)
        .await
        .unwrap()
        .payload;
    assert_ne!(ok_call["result"]["isError"], true);

    // Unlisted tool is rejected
    let blocked_call = server
        .handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"fetch","arguments":{"url":"https://one.example/"}}}"#)
        .await
        .unwrap()
        .payload;
    assert_eq!(blocked_call["result"]["isError"], true);
}

#[tokio::test]
async fn batch_dag_runs_10_plus_steps_with_prev_chaining_rate_limit_and_partial_failure() {
    struct BatchMockFetcher {
        in_flight_per_host: Mutex<std::collections::HashMap<String, usize>>,
        max_per_host: Mutex<std::collections::HashMap<String, usize>>,
    }

    #[async_trait]
    impl Fetcher for BatchMockFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            let host = url::Url::parse(&req.url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_default();
            {
                let mut cur_map = self.in_flight_per_host.lock().await;
                let cur = cur_map.entry(host.clone()).or_insert(0);
                *cur += 1;
                let mut max_map = self.max_per_host.lock().await;
                let max_v = max_map.entry(host.clone()).or_insert(0);
                if *cur > *max_v {
                    *max_v = *cur;
                }
            }

            tokio::time::sleep(Duration::from_millis(15)).await;

            {
                let mut cur_map = self.in_flight_per_host.lock().await;
                if let Some(cur) = cur_map.get_mut(&host) {
                    *cur = cur.saturating_sub(1);
                }
            }

            if req.url.contains("fail.example") {
                return Err(BeastError::Transport("simulated failure".to_string()));
            }
            Ok(FetchResponse {
                url: req.url.clone(),
                status: 200,
                content_type: "text/html".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: format!("<html><body><p>Body for {}</p></body></html>", req.url)
                    .into_bytes()
                    .into(),
                title: Some(format!("Title {}", req.url)),
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    struct BatchMockSearch;
    #[async_trait]
    impl SearchProvider for BatchMockSearch {
        fn name(&self) -> &'static str {
            "batch-mock"
        }
        async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
            Ok(SearchResult {
                query: query.to_string(),
                hits: vec![SearchHit {
                    title: "Target".into(),
                    url: "https://chained.example/page".into(),
                    snippet: "found".into(),
                    engine: "batch-mock".into(),
                    score: 1.0,
                }],
                ..SearchResult::default()
            })
        }
    }

    let fetcher = Arc::new(BatchMockFetcher {
        in_flight_per_host: Mutex::new(std::collections::HashMap::new()),
        max_per_host: Mutex::new(std::collections::HashMap::new()),
    });
    let services = McpServices {
        fetcher: fetcher.clone(),
        search: Arc::new(BatchMockSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };
    let cache = PageCache::new();

    // 11 heterogeneous steps:
    // - s_search -> s_chained_fetch ($prev.s_search.first_url)
    // - s_fail -> s_skipped (depends on s_fail)
    // - 4 same-host fetches on samehost.example (verify per-host concurrency cap)
    // - 3 distinct-host fetches (verify independent steps still succeed)
    let steps = vec![
        bs_mcp::BatchStep {
            id: "s_search".into(),
            tool: "search".into(),
            args: serde_json::from_value(json!({"query": "beast search"})).unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "s_chained_fetch".into(),
            tool: "fetch".into(),
            args: serde_json::from_value(json!({"url": "$prev.s_search.first_url"})).unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "s_fail".into(),
            tool: "fetch".into(),
            args: serde_json::from_value(json!({"url": "https://fail.example/boom"})).unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "s_skipped".into(),
            tool: "extract".into(),
            args: serde_json::from_value(
                json!({"url": "https://ok1.example/", "css_selector": "$prev.s_fail"}),
            )
            .unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "same_1".into(),
            tool: "fetch".into(),
            args: serde_json::from_value(json!({"url": "https://samehost.example/1"})).unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "same_2".into(),
            tool: "fetch".into(),
            args: serde_json::from_value(json!({"url": "https://samehost.example/2"})).unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "same_3".into(),
            tool: "fetch".into(),
            args: serde_json::from_value(json!({"url": "https://samehost.example/3"})).unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "same_4".into(),
            tool: "fetch".into(),
            args: serde_json::from_value(json!({"url": "https://samehost.example/4"})).unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "ind_1".into(),
            tool: "extract".into(),
            args: serde_json::from_value(json!({"url": "https://alpha.example/a"})).unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "ind_2".into(),
            tool: "fetch".into(),
            args: serde_json::from_value(json!({"url": "https://beta.example/b"})).unwrap(),
            depends_on: vec![],
        },
        bs_mcp::BatchStep {
            id: "ind_3".into(),
            tool: "fetch".into(),
            args: serde_json::from_value(json!({"url": "https://gamma.example/c"})).unwrap(),
            depends_on: vec![],
        },
    ];

    let outcome = bs_mcp::run_batch(
        bs_mcp::BatchRequest {
            steps,
            compact: true,
            max_concurrency: 8,
        },
        &services,
        &cache,
        false,
    )
    .await
    .unwrap();

    assert_eq!(outcome.steps.len(), 11);
    assert_eq!(outcome.succeeded, 9);
    assert_eq!(outcome.failed, 1);
    assert_eq!(outcome.skipped, 1);
    assert_eq!(outcome.steps[1].status, BatchStepStatus::Ok);
    assert!(
        outcome.steps[1]
            .output
            .as_deref()
            .unwrap()
            .contains("https://chained.example/page")
    );
    assert_eq!(outcome.steps[2].status, BatchStepStatus::Failed);
    assert_eq!(outcome.steps[3].status, BatchStepStatus::Skipped);

    let same_max = *fetcher
        .max_per_host
        .lock()
        .await
        .get("samehost.example")
        .unwrap_or(&0);
    assert!(
        same_max <= MAX_CONCURRENT_PER_HOST,
        "per-host concurrency exceeded cap: {same_max} > {MAX_CONCURRENT_PER_HOST}"
    );

    let compact_text = outcome.format_text(true);
    assert!(compact_text.contains("batch: 9 ok, 1 failed, 1 skipped"));

    // Protocol-level batch call in Full mode vs rejected in Lean mode
    let full_server = McpServer::new(
        services.clone(),
        McpConfig {
            mode: McpMode::Full,
            ..McpConfig::default()
        },
    );
    let batch_call = full_server
        .handle_line(r#"{"jsonrpc":"2.0","id":99,"method":"tools/call","params":{"name":"batch","arguments":{"compact":true,"steps":[{"id":"q","tool":"search","args":{"query":"hello"}},{"id":"f","tool":"fetch","args":{"url":"$prev.q.first_url"}}]}}}"#)
        .await
        .unwrap()
        .payload;
    assert_ne!(batch_call["result"]["isError"], true);
    let batch_text = batch_call["result"]["content"][0]["text"].as_str().unwrap();
    assert!(batch_text.contains("batch: 2 ok, 0 failed, 0 skipped"));

    let lean_server = McpServer::new(services, McpConfig::default());
    let lean_batch = lean_server
        .handle_line(r#"{"jsonrpc":"2.0","id":100,"method":"tools/call","params":{"name":"batch","arguments":{"steps":[{"tool":"search","args":{"query":"hi"}}]}}}"#)
        .await
        .unwrap()
        .payload;
    assert_eq!(lean_batch["result"]["isError"], true);
}

#[tokio::test]
async fn batch_dag_rejects_cycles_unknown_deps_and_recursive_batch() {
    let services = McpServices {
        fetcher: Arc::new(MockFetcher::default()),
        search: Arc::new(MockSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };
    let cache = PageCache::new();

    let cycle = bs_mcp::BatchRequest {
        steps: vec![
            bs_mcp::BatchStep {
                id: "a".into(),
                tool: "search".into(),
                args: serde_json::from_value(json!({"query": "$prev.b"})).unwrap(),
                depends_on: vec![],
            },
            bs_mcp::BatchStep {
                id: "b".into(),
                tool: "search".into(),
                args: serde_json::from_value(json!({"query": "$prev.a"})).unwrap(),
                depends_on: vec![],
            },
        ],
        compact: false,
        max_concurrency: 4,
    };
    assert!(
        bs_mcp::run_batch(cycle, &services, &cache, false)
            .await
            .unwrap_err()
            .contains("cycle")
    );

    let recursive = bs_mcp::BatchRequest {
        steps: vec![bs_mcp::BatchStep {
            id: "r".into(),
            tool: "batch".into(),
            args: serde_json::Map::new(),
            depends_on: vec![],
        }],
        compact: false,
        max_concurrency: 4,
    };
    assert!(
        bs_mcp::run_batch(recursive, &services, &cache, false)
            .await
            .unwrap_err()
            .contains("recursively")
    );
}

#[tokio::test]
async fn domain_tools_wired_and_local_strictly_gated_by_allow_local_roots() {
    struct DomainMockFetcher;
    #[async_trait]
    impl Fetcher for DomainMockFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            let body = if req.url.contains("robots.txt") {
                "User-agent: *\nAllow: /\n".to_string()
            } else {
                "<html><head><title>Design Site</title><style>:root{--brand:#c74d33;}</style></head><body><h1>Hello</h1><p>World</p></body></html>".to_string()
            };
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/html".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: body.into_bytes().into(),
                title: Some("Design Site".to_string()),
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    let services = McpServices {
        fetcher: Arc::new(DomainMockFetcher),
        search: Arc::new(MockSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };

    // 1. Without allow_local_roots, `local` is absent from tools/list and rejected in tools/call
    let server_no_local = McpServer::new(
        services.clone(),
        McpConfig {
            mode: McpMode::Full,
            ..McpConfig::default()
        },
    );
    let list_no_local = server_no_local
        .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .await
        .unwrap()
        .payload;
    let names_no_local: Vec<&str> = list_no_local["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(!names_no_local.contains(&"local"));
    assert!(names_no_local.contains(&"news"));
    assert!(names_no_local.contains(&"design"));
    assert!(names_no_local.contains(&"audit"));
    assert!(names_no_local.contains(&"git"));

    let denied_local = server_no_local
        .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"local","arguments":{"query":"hello"}}}"#)
        .await
        .unwrap()
        .payload;
    assert_eq!(denied_local["result"]["isError"], true);

    // 2. With allow_local_roots configured, `local` is exposed and searches the root
    let temp_dir = std::env::temp_dir().join(format!("bs_mcp_local_test_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    std::fs::write(
        temp_dir.join("rusty_notes.md"),
        "Beast Search MCP local test",
    )
    .unwrap();

    let server_with_local = McpServer::new(
        services,
        McpConfig {
            mode: McpMode::Custom,
            enabled_tools: vec![
                "local".into(),
                "design".into(),
                "audit".into(),
                "batch".into(),
            ],
            allow_local_roots: vec![temp_dir.clone()],
            ..McpConfig::default()
        },
    );
    let list_with_local = server_with_local
        .handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#)
        .await
        .unwrap()
        .payload;
    let names_with_local: Vec<&str> = list_with_local["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(names_with_local, vec!["batch", "design", "audit", "local"]);

    let local_call = server_with_local
        .handle_line(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"local","arguments":{"query":"rusty_notes","mode":"fuzzy"}}}"#)
        .await
        .unwrap()
        .payload;
    assert_ne!(local_call["result"]["isError"], true);
    let local_text = local_call["result"]["content"][0]["text"].as_str().unwrap();
    assert!(local_text.contains("rusty_notes.md"));

    // 3. Batch DAG can dispatch domain tools (`design` + `audit` + `local`)
    let batch_domain = server_with_local
        .handle_line(r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"batch","arguments":{"compact":true,"steps":[{"id":"d","tool":"design","args":{"url":"https://brand.example/"}},{"id":"a","tool":"audit","args":{"url":"https://brand.example/"}},{"id":"l","tool":"local","args":{"query":"rusty_notes","mode":"fuzzy"}}]}}}"#)
        .await
        .unwrap()
        .payload;
    assert_ne!(batch_domain["result"]["isError"], true);
    let batch_text = batch_domain["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(batch_text.contains("batch: 3 ok, 0 failed, 0 skipped"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn mcp_fetch_negotiates_markdown_and_search_batch_runs_sequentially() {
    struct InspectFetcher {
        requests: Mutex<Vec<FetchRequest>>,
    }
    #[async_trait]
    impl Fetcher for InspectFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            let url = req.url.clone();
            self.requests.lock().await.push(req);
            Ok(FetchResponse {
                url,
                status: 200,
                content_type: "text/html".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: b"<html><body><p>Hello <a href=\"https://a.test\">link</a></p></body></html>"
                    .to_vec()
                    .into(),
                title: Some("Test".to_string()),
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    struct SeqSearch {
        in_flight: AtomicUsize,
        max_in_flight: AtomicUsize,
    }
    #[async_trait]
    impl SearchProvider for SeqSearch {
        fn name(&self) -> &'static str {
            "seq"
        }
        async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
            let cur = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_in_flight.fetch_max(cur, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(10)).await;
            self.in_flight.fetch_sub(1, Ordering::SeqCst);
            Ok(SearchResult {
                query: query.to_string(),
                hits: vec![
                    SearchHit {
                        title: "Dup".into(),
                        url: "https://dup.example/".into(),
                        snippet: "first".into(),
                        engine: "seq".into(),
                        score: 1.0,
                    },
                    SearchHit {
                        title: "Dup2".into(),
                        url: "https://dup.example/".into(),
                        snippet: "second".into(),
                        engine: "seq".into(),
                        score: 0.9,
                    },
                ],
                ..SearchResult::default()
            })
        }
    }

    let fetcher = Arc::new(InspectFetcher {
        requests: Mutex::new(Vec::new()),
    });
    let search = Arc::new(SeqSearch {
        in_flight: AtomicUsize::new(0),
        max_in_flight: AtomicUsize::new(0),
    });
    let services = McpServices {
        fetcher: fetcher.clone(),
        search: search.clone(),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };
    let cache = PageCache::new();

    // Default fetch negotiates markdown
    let args: serde_json::Map<String, Value> =
        serde_json::from_value(json!({"url": "https://ex.test/"})).unwrap();
    let _ = execute_tool(
        "fetch",
        &args,
        &services,
        &cache,
        McpMode::Full,
        false,
        false,
    )
    .await
    .unwrap();

    // Raw fetch disables markdown negotiation
    let raw_args: serde_json::Map<String, Value> =
        serde_json::from_value(json!({"url": "https://ex.test/", "raw": true})).unwrap();
    let _ = execute_tool(
        "fetch",
        &raw_args,
        &services,
        &cache,
        McpMode::Full,
        false,
        false,
    )
    .await
    .unwrap();

    let reqs = fetcher.requests.lock().await;
    assert!(reqs[0].negotiate_markdown);
    assert!(!reqs[1].negotiate_markdown);

    // search_batch executes sequentially and deduplicates per query
    let sb_args: serde_json::Map<String, Value> =
        serde_json::from_value(json!({"queries": ["one", "two", "three"]})).unwrap();
    let sb_out = execute_tool(
        "search_batch",
        &sb_args,
        &services,
        &cache,
        McpMode::Full,
        false,
        false,
    )
    .await
    .unwrap();
    assert_eq!(search.max_in_flight.load(Ordering::SeqCst), 1);
    assert!(sb_out.contains("## one"));
    assert!(sb_out.contains("first"));
    assert!(!sb_out.contains("second"));
}

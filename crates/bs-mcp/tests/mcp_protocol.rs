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
use bs_mcp::cache::{PageCache, PageCacheKey};
use bs_mcp::stdio::serve_stdio_rw;
use bs_mcp::tools::{McpMode, McpServices, execute_tool, tool_definitions};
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
        lean_json.len() <= 930,
        "lean schema exceeded 930 chars: {}",
        lean_json.len()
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
            "search_batch"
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

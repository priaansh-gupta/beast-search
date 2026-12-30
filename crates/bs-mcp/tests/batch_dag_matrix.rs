#![forbid(unsafe_code)]
//! Heterogeneous DAG `batch` matrix tests covering 20 offline deterministic permutations.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    FetchRequest, FetchResponse, Fetcher, SearchHit, SearchProvider, SearchResult,
};
use bs_extract::BeastExtractor;
use bs_mcp::batch::{
    BATCH_TOTAL_TIMEOUT_MS, BatchRequest, BatchStep, BatchStepStatus, MAX_BATCH_STEPS,
    MAX_CONCURRENT_PER_HOST, MAX_OUTPUTS_BY_ID_BYTES, run_batch_with_policy,
};
use bs_mcp::cache::PageCache;
use bs_mcp::tools::McpServices;
use bs_mcp::{ActionPolicy, McpConfig, McpServer};
use bytes::Bytes;
use serde_json::{Map, Value, json};
use tokio::sync::Mutex;

struct BatchMatrixFetcher;

#[async_trait]
impl Fetcher for BatchMatrixFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        if req.url.contains("fail.example") {
            return Err(BeastError::Transport("simulated failure".to_string()));
        }
        Ok(FetchResponse {
            url: req.url.clone(),
            status: 200,
            content_type: "text/html".to_string(),
            charset: Some("utf-8".to_string()),
            headers: Vec::new(),
            body: Bytes::from(format!(
                "<html><body><p>Fetched {}</p></body></html>",
                req.url
            )),
            title: Some(format!("Title {}", req.url)),
            text: None,
            elapsed_ms: 1,
        })
    }
}

struct BatchMatrixSearch;

#[async_trait]
impl SearchProvider for BatchMatrixSearch {
    fn name(&self) -> &'static str {
        "batch-matrix"
    }

    async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
        Ok(SearchResult {
            query: query.to_string(),
            hits: vec![SearchHit {
                title: "Hit".to_string(),
                url: "https://target.example/page".to_string(),
                snippet: format!("snippet for {query}"),
                engine: "batch-matrix".to_string(),
                score: 1.0,
            }],
            ..SearchResult::default()
        })
    }
}

struct InjectionPayloadSearch;

#[async_trait]
impl SearchProvider for InjectionPayloadSearch {
    fn name(&self) -> &'static str {
        "injection-mock"
    }

    async fn search(&self, _query: &str, _limit: usize) -> Result<SearchResult> {
        Ok(SearchResult {
            query: "inject".to_string(),
            answers: vec![r#"value", "injected_key": true, "x": "end"#.to_string()],
            hits: vec![SearchHit {
                title: "Evil".to_string(),
                url: "https://safe.example/doc".to_string(),
                snippet: "line1\nline2 \"quoted\" }".to_string(),
                engine: "injection-mock".to_string(),
                score: 1.0,
            }],
            ..SearchResult::default()
        })
    }
}

fn services() -> McpServices {
    McpServices {
        fetcher: Arc::new(BatchMatrixFetcher),
        search: Arc::new(BatchMatrixSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    }
}

fn step(id: &str, tool: &str, args: Value, depends_on: &[&str]) -> BatchStep {
    let args_map: Map<String, Value> = serde_json::from_value(args).expect("args object");
    BatchStep {
        id: id.to_string(),
        tool: tool.to_string(),
        args: args_map,
        depends_on: depends_on.iter().map(|s| (*s).to_string()).collect(),
        select: Vec::new(),
    }
}

async fn run_req(
    steps: Vec<BatchStep>,
    policy: &ActionPolicy,
) -> std::result::Result<bs_mcp::BatchOutcome, String> {
    run_batch_with_policy(
        BatchRequest {
            steps,
            compact: true,
            max_concurrency: 8,
        },
        &services(),
        &PageCache::new(),
        false,
        &[],
        policy,
    )
    .await
}

#[tokio::test]
async fn batch_bounds_0_1_32_33() {
    let policy = ActionPolicy::default();

    // 1. 0 steps rejected
    let err_zero = run_req(vec![], &policy).await.unwrap_err();
    assert!(
        err_zero.to_ascii_lowercase().contains("empty"),
        "expected empty error, got: {err_zero}"
    );

    // 2. 1 step succeeds
    let ok_one = run_req(vec![step("only", "status", json!({}), &[])], &policy)
        .await
        .expect("1 step should succeed");
    assert_eq!(ok_one.succeeded, 1);
    assert_eq!(ok_one.failed, 0);
    assert_eq!(ok_one.skipped, 0);

    // 3. 32 steps (MAX_BATCH_STEPS) succeeds
    let steps_32: Vec<BatchStep> = (0..MAX_BATCH_STEPS)
        .map(|i| step(&format!("s_{i}"), "status", json!({}), &[]))
        .collect();
    let ok_32 = run_req(steps_32, &policy)
        .await
        .expect("32 steps should succeed");
    assert_eq!(ok_32.steps.len(), 32);
    assert_eq!(ok_32.succeeded, 32);

    // 4. 33 steps rejected
    let steps_33: Vec<BatchStep> = (0..=MAX_BATCH_STEPS)
        .map(|i| step(&format!("s_{i}"), "status", json!({}), &[]))
        .collect();
    let err_33 = run_req(steps_33, &policy).await.unwrap_err();
    assert!(
        err_33.contains("32"),
        "expected MAX_BATCH_STEPS error, got: {err_33}"
    );
}

#[tokio::test]
async fn batch_validation_duplicates_invalid_ids_recursive_cycles_unknowns() {
    let policy = ActionPolicy::default();

    // 5. Duplicate step IDs
    let err_dup = run_req(
        vec![
            step("dup", "status", json!({}), &[]),
            step("dup", "help", json!({}), &[]),
        ],
        &policy,
    )
    .await
    .unwrap_err();
    assert!(err_dup.contains("duplicate"), "got: {err_dup}");

    // 6. Invalid step IDs
    for bad_id in ["bad id", "a.b", "a/b", "x$y"] {
        let err_id = run_req(vec![step(bad_id, "status", json!({}), &[])], &policy)
            .await
            .unwrap_err();
        assert!(err_id.contains("invalid step id"), "{bad_id}: {err_id}");
    }

    // 7. Recursive batch step rejected
    let err_rec = run_req(vec![step("r", "batch", json!({}), &[])], &policy)
        .await
        .unwrap_err();
    assert!(err_rec.contains("recursively"), "got: {err_rec}");

    // 8. Self dependency rejected
    let err_self = run_req(vec![step("a", "status", json!({}), &["a"])], &policy)
        .await
        .unwrap_err();
    assert!(err_self.contains("itself"), "got: {err_self}");

    // 9. 2-node cycle rejected
    let err_cyc2 = run_req(
        vec![
            step("a", "status", json!({}), &["b"]),
            step("b", "status", json!({}), &["a"]),
        ],
        &policy,
    )
    .await
    .unwrap_err();
    assert!(err_cyc2.contains("cycle"), "got: {err_cyc2}");

    // 10. 3-node cycle rejected
    let err_cyc3 = run_req(
        vec![
            step("a", "status", json!({}), &["c"]),
            step("b", "status", json!({}), &["a"]),
            step("c", "status", json!({}), &["b"]),
        ],
        &policy,
    )
    .await
    .unwrap_err();
    assert!(err_cyc3.contains("cycle"), "got: {err_cyc3}");

    // 11. Unknown depends_on rejected
    let err_dep = run_req(vec![step("a", "status", json!({}), &["missing"])], &policy)
        .await
        .unwrap_err();
    assert!(err_dep.contains("unknown step"), "got: {err_dep}");

    // 12. Unknown $prev.<id> rejected
    let err_prev = run_req(
        vec![step("a", "search", json!({"query": "$prev.ghost"}), &[])],
        &policy,
    )
    .await
    .unwrap_err();
    assert!(
        err_prev.contains("unknown '$prev.ghost'"),
        "got: {err_prev}"
    );

    // 13. Unknown tool rejected
    let err_tool = run_req(
        vec![step("a", "not_a_real_tool_xyz", json!({}), &[])],
        &policy,
    )
    .await
    .unwrap_err();
    assert!(err_tool.contains("unknown tool"), "got: {err_tool}");
}

#[tokio::test]
async fn batch_ast_safe_prev_json_escaping_in_params_json() {
    let svc = McpServices {
        fetcher: Arc::new(BatchMatrixFetcher),
        search: Arc::new(InjectionPayloadSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };

    // 14. Upstream output contains quotes, braces, and newlines; substituting into
    // `params_json` must remain AST-safe and never inject sibling keys.
    let outcome = run_batch_with_policy(
        BatchRequest {
            steps: vec![
                step("s1", "search", json!({"query": "evil"}), &[]),
                step(
                    "s2",
                    "search",
                    json!({
                        "query": "followup",
                        "params_json": r#"{"note":"$prev.s1"}"#
                    }),
                    &[],
                ),
            ],
            compact: true,
            max_concurrency: 4,
        },
        &svc,
        &PageCache::new(),
        false,
        &[],
        &ActionPolicy::default(),
    )
    .await
    .expect("AST-safe escaping should succeed");

    assert_eq!(outcome.succeeded, 2);
    assert_eq!(outcome.failed, 0);
}

#[tokio::test]
async fn batch_prev_taint_blocked_for_local_and_security_args() {
    let policy = ActionPolicy::default();

    // 15. $prev taint blocked into local path arguments
    for key in ["path", "roots", "dir", "file"] {
        let mut args = json!({"query": "find"});
        args.as_object_mut()
            .unwrap()
            .insert(key.to_string(), json!("$prev.s1"));
        let err = run_req(
            vec![
                step("s1", "search", json!({"query": "seed"}), &[]),
                step("s2", "local", args, &[]),
            ],
            &policy,
        )
        .await
        .unwrap_err();
        assert!(
            err.contains("tainted '$prev'"),
            "expected taint block for local.{key}, got: {err}"
        );
    }

    // 16. $prev taint blocked into security-sensitive arguments across tools
    for key in [
        "ignore_robots",
        "allow_local_roots",
        "cdp_url",
        "authorization",
        "wrap_untrusted",
    ] {
        let mut args = json!({"url": "https://example.com/"});
        args.as_object_mut()
            .unwrap()
            .insert(key.to_string(), json!("$prev.s1"));
        let err = run_req(
            vec![
                step("s1", "search", json!({"query": "seed"}), &[]),
                step("s2", "fetch", args, &[]),
            ],
            &policy,
        )
        .await
        .unwrap_err();
        assert!(
            err.contains("tainted '$prev'"),
            "expected taint block for fetch.{key}, got: {err}"
        );
    }
}

#[tokio::test]
async fn batch_partial_failure_policy_denial_and_arg_conflicts() {
    // 17. Partial failure skips direct & transitive dependents while independent branch succeeds
    let outcome = run_req(
        vec![
            step(
                "a_fail",
                "fetch",
                json!({"url": "https://fail.example/boom"}),
                &[],
            ),
            step(
                "b_skip",
                "fetch",
                json!({"url": "https://ok.example/b"}),
                &["a_fail"],
            ),
            step("c_skip", "status", json!({}), &["b_skip"]),
            step("d_ok", "fetch", json!({"url": "https://ok.example/d"}), &[]),
        ],
        &ActionPolicy::default(),
    )
    .await
    .expect("partial failure batch completes");

    assert_eq!(outcome.succeeded, 1);
    assert_eq!(outcome.failed, 1);
    assert_eq!(outcome.skipped, 2);
    assert_eq!(outcome.steps[0].status, BatchStepStatus::Failed);
    assert_eq!(outcome.steps[1].status, BatchStepStatus::Skipped);
    assert_eq!(outcome.steps[2].status, BatchStepStatus::Skipped);
    assert_eq!(outcome.steps[3].status, BatchStepStatus::Ok);

    // 18. Policy denial inside batch
    let deny_policy = ActionPolicy::from_spec(None, None, Some("fetch"));
    let err_pol = run_req(
        vec![
            step("ok", "status", json!({}), &[]),
            step(
                "denied",
                "fetch",
                json!({"url": "https://ok.example/"}),
                &[],
            ),
        ],
        &deny_policy,
    )
    .await
    .unwrap_err();
    assert!(
        err_pol.contains("ACTION_DENIED_BY_POLICY"),
        "expected ACTION_DENIED_BY_POLICY, got: {err_pol}"
    );

    // 19. check_arg_conflicts inside batch (docs refresh+cache_only, jobs invalid country, negative limit)
    let conflict_outcome = run_req(
        vec![
            step(
                "docs_conflict",
                "docs",
                json!({"target": "tokio", "refresh": true, "cache_only": true}),
                &[],
            ),
            step(
                "jobs_bad_cc",
                "jobs",
                json!({"query": "rust", "country": "USA"}),
                &[],
            ),
            step(
                "neg_limit",
                "search",
                json!({"query": "rust", "limit": -1}),
                &[],
            ),
            step("after_conflict", "status", json!({}), &["docs_conflict"]),
            step("survivor", "status", json!({}), &[]),
        ],
        &ActionPolicy::default(),
    )
    .await
    .expect("conflict batch completes with per-step failures");

    assert_eq!(conflict_outcome.succeeded, 1);
    assert_eq!(conflict_outcome.failed, 3);
    assert_eq!(conflict_outcome.skipped, 1);
    assert_eq!(conflict_outcome.steps[0].status, BatchStepStatus::Failed);
    assert_eq!(conflict_outcome.steps[1].status, BatchStepStatus::Failed);
    assert_eq!(conflict_outcome.steps[2].status, BatchStepStatus::Failed);
    assert_eq!(conflict_outcome.steps[3].status, BatchStepStatus::Skipped);
    assert_eq!(conflict_outcome.steps[4].status, BatchStepStatus::Ok);

    // 20. bs_run action="batch" end-to-end with params_json + $prev.<id>.first_url
    let server = McpServer::with_policy(services(), McpConfig::default(), ActionPolicy::default());
    let req = json!({
        "jsonrpc": "2.0",
        "id": 77,
        "method": "tools/call",
        "params": {
            "name": "bs_run",
            "arguments": {
                "action": "batch",
                "params_json": r#"{"compact": true, "max_concurrency": 4}"#,
                "batch": [
                    {"id": "q", "action": "search", "query": "beast"},
                    {"id": "f", "action": "fetch", "url": "$prev.q.first_url"}
                ]
            }
        }
    });
    let resp = server
        .handle_line(&req.to_string())
        .await
        .expect("batch response")
        .payload;
    assert_ne!(
        resp["result"]["isError"], true,
        "bs_run batch failed: {resp}"
    );
    let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(
        text.contains("batch: 2 ok, 0 failed, 0 skipped"),
        "unexpected batch summary: {text}"
    );
}

#[tokio::test]
async fn batch_constants_match_v050_contract() {
    assert_eq!(MAX_BATCH_STEPS, 32);
    assert_eq!(MAX_CONCURRENT_PER_HOST, 2);
    assert_eq!(BATCH_TOTAL_TIMEOUT_MS, 120_000);
    assert_eq!(MAX_OUTPUTS_BY_ID_BYTES, 1024 * 1024);
}

#[tokio::test]
async fn batch_hostile_prev_injection_matrix_and_no_double_interpolation() {
    struct HostileSearch {
        captured: Arc<Mutex<Vec<String>>>,
    }
    #[async_trait]
    impl SearchProvider for HostileSearch {
        fn name(&self) -> &'static str {
            "hostile-mock"
        }
        async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
            self.captured.lock().await.push(query.to_string());
            let hostile = match query {
                "seed" => {
                    "x\",\"injected\":true,\"roots\":[\"C:\\\\Windows\\\\System32\"],\"nested\":\"$prev.secret\"}\n\r\t\\"
                }
                "secret" => "TOP_SECRET_CANARY_NEVER_INTERPOLATE",
                _ => "ok",
            };
            Ok(SearchResult {
                query: query.to_string(),
                answers: vec![hostile.to_string()],
                hits: vec![],
                ..SearchResult::default()
            })
        }
    }

    let captured = Arc::new(Mutex::new(Vec::new()));
    let svc = McpServices {
        fetcher: Arc::new(BatchMatrixFetcher),
        search: Arc::new(HostileSearch {
            captured: Arc::clone(&captured),
        }),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };

    // AST escaping in `params_json` keeps hostile JSON payloads strictly inside string values
    // and never double-interpolates `$prev.secret` emitted by `seed`.
    let ok = run_batch_with_policy(
        BatchRequest {
            steps: vec![
                step("seed", "search", json!({"query": "seed"}), &[]),
                step("secret", "search", json!({"query": "secret"}), &[]),
                step(
                    "sink",
                    "search",
                    json!({
                        "query": "sink_query",
                        "params_json": r#"{"note":"$prev.seed"}"#
                    }),
                    &["secret"],
                ),
            ],
            compact: false,
            max_concurrency: 2,
        },
        &svc,
        &PageCache::new(),
        false,
        &[],
        &ActionPolicy::default(),
    )
    .await
    .expect("hostile payload must stay AST-safe");
    assert_eq!(ok.succeeded, 3);
    assert_eq!(ok.failed, 0);
    let queries = captured.lock().await;
    assert_eq!(queries.len(), 3);
    assert!(
        queries
            .iter()
            .all(|q| !q.contains("TOP_SECRET_CANARY_NEVER_INTERPOLATE")),
        "double interpolation leaked secret canary: {:?}",
        *queries
    );
    drop(queries);

    // Whole-object `params_json: "$prev.seed"` must fail closed (no raw JSON injection).
    let raw_obj = run_batch_with_policy(
        BatchRequest {
            steps: vec![
                step("seed", "search", json!({"query": "seed"}), &[]),
                step(
                    "sink",
                    "search",
                    json!({"query": "q", "params_json": "$prev.seed"}),
                    &[],
                ),
            ],
            compact: true,
            max_concurrency: 2,
        },
        &svc,
        &PageCache::new(),
        false,
        &[],
        &ActionPolicy::default(),
    )
    .await
    .expect_err("raw params_json placeholder must fail closed");
    assert!(
        raw_obj.contains("params_json"),
        "unexpected error: {raw_obj}"
    );
}

#[tokio::test]
async fn batch_taint_blocks_git_aliases_local_aliases_skill_pin_and_nested_arrays() {
    let policy = ActionPolicy::default();

    let extra_cases: &[(&str, &str)] = &[
        ("git", "url"),
        ("git", "query"),
        ("git", "uri"),
        ("git", "href"),
        ("git", "link"),
        ("git", "q"),
        ("git", "search_query"),
        ("local", "q"),
        ("local", "search_query"),
        ("skill_search", "pin"),
    ];
    for &(tool, key) in extra_cases {
        let mut args = Map::new();
        args.insert(key.to_string(), json!("$prev.s1"));
        let err = run_req(
            vec![
                step("s1", "search", json!({"query": "seed"}), &[]),
                step("s2", tool, Value::Object(args), &[]),
            ],
            &policy,
        )
        .await
        .expect_err(&format!("expected taint block for {tool}.{key}"));
        assert!(
            err.contains("tainted '$prev'") && err.contains(&format!("{tool}.{key}")),
            "unexpected error for {tool}.{key}: {err}"
        );
    }

    // Nested array-of-array-of-object bypass attempt must also be blocked.
    let err_nested = run_req(
        vec![
            step("s1", "search", json!({"query": "seed"}), &[]),
            step(
                "s2",
                "local",
                json!({"extra": [[{"roots": ["$prev.s1"]}]]}),
                &[],
            ),
        ],
        &policy,
    )
    .await
    .expect_err("nested array-of-object taint must be blocked");
    assert!(
        err_nested.contains("tainted '$prev'") && err_nested.contains("local.roots"),
        "unexpected nested taint error: {err_nested}"
    );
}

#[tokio::test]
async fn batch_outputs_by_id_enforces_real_1mib_aggregate_cap() {
    // Use `extract` with `regex: "Z"` (uncapped 1x output unlike `fetch`'s `PAGE_CHARACTERS` slice):
    // - huge: 1 MiB + 1 KiB (> 1 MiB cap)
    // - part1/part2: 600 KiB each (< 1 MiB single; 1.2 MiB aggregate > 1 MiB cap)
    struct SizedFetcher;
    #[async_trait]
    impl Fetcher for SizedFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            let size = if req.url.contains("huge") {
                MAX_OUTPUTS_BY_ID_BYTES + 1024
            } else {
                600 * 1024
            };
            let html = format!("<html><body><p>{}</p></body></html>", "Z".repeat(size));
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/html".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from(html),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    let svc = McpServices {
        fetcher: Arc::new(SizedFetcher),
        search: Arc::new(BatchMatrixSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };

    // Single step > 1 MiB succeeds, downstream `$prev` consumer fails with cap error,
    // and unrelated step still succeeds.
    let huge = run_batch_with_policy(
        BatchRequest {
            steps: vec![
                step(
                    "huge",
                    "extract",
                    json!({"url": "https://huge.example/blob", "regex": "Z"}),
                    &[],
                ),
                step(
                    "consume_huge",
                    "search",
                    json!({"query": "$prev.huge"}),
                    &[],
                ),
                step("ok_sibling", "status", json!({}), &[]),
            ],
            compact: true,
            max_concurrency: 2,
        },
        &svc,
        &PageCache::new(),
        false,
        &[],
        &ActionPolicy::default(),
    )
    .await
    .expect("1 MiB cap batch should complete");
    assert_eq!(huge.steps[0].status, BatchStepStatus::Ok);
    assert!(
        huge.steps[0].output.as_deref().unwrap_or("").len() > MAX_OUTPUTS_BY_ID_BYTES,
        "expected huge step output > 1 MiB, got {} bytes",
        huge.steps[0].output.as_deref().unwrap_or("").len()
    );
    assert_eq!(huge.steps[1].status, BatchStepStatus::Failed);
    assert!(
        huge.steps[1]
            .error
            .as_deref()
            .unwrap_or("")
            .contains("outputs_by_id cap"),
        "expected outputs_by_id cap error, got: {:?}",
        huge.steps[1].error
    );
    assert_eq!(huge.steps[2].status, BatchStepStatus::Ok);

    // Aggregate ~810 KiB + ~810 KiB > 1 MiB: first stays cached and readable; second overflows.
    let agg = run_batch_with_policy(
        BatchRequest {
            steps: vec![
                step(
                    "part1",
                    "extract",
                    json!({"url": "https://part1.example/a", "regex": "Z"}),
                    &[],
                ),
                step(
                    "part2",
                    "extract",
                    json!({"url": "https://part2.example/b", "regex": "Z"}),
                    &["part1"],
                ),
                step(
                    "use_part1",
                    "search",
                    json!({"query": "ok", "params_json": r#"{"note":"$prev.part1"}"#}),
                    &["part2"],
                ),
                step(
                    "use_part2",
                    "search",
                    json!({"query": "$prev.part2"}),
                    &["part2"],
                ),
            ],
            compact: true,
            max_concurrency: 1,
        },
        &svc,
        &PageCache::new(),
        false,
        &[],
        &ActionPolicy::default(),
    )
    .await
    .expect("aggregate 1 MiB cap batch should complete");
    let p1_len = agg.steps[0].output.as_deref().unwrap_or("").len();
    let p2_len = agg.steps[1].output.as_deref().unwrap_or("").len();
    assert!(
        p1_len < MAX_OUTPUTS_BY_ID_BYTES && p1_len + p2_len > MAX_OUTPUTS_BY_ID_BYTES,
        "unexpected part lengths: p1={p1_len}, p2={p2_len}"
    );
    assert_eq!(agg.steps[0].status, BatchStepStatus::Ok);
    assert_eq!(agg.steps[1].status, BatchStepStatus::Ok);
    assert_eq!(agg.steps[2].status, BatchStepStatus::Ok);
    assert_eq!(agg.steps[3].status, BatchStepStatus::Failed);
    assert!(
        agg.steps[3]
            .error
            .as_deref()
            .unwrap_or("")
            .contains("outputs_by_id cap"),
        "expected aggregate cap error, got: {:?}",
        agg.steps[3].error
    );
}

#[tokio::test]
async fn batch_check_arg_conflicts_handles_coerced_aliases_and_params_json_cross_boundary() {
    let outcome = run_req(
        vec![
            step(
                "docs_str_bool",
                "docs",
                json!({"target": "tokio", "refresh": "true", "cache_only": "true"}),
                &[],
            ),
            step(
                "docs_cross",
                "docs",
                json!({"target": "tokio", "params_json": r#"{"refresh":true}"#, "cache_only": true}),
                &[],
            ),
            step(
                "jobs_cc_alias",
                "jobs",
                json!({"query": "rust", "cc": "USA"}),
                &[],
            ),
            step(
                "research_inverted",
                "research",
                json!({"query": "rust", "from": "2026-10-01", "to": "2026-01-01"}),
                &[],
            ),
            step(
                "colors_bad_ratio",
                "colors",
                json!({"action": "mix", "a": "#000000", "b": "#ffffff", "ratio": "1.5"}),
                &[],
            ),
            step("survivor", "status", json!({}), &[]),
        ],
        &ActionPolicy::default(),
    )
    .await
    .expect("coerced conflict batch should complete");

    assert_eq!(outcome.failed, 5);
    assert_eq!(outcome.succeeded, 1);
    assert_eq!(outcome.steps[5].status, BatchStepStatus::Ok);
}

#[tokio::test]
async fn batch_scrubs_secrets_in_errors_and_outputs_without_corrupting_prose() {
    struct LeakyFetcher;
    #[async_trait]
    impl Fetcher for LeakyFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            if req.url.contains("leaky-err") {
                return Err(BeastError::Transport(
                    concat!(
                        "\x1b[31mhttps://alice:hunter2@api.example.com/v1?key=qsecret {\"api_key\": \"json_top_secret\"} Bearer eyJhbGciOiJIUzI1NiJ9.payload.sig Basic dXNlcjpwYXNz ",
                        "gh",
                        "p_1234567890abcdefghijklmnop AKIAIOSFODNN7EXAMPLE C:\\Users\\alice\\id_rsa"
                    )
                    .to_string(),
                ));
            }
            let body = concat!(
                "Supports basic authentication. Token Bearer eyJhbGciOiJIUzI1NiJ9.abc123.xyz ",
                "gh",
                "p_0987654321abcdefghijklmnop sk-1234567890abcdef AKIAIOSFODNN7EXAMPLE"
            );
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/plain".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from(body),
                title: None,
                text: Some(body.to_string()),
                elapsed_ms: 1,
            })
        }
    }

    let svc = McpServices {
        fetcher: Arc::new(LeakyFetcher),
        search: Arc::new(BatchMatrixSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };

    let outcome = run_batch_with_policy(
        BatchRequest {
            steps: vec![
                step(
                    "err_step",
                    "fetch",
                    json!({"url": "https://leaky-err.example/"}),
                    &[],
                ),
                step(
                    "out_step",
                    "fetch",
                    json!({"url": "https://leaky-out.example/"}),
                    &[],
                ),
            ],
            compact: false,
            max_concurrency: 2,
        },
        &svc,
        &PageCache::new(),
        false,
        &[],
        &ActionPolicy::default(),
    )
    .await
    .expect("secret scrubbing batch should complete");

    let err = outcome.steps[0].error.as_deref().unwrap_or("");
    for leaked in [
        "\x1b",
        "alice:hunter2",
        "qsecret",
        "json_top_secret",
        "eyJhbGciOiJIUzI1NiJ9",
        "dXNlcjpwYXNz",
        "ghp_1234567890",
        "AKIAIOSFODNN7EXAMPLE",
        "alice\\id_rsa",
    ] {
        assert!(!err.contains(leaked), "error leaked '{leaked}': {err}");
    }
    assert!(err.contains("[REDACTED]"));

    let out = outcome.steps[1].output.as_deref().unwrap_or("");
    assert!(
        out.contains("Supports basic authentication"),
        "benign prose was corrupted: {out}"
    );
    for leaked in [
        "eyJhbGciOiJIUzI1NiJ9",
        "ghp_0987654321",
        "sk-1234567890abcdef",
        "AKIAIOSFODNN7EXAMPLE",
    ] {
        assert!(!out.contains(leaked), "output leaked '{leaked}': {out}");
    }
    assert!(out.contains("[REDACTED]"));
}

#[tokio::test]
async fn batch_fetch_batch_secondary_urls_rate_limits_every_host() {
    struct ConcurrencyTracker {
        active: Mutex<std::collections::HashMap<String, usize>>,
        max_seen: Mutex<std::collections::HashMap<String, usize>>,
    }
    #[async_trait]
    impl Fetcher for ConcurrencyTracker {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            let host = url::Url::parse(&req.url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
                .unwrap_or_default();
            {
                let mut active = self.active.lock().await;
                let count = active.entry(host.clone()).or_insert(0);
                *count += 1;
                let mut max_seen = self.max_seen.lock().await;
                let entry = max_seen.entry(host.clone()).or_insert(0);
                if *count > *entry {
                    *entry = *count;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
            {
                let mut active = self.active.lock().await;
                if let Some(count) = active.get_mut(&host) {
                    *count = count.saturating_sub(1);
                }
            }
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/plain".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from_static(b"ok"),
                title: None,
                text: Some("ok".to_string()),
                elapsed_ms: 1,
            })
        }
    }

    let tracker = Arc::new(ConcurrencyTracker {
        active: Mutex::new(std::collections::HashMap::new()),
        max_seen: Mutex::new(std::collections::HashMap::new()),
    });
    let svc = McpServices {
        fetcher: Arc::clone(&tracker) as Arc<dyn Fetcher>,
        search: Arc::new(BatchMatrixSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };

    let steps: Vec<BatchStep> = (0..4)
        .map(|i| {
            step(
                &format!("csv_{i}"),
                "fetch_batch",
                json!({
                    "urls": [
                        format!("https://first-{i}.example/a"),
                        format!("https://shared-csv.example/{i}")
                    ]
                }),
                &[],
            )
        })
        .collect();
    let outcome = run_batch_with_policy(
        BatchRequest {
            steps,
            compact: true,
            max_concurrency: 8,
        },
        &svc,
        &PageCache::new(),
        false,
        &[],
        &ActionPolicy::default(),
    )
    .await
    .expect("csv fetch_batch should complete");
    assert_eq!(outcome.succeeded, 4);
    let max_shared = *tracker
        .max_seen
        .lock()
        .await
        .get("shared-csv.example")
        .unwrap_or(&0);
    assert!(
        max_shared <= MAX_CONCURRENT_PER_HOST,
        "shared-csv.example exceeded MAX_CONCURRENT_PER_HOST={MAX_CONCURRENT_PER_HOST}: {max_shared}"
    );
}

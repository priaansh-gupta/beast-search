#![forbid(unsafe_code)]
//! Deterministic property-style fuzz tests for `bs-mcp` (`bs_run` alias/coercion
//! via `McpServer` + `normalize_tool_name`, and `batch` DAG validation).

use std::sync::Arc;

use async_trait::async_trait;
use bs_core::error::Result;
use bs_core::traits::{
    ExtractOptions, ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher, SearchProvider,
    SearchResult,
};
use bs_mcp::{
    MAX_BATCH_STEPS, McpConfig, McpServer, McpServices, PageCache, normalize_tool_name,
    parse_batch_request, run_batch,
};
use serde_json::{Map, Value, json};

struct Rng(u64);

impl Rng {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_usize(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        (self.next_u64() as usize) % upper
    }

    fn choose<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[self.next_usize(slice.len())]
    }
}

struct NoopFetcher;

#[async_trait]
impl Fetcher for NoopFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        Ok(FetchResponse {
            url: req.url,
            status: 200,
            content_type: "text/html".to_string(),
            charset: None,
            headers: Vec::new(),
            body: bytes::Bytes::from_static(b"<html><body>ok</body></html>"),
            title: None,
            text: None,
            elapsed_ms: 0,
        })
    }
}

struct NoopSearch;

#[async_trait]
impl SearchProvider for NoopSearch {
    fn name(&self) -> &'static str {
        "noop"
    }

    async fn search(&self, _q: &str, _l: usize) -> Result<SearchResult> {
        Ok(SearchResult::default())
    }
}

struct NoopExtract;

impl Extractor for NoopExtract {
    fn extract_into(
        &self,
        _body: &[u8],
        opts: &ExtractOptions,
        _scratch: &mut String,
    ) -> Result<ExtractedPage> {
        Ok(ExtractedPage {
            url: opts.base_url.clone(),
            title: String::new(),
            text: String::new(),
            link_count: 0,
        })
    }
}

fn test_services() -> McpServices {
    McpServices {
        fetcher: Arc::new(NoopFetcher),
        search: Arc::new(NoopSearch),
        extractor: Arc::new(NoopExtract),
        challenge_solver: None,
        cdp_bridge: None,
    }
}

const ACTION_TOKENS: &[&str] = &[
    "",
    "  ",
    "x",
    "twitter",
    "TWITTER",
    "linkedin",
    "insta",
    "instagram",
    "tiktok",
    "fb",
    "facebook",
    "hunter",
    "mcp-search",
    "skill",
    "files",
    "cve",
    "sec",
    "seo",
    "site-check",
    "HELP",
    "status",
    "日本語",
    "🚀",
    "a-b-c",
    "../secret",
    "null",
    "βγδ",
];

#[test]
fn normalize_tool_name_handles_unicode_and_is_idempotent() {
    let mut rng = Rng::new(0xB5_AA_C9_00_01);

    for _ in 0..400 {
        let count = rng.next_usize(4);
        let mut raw = String::new();
        for _ in 0..count {
            raw.push_str(rng.choose(ACTION_TOKENS));
        }
        let once = normalize_tool_name(&raw);
        let twice = normalize_tool_name(&once);
        assert_eq!(
            once, twice,
            "normalize_tool_name not idempotent for {raw:?}"
        );
        assert!(!once.contains('-'));
    }

    assert_eq!(normalize_tool_name("Twitter"), "social");
    assert_eq!(normalize_tool_name("site-check"), "site_check");
    assert_eq!(normalize_tool_name("hunter"), "osint");
    assert_eq!(normalize_tool_name("files"), "local");
}

#[tokio::test]
async fn bs_run_coerce_and_dispatch_never_panic_on_arbitrary_payloads() {
    let server = McpServer::new(test_services(), McpConfig::default());
    let mut rng = Rng::new(0xB5_AA_C9_00_02);
    let weird_values: Vec<Value> = vec![
        Value::Null,
        json!(true),
        json!(false),
        json!(0),
        json!(-42),
        json!(1.25),
        json!(""),
        json!("   "),
        json!("{bad json"),
        json!("{\"q\": \"rust\", \"limit\": \"5\",}"),
        json!("[]"),
        json!("123"),
        json!(["hn", "reddit"]),
        json!({"nested": "日本語 🚀"}),
        json!("true"),
        json!("FALSE"),
        json!("-999"),
        json!("1e300"),
    ];

    for i in 0..120 {
        let action = if i % 5 == 0 {
            weird_values[rng.next_usize(weird_values.len())].clone()
        } else {
            json!(rng.choose(ACTION_TOKENS))
        };
        let params_json = weird_values[rng.next_usize(weird_values.len())].clone();
        let limit = weird_values[rng.next_usize(weird_values.len())].clone();
        let query = weird_values[rng.next_usize(weird_values.len())].clone();

        let msg = json!({
            "jsonrpc": "2.0",
            "id": i,
            "method": "tools/call",
            "params": {
                "name": "bs_run",
                "arguments": {
                    "action": action,
                    "query": query,
                    "limit": limit,
                    "params_json": params_json,
                }
            }
        });
        let outcome = server.handle_value(msg).await;
        assert!(outcome.is_some());
    }
}

#[tokio::test]
async fn batch_validation_rejects_invalid_duplicate_and_cyclic_dags() {
    let services = test_services();
    let cache = PageCache::new();

    // 1. Empty steps.
    let empty_req = parse_batch_request(json!({ "steps": [] }).as_object().unwrap()).unwrap();
    assert!(run_batch(empty_req, &services, &cache, true).await.is_err());

    // 2. Missing / non-array steps.
    assert!(parse_batch_request(&Map::new()).is_err());
    assert!(parse_batch_request(json!({ "steps": "nope" }).as_object().unwrap()).is_err());

    // 3. Exceeds MAX_BATCH_STEPS.
    let too_many: Vec<Value> = (0..=MAX_BATCH_STEPS)
        .map(|i| json!({ "id": format!("s{i}"), "tool": "help" }))
        .collect();
    let over_req = parse_batch_request(json!({ "steps": too_many }).as_object().unwrap()).unwrap();
    assert!(run_batch(over_req, &services, &cache, true).await.is_err());

    // 4. Duplicate step IDs.
    let dup_req = parse_batch_request(
        json!({
            "steps": [
                { "id": "dup", "tool": "help" },
                { "id": "dup", "tool": "status" }
            ]
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    assert!(run_batch(dup_req, &services, &cache, true).await.is_err());

    // 5. Invalid step ID characters (Unicode / path separators).
    for bad_id in ["a b", "../x", "日本語", "a.b"] {
        let req = parse_batch_request(
            json!({ "steps": [{ "id": bad_id, "tool": "help" }] })
                .as_object()
                .unwrap(),
        )
        .unwrap();
        assert!(
            run_batch(req, &services, &cache, true).await.is_err(),
            "expected invalid step id {bad_id:?} to fail"
        );
    }

    // 6. Self-dependency.
    let self_req = parse_batch_request(
        json!({ "steps": [{ "id": "a", "tool": "help", "depends_on": ["a"] }] })
            .as_object()
            .unwrap(),
    )
    .unwrap();
    assert!(run_batch(self_req, &services, &cache, true).await.is_err());

    // 7. 2-node and 3-node cycles.
    let cyc2 = parse_batch_request(
        json!({
            "steps": [
                { "id": "a", "tool": "help", "depends_on": ["b"] },
                { "id": "b", "tool": "status", "depends_on": ["a"] }
            ]
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    assert!(run_batch(cyc2, &services, &cache, true).await.is_err());

    let cyc3 = parse_batch_request(
        json!({
            "steps": [
                { "id": "a", "tool": "help", "depends_on": ["c"] },
                { "id": "b", "tool": "status", "depends_on": ["a"] },
                { "id": "c", "tool": "help", "depends_on": ["b"] }
            ]
        })
        .as_object()
        .unwrap(),
    )
    .unwrap();
    assert!(run_batch(cyc3, &services, &cache, true).await.is_err());

    // 8. Recursive `batch` step rejected.
    let rec_req = parse_batch_request(
        json!({ "steps": [{ "id": "nested", "tool": "batch" }] })
            .as_object()
            .unwrap(),
    )
    .unwrap();
    assert!(run_batch(rec_req, &services, &cache, true).await.is_err());

    // 9. Unknown tool rejected.
    let unk_req = parse_batch_request(
        json!({ "steps": [{ "id": "u", "tool": "definitely_not_a_tool" }] })
            .as_object()
            .unwrap(),
    )
    .unwrap();
    assert!(run_batch(unk_req, &services, &cache, true).await.is_err());

    // 10. Unknown dependency rejected.
    let bad_dep = parse_batch_request(
        json!({ "steps": [{ "id": "a", "tool": "help", "depends_on": ["missing"] }] })
            .as_object()
            .unwrap(),
    )
    .unwrap();
    assert!(run_batch(bad_dep, &services, &cache, true).await.is_err());
}

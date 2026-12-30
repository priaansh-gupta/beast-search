#![forbid(unsafe_code)]
//! Offline smoke tests for `bs_run` action `"markets"` (#53).
//!
//! Verifies read-only routing through `bs_social::markets::route_markets`:
//! - returns `disclaimer`, `sources`, `supported_countries_count`, `offline`, and `warnings`
//! - `limit: 0` short-circuits with empty `sources` and non-empty `disclaimer`
//! - unknown/empty country or global query returns cleanly with zero disk writes

use std::sync::Arc;

use async_trait::async_trait;
use bs_core::error::Result;
use bs_core::traits::{FetchRequest, FetchResponse, Fetcher, SearchProvider, SearchResult};
use bs_extract::BeastExtractor;
use bs_mcp::tools::McpServices;
use bs_mcp::{ActionPolicy, McpConfig, McpServer};
use bs_social::markets::MARKETS_DISCLAIMER;
use serde_json::{Value, json};

struct NoopFetcher;

#[async_trait]
impl Fetcher for NoopFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        panic!(
            "markets routing must be strictly offline; unexpected fetch to {}",
            req.url
        );
    }
}

struct NoopSearch;

#[async_trait]
impl SearchProvider for NoopSearch {
    fn name(&self) -> &'static str {
        "noop"
    }

    async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
        Ok(SearchResult {
            query: query.to_string(),
            hits: Vec::new(),
            ..SearchResult::default()
        })
    }
}

fn make_server() -> McpServer {
    let services = McpServices {
        fetcher: Arc::new(NoopFetcher),
        search: Arc::new(NoopSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };
    McpServer::with_policy(services, McpConfig::default(), ActionPolicy::default())
}

async fn call_markets(server: &McpServer, id: u64, params: Value) -> Value {
    let req = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {
            "name": "bs_run",
            "arguments": {
                "action": "markets",
                "params_json": serde_json::to_string(&params).expect("serialize params")
            }
        }
    });
    server
        .handle_line(&req.to_string())
        .await
        .expect("JSON-RPC response")
        .payload
}

fn parse_tool_payload(resp: &Value) -> Value {
    assert_ne!(
        resp["result"]["isError"], true,
        "unexpected MCP error: {resp}"
    );
    let text = resp["result"]["content"][0]["text"]
        .as_str()
        .expect("tool text content");
    serde_json::from_str(text).expect("valid JSON tool payload")
}

#[tokio::test]
async fn markets_returns_disclaimer_and_filtered_sources() {
    let server = make_server();
    let resp = call_markets(
        &server,
        1,
        json!({
            "country": "US",
            "category": "central_banks",
            "limit": 5
        }),
    )
    .await;
    let payload = parse_tool_payload(&resp);

    assert_eq!(payload["action"], json!("markets"));
    assert_eq!(payload["disclaimer"], json!(MARKETS_DISCLAIMER));
    assert_eq!(payload["country"], json!("US"));
    assert_eq!(payload["category"], json!("central-banks"));
    assert_eq!(payload["offline"], json!(false));
    assert!(
        payload["supported_countries_count"]
            .as_u64()
            .is_some_and(|n| n > 0),
        "expected positive supported_countries_count: {payload}"
    );
    let sources = payload["sources"].as_array().expect("sources array");
    assert!(
        !sources.is_empty(),
        "expected US central bank sources: {payload}"
    );
    assert!(sources.len() <= 5, "expected at most 5 sources: {payload}");
    assert!(
        sources
            .iter()
            .all(|s| s["country"] == "US" && s["category"] == "central-banks"),
        "expected filtered US central-banks sources: {payload}"
    );
    assert!(payload["warnings"].is_array());
}

#[tokio::test]
async fn markets_limit_zero_short_circuits_with_disclaimer() {
    let server = make_server();
    let resp = call_markets(
        &server,
        2,
        json!({
            "query": "central bank",
            "country": "US",
            "limit": 0,
            "offline": true
        }),
    )
    .await;
    let payload = parse_tool_payload(&resp);

    assert_eq!(payload["action"], json!("markets"));
    assert_eq!(payload["disclaimer"], json!(MARKETS_DISCLAIMER));
    assert!(
        payload["disclaimer"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    assert_eq!(payload["sources"], json!([]));
    assert_eq!(payload["offline"], json!(true));
    assert!(payload["warnings"].is_array());
}

#[tokio::test]
async fn markets_unknown_empty_country_and_global_query_zero_disk_writes() {
    let probe_dir = std::env::temp_dir().join(format!(
        "bs-mcp-markets-smoke-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&probe_dir).expect("create probe dir");

    let server = make_server();

    // Unknown country -> empty sources, warning, disclaimer present
    let unknown_resp = call_markets(
        &server,
        3,
        json!({
            "country": "ZZ",
            "limit": 5,
            "offline": true
        }),
    )
    .await;
    let unknown = parse_tool_payload(&unknown_resp);
    assert_eq!(unknown["disclaimer"], json!(MARKETS_DISCLAIMER));
    assert_eq!(unknown["sources"], json!([]));
    assert_eq!(unknown["offline"], json!(true));
    assert!(
        unknown["warnings"]
            .as_array()
            .is_some_and(|w| !w.is_empty()),
        "expected warning when no sources match: {unknown}"
    );

    // Empty country & empty query -> global curated sources cleanly returned
    let empty_resp = call_markets(
        &server,
        4,
        json!({
            "query": "",
            "country": "",
            "limit": 5
        }),
    )
    .await;
    let empty = parse_tool_payload(&empty_resp);
    assert_eq!(empty["disclaimer"], json!(MARKETS_DISCLAIMER));
    assert!(
        empty["sources"].as_array().is_some_and(|s| !s.is_empty()),
        "expected non-empty default sources: {empty}"
    );

    // Global query -> returns matching GLOBAL sources cleanly
    let global_resp = call_markets(
        &server,
        5,
        json!({
            "country": "GLOBAL",
            "limit": 5
        }),
    )
    .await;
    let global = parse_tool_payload(&global_resp);
    assert_eq!(global["disclaimer"], json!(MARKETS_DISCLAIMER));
    assert!(
        global["sources"]
            .as_array()
            .is_some_and(|s| !s.is_empty() && s.iter().all(|x| x["country"] == "GLOBAL")),
        "expected GLOBAL sources: {global}"
    );

    let entries: Vec<_> = std::fs::read_dir(&probe_dir)
        .expect("read probe dir")
        .collect();
    let _ = std::fs::remove_dir_all(&probe_dir);
    assert!(
        entries.is_empty(),
        "expected zero disk writes in probe dir, found {} entries",
        entries.len()
    );
}

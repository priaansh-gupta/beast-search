#![forbid(unsafe_code)]
//! Deterministic offline test matrix for `bs-mcp` public contracts.
//!
//! Covers:
//! - All 53 canonical `BS_RUN_ACTIONS` via `compact_action_schema` & `action_help_card`
//! - `bs_run_tool_definition_all` read-only annotations & strict schema properties
//! - `discover_tool_definitions`, `compact_tool_schema`, `compact_tool_definitions`
//! - `resources/list`, `resources/templates/list`, `resources/read` (7 guides + schemas + errors)
//! - `normalize_tool_name` coercion (casing, hyphens, whitespace, aliases)
//! - `bs_run` `tools/call` coercion (`params_json`, `limit`, batch recursive rejection, policy)
//! - `ErrorEnvelope` mapping across error codes

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use bs_core::error::Result;
use bs_core::ssrf::validate_public_http_url;
use bs_core::traits::{
    FetchRequest, FetchResponse, Fetcher, SearchHit, SearchProvider, SearchResult,
};
use bs_extract::BeastExtractor;
use bs_mcp::discover::{
    DEFAULT_DISCOVER_LIMIT, MAX_DISCOVER_LIMIT, compact_tool_definitions, compact_tool_schema,
    discover_tool_definitions,
};
use bs_mcp::normalize_tool_name;
use bs_mcp::tools::{
    BS_RUN_ACTIONS, BS_RUN_BATCH_ACTIONS, DEFAULT_LIMIT, MAX_BATCH_URLS, MAX_LIMIT, MAX_SNIPPET,
    McpServices, action_help_card, bs_run_tool_definition, bs_run_tool_definition_all,
    compact_action_schema, is_bs_run_action, parse_tools_list, validate_cdp_url,
};
use bs_mcp::{ActionPolicy, DEFAULT_CACHE_TTL_MS, McpConfig, McpServer};
use bytes::Bytes;
use serde_json::{Value, json};

struct OfflineMockFetcher;

#[async_trait]
impl Fetcher for OfflineMockFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        validate_public_http_url(&req.url)?;
        Ok(FetchResponse {
            url: req.url,
            status: 200,
            content_type: "text/html".to_string(),
            charset: Some("utf-8".to_string()),
            headers: Vec::new(),
            body: Bytes::from_static(b"<html><body><p>Offline mock</p></body></html>"),
            title: Some("Offline Mock".to_string()),
            text: Some("Offline mock content".to_string()),
            elapsed_ms: 1,
        })
    }
}

struct OfflineMockSearch;

#[async_trait]
impl SearchProvider for OfflineMockSearch {
    fn name(&self) -> &'static str {
        "offline-mock"
    }

    async fn search(&self, query: &str, limit: usize) -> Result<SearchResult> {
        let count = limit.min(5);
        let hits = (0..count)
            .map(|i| SearchHit {
                title: format!("Result {i} for {query}"),
                url: format!("https://mock.example/{i}"),
                snippet: format!("Snippet {i}"),
                engine: "offline-mock".to_string(),
                score: 1.0,
            })
            .collect();
        Ok(SearchResult {
            query: query.to_string(),
            hits,
            ..Default::default()
        })
    }
}

fn make_server() -> McpServer {
    make_server_with_policy(ActionPolicy::default())
}

fn make_server_with_policy(policy: ActionPolicy) -> McpServer {
    let services = McpServices {
        fetcher: Arc::new(OfflineMockFetcher),
        search: Arc::new(OfflineMockSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    };
    McpServer::with_policy(services, McpConfig::default(), policy)
}

async fn rpc(server: &McpServer, id: u64, method: &str, params: Value) -> Value {
    let req = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params
    });
    server
        .handle_line(&req.to_string())
        .await
        .expect("rpc outcome")
        .payload
}

async fn call_bs_run(server: &McpServer, id: u64, args: Value) -> Value {
    rpc(
        server,
        id,
        "tools/call",
        json!({ "name": "bs_run", "arguments": args }),
    )
    .await
}

fn extract_text(payload: &Value) -> &str {
    payload["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
}

// ---------------------------------------------------------------------------
// 1. Canonical 53 actions: invariants, schema & help cards
// ---------------------------------------------------------------------------

#[test]
fn canonical_bs_run_actions_count_is_53_unique() {
    assert_eq!(BS_RUN_ACTIONS.len(), 53);
    let set: HashSet<&str> = BS_RUN_ACTIONS.iter().copied().collect();
    assert_eq!(set.len(), 53);
    assert!(set.contains("markets"));
    assert!(set.contains("batch"));
}

#[test]
fn canonical_bs_run_batch_actions_count_is_52_excluding_batch() {
    assert_eq!(BS_RUN_BATCH_ACTIONS.len(), 52);
    assert!(!BS_RUN_BATCH_ACTIONS.contains(&"batch"));
    for a in BS_RUN_BATCH_ACTIONS {
        assert!(is_bs_run_action(a), "{a} should be a valid bs_run action");
    }
}

#[test]
fn is_bs_run_action_rejects_unknown_and_empty() {
    assert!(!is_bs_run_action(""));
    assert!(!is_bs_run_action("nonexistent_action"));
    assert!(!is_bs_run_action("shell_exec"));
}

#[test]
fn tool_definition_all_is_read_only_and_lists_53_actions() {
    let def = bs_run_tool_definition_all();
    assert_eq!(def["name"], json!("bs_run"));
    assert_eq!(def["annotations"]["readOnlyHint"], json!(true));
    let action_enum = def["inputSchema"]["properties"]["action"]["enum"]
        .as_array()
        .expect("action enum");
    assert_eq!(action_enum.len(), 53);
}

#[test]
fn tool_definition_filtered_subsets_allowed_actions() {
    let allowed = vec![
        "search".to_string(),
        "fetch".to_string(),
        "help".to_string(),
    ];
    let def = bs_run_tool_definition(&allowed);
    let action_enum = def["inputSchema"]["properties"]["action"]["enum"]
        .as_array()
        .expect("action enum");
    assert_eq!(action_enum.len(), 3);
}

macro_rules! action_contract_tests {
    ($($name:ident => $action:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(is_bs_run_action($action));
                let schema = compact_action_schema($action)
                    .unwrap_or_else(|| panic!("missing compact_action_schema for {}", $action));
                assert!(schema.is_object(), "schema for {} must be object", $action);
                let card = action_help_card($action)
                    .unwrap_or_else(|e| panic!("missing action_help_card for {}: {e}", $action));
                assert!(!card.trim().is_empty(), "empty help card for {}", $action);
                assert!(card.contains($action), "help card should mention {}", $action);
            }
        )+
    };
}

action_contract_tests! {
    contract_search => "search",
    contract_search_batch => "search_batch",
    contract_fetch => "fetch",
    contract_fetch_batch => "fetch_batch",
    contract_extract => "extract",
    contract_map => "map",
    contract_research => "research",
    contract_batch => "batch",
    contract_git => "git",
    contract_docs => "docs",
    contract_pkg => "pkg",
    contract_dataset => "dataset",
    contract_apis => "apis",
    contract_free => "free",
    contract_ui => "ui",
    contract_fonts => "fonts",
    contract_colors => "colors",
    contract_design => "design",
    contract_audit => "audit",
    contract_news => "news",
    contract_reddit => "reddit",
    contract_youtube => "youtube",
    contract_social => "social",
    contract_doomscroll => "doomscroll",
    contract_intent => "intent",
    contract_communities => "communities",
    contract_media => "media",
    contract_music => "music",
    contract_papers => "papers",
    contract_patents => "patents",
    contract_books => "books",
    contract_academia => "academia",
    contract_jobs => "jobs",
    contract_startups => "startups",
    contract_investors => "investors",
    contract_sponsors => "sponsors",
    contract_maps => "maps",
    contract_visas => "visas",
    contract_shop => "shop",
    contract_deals => "deals",
    contract_watch => "watch",
    contract_prospects => "prospects",
    contract_safety => "safety",
    contract_legal => "legal",
    contract_markets => "markets",
    contract_osint => "osint",
    contract_vuln => "vuln",
    contract_site_check => "site_check",
    contract_skill_search => "skill_search",
    contract_local => "local",
    contract_analytics => "analytics",
    contract_status => "status",
    contract_help => "help",
}

#[test]
fn compact_action_schema_returns_none_for_unknown() {
    assert!(compact_action_schema("totally_unknown").is_none());
    assert!(compact_action_schema("").is_none());
}

#[test]
fn action_help_card_errors_on_unknown_action() {
    assert!(action_help_card("totally_unknown").is_err());
}

#[test]
fn action_help_card_default_empty_returns_grouped_index() {
    let index = action_help_card("").expect("index");
    assert!(index.contains("53"));
    assert!(index.contains("markets"));
    assert!(index.contains("search"));
}

// ---------------------------------------------------------------------------
// 2. Discover tool definitions & schema compaction
// ---------------------------------------------------------------------------

#[test]
fn discover_tool_definitions_exposes_two_sorted_read_only_tools() {
    let tools = discover_tool_definitions();
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0]["name"], json!("call_tool"));
    assert_eq!(tools[1]["name"], json!("search_tools"));
    for t in &tools {
        assert_eq!(t["annotations"]["readOnlyHint"], json!(true));
    }
}

#[test]
fn discover_limits_are_sane() {
    assert_eq!(DEFAULT_DISCOVER_LIMIT, 10);
    assert_eq!(MAX_DISCOVER_LIMIT, 50);
    assert_eq!(DEFAULT_LIMIT, 8);
    assert_eq!(MAX_LIMIT, 20);
    assert_eq!(MAX_SNIPPET, 500);
    assert_eq!(MAX_BATCH_URLS, 8);
}

#[test]
fn compact_tool_schema_drops_annotations_and_preserves_structure() {
    let tool = json!({
        "name": "example",
        "description": "A very detailed tool description that explains everything in depth for agents.",
        "inputSchema": {
            "type": "object",
            "required": ["query"],
            "properties": {
                "query": {"type": "string"},
                "mode": {"type": "string", "enum": ["fast", "deep"]}
            }
        },
        "annotations": {"readOnlyHint": true, "openWorldHint": true}
    });
    let compact = compact_tool_schema(&tool);
    assert_eq!(compact["name"], json!("example"));
    assert!(compact.get("annotations").is_none());
    assert_eq!(compact["inputSchema"]["type"], json!("object"));
    assert_eq!(compact["inputSchema"]["required"], json!(["query"]));
    assert_eq!(
        compact["inputSchema"]["properties"]["mode"]["enum"],
        json!(["fast", "deep"])
    );
}

#[test]
fn compact_tool_definitions_sorts_alphabetically() {
    let tools = vec![
        json!({"name": "zebra", "description": "z"}),
        json!({"name": "alpha", "description": "a"}),
    ];
    let compacted = compact_tool_definitions(tools);
    assert_eq!(compacted[0]["name"], json!("alpha"));
    assert_eq!(compacted[1]["name"], json!("zebra"));
}

#[test]
fn compact_tool_schema_non_object_passthrough() {
    let val = json!("scalar");
    assert_eq!(compact_tool_schema(&val), val);
}

// ---------------------------------------------------------------------------
// 3. Resources list / templates / read
// ---------------------------------------------------------------------------

#[tokio::test]
async fn resources_list_returns_7_markdown_guides_with_cache_meta() {
    let server = make_server();
    let out = rpc(&server, 1, "resources/list", json!({})).await;
    let res = out["result"]["resources"].as_array().expect("resources");
    assert_eq!(res.len(), 7);
    assert_eq!(out["result"]["ttlMs"], json!(DEFAULT_CACHE_TTL_MS));
    assert_eq!(out["result"]["cacheScope"], json!("public"));
    for item in res {
        assert!(item["uri"].as_str().unwrap().starts_with("bs://ref/"));
        assert_eq!(item["mimeType"], json!("text/markdown"));
    }
}

#[tokio::test]
async fn resources_templates_list_exposes_ref_and_schema_templates() {
    let server = make_server();
    let out = rpc(&server, 2, "resources/templates/list", json!({})).await;
    let tmpl = out["result"]["resourceTemplates"]
        .as_array()
        .expect("templates");
    assert_eq!(tmpl.len(), 2);
    let uris: Vec<&str> = tmpl
        .iter()
        .filter_map(|t| t["uriTemplate"].as_str())
        .collect();
    assert!(uris.contains(&"bs://ref/{slug}"));
    assert!(uris.contains(&"bs://schema/{action}"));
}

#[tokio::test]
async fn resources_read_all_listed_ref_guides_succeed() {
    let server = make_server();
    let list = rpc(&server, 1, "resources/list", json!({})).await;
    let res = list["result"]["resources"].as_array().expect("resources");
    for (i, item) in res.iter().enumerate() {
        let uri = item["uri"].as_str().expect("uri");
        let read = rpc(
            &server,
            10 + i as u64,
            "resources/read",
            json!({"uri": uri}),
        )
        .await;
        assert_eq!(
            read["result"]["contents"][0]["mimeType"],
            json!("text/markdown")
        );
        assert!(
            !read["result"]["contents"][0]["text"]
                .as_str()
                .unwrap()
                .is_empty()
        );
    }
}

#[tokio::test]
async fn resources_read_schema_for_search_and_markets() {
    let server = make_server();
    for action in ["search", "markets", "batch", "research"] {
        let uri = format!("bs://schema/{action}");
        let read = rpc(&server, 20, "resources/read", json!({"uri": uri})).await;
        assert_eq!(
            read["result"]["contents"][0]["mimeType"],
            json!("application/json")
        );
        let text = read["result"]["contents"][0]["text"].as_str().unwrap();
        let parsed: Value = serde_json::from_str(text).expect("valid schema json");
        assert!(parsed.is_object());
    }
}

#[tokio::test]
async fn resources_read_missing_uri_returns_invalid_params() {
    let server = make_server();
    let out = rpc(&server, 30, "resources/read", json!({})).await;
    assert_eq!(out["error"]["code"], json!(-32602));
}

#[tokio::test]
async fn resources_read_unknown_ref_slug_returns_not_found() {
    let server = make_server();
    let out = rpc(
        &server,
        31,
        "resources/read",
        json!({"uri": "bs://ref/does-not-exist"}),
    )
    .await;
    assert_eq!(out["error"]["code"], json!(-32002));
}

#[tokio::test]
async fn resources_read_unknown_schema_action_returns_not_found() {
    let server = make_server();
    let out = rpc(
        &server,
        32,
        "resources/read",
        json!({"uri": "bs://schema/nonexistent"}),
    )
    .await;
    assert_eq!(out["error"]["code"], json!(-32002));
}

#[tokio::test]
async fn resources_read_unknown_scheme_returns_not_found() {
    let server = make_server();
    let out = rpc(
        &server,
        33,
        "resources/read",
        json!({"uri": "file:///etc/passwd"}),
    )
    .await;
    assert_eq!(out["error"]["code"], json!(-32002));
}

// ---------------------------------------------------------------------------
// 4. Coercion via normalize_tool_name & bs_run tools/call
// ---------------------------------------------------------------------------

#[test]
fn normalize_tool_name_handles_case_hyphens_and_whitespace() {
    assert_eq!(normalize_tool_name("  Search-Batch  "), "search_batch");
    assert_eq!(normalize_tool_name("SITE-CHECK"), "site_check");
    assert_eq!(normalize_tool_name("skill-search"), "skill_search");
    assert_eq!(normalize_tool_name("fetch_batch"), "fetch_batch");
}

#[test]
fn normalize_tool_name_resolves_empty_safely() {
    assert_eq!(normalize_tool_name("   "), "");
}

#[test]
fn parse_tools_list_trims_and_dedups_csv() {
    let parsed = parse_tools_list(" search, fetch , , site-check ");
    assert!(parsed.contains(&"search".to_string()));
    assert!(parsed.contains(&"fetch".to_string()));
    assert!(parsed.contains(&"site_check".to_string()));
}

#[test]
fn validate_cdp_url_accepts_ws_and_wss_and_rejects_http() {
    assert!(validate_cdp_url("ws://127.0.0.1:9222/devtools/browser").is_ok());
    assert!(validate_cdp_url("wss://127.0.0.1:9222/devtools/browser").is_ok());
    assert!(validate_cdp_url("http://127.0.0.1:9222").is_err());
    assert!(validate_cdp_url("ftp://127.0.0.1:9222").is_err());
    assert!(validate_cdp_url("not-a-url").is_err());
}

#[tokio::test]
async fn bs_run_unknown_action_returns_error_envelope() {
    let server = make_server();
    let out = call_bs_run(&server, 40, json!({"action": "no_such_action"})).await;
    assert_eq!(out["result"]["isError"], json!(true));
    let text = extract_text(&out);
    assert!(text.contains("UNKNOWN_ACTION") || text.contains("unknown"));
}

#[tokio::test]
async fn bs_run_missing_action_returns_error_envelope() {
    let server = make_server();
    let out = call_bs_run(&server, 41, json!({"query": "rust"})).await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_invalid_params_json_string_returns_error_envelope() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        42,
        json!({"action": "search", "query": "rust", "params_json": "{not valid json"}),
    )
    .await;
    assert_eq!(out["result"]["isError"], json!(true));
    let text = extract_text(&out);
    assert!(text.contains("INVALID_ARGS") || text.contains("params_json"));
}

#[tokio::test]
async fn bs_run_search_succeeds_with_offline_mock() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        43,
        json!({"action": "search", "query": "rust", "limit": 3}),
    )
    .await;
    assert_ne!(out["result"]["isError"], json!(true));
    let text = extract_text(&out);
    assert!(text.contains("mock.example"));
}

#[tokio::test]
async fn bs_run_help_index_and_per_action_succeed() {
    let server = make_server();
    let idx = call_bs_run(&server, 44, json!({"action": "help"})).await;
    assert_ne!(idx["result"]["isError"], json!(true));
    assert!(extract_text(&idx).contains("53"));

    let card = call_bs_run(&server, 45, json!({"action": "help", "query": "markets"})).await;
    assert_ne!(card["result"]["isError"], json!(true));
    assert!(extract_text(&card).contains("markets"));
}

#[tokio::test]
async fn bs_run_policy_deny_returns_action_denied_envelope() {
    let policy = ActionPolicy::from_spec(None, Some("search"), Some("fetch"));
    let server = make_server_with_policy(policy);
    let out = call_bs_run(
        &server,
        46,
        json!({"action": "fetch", "url": "https://example.com"}),
    )
    .await;
    assert_eq!(out["result"]["isError"], json!(true));
    let text = extract_text(&out);
    assert!(text.contains("ACTION_DENIED_BY_POLICY"));
}

#[tokio::test]
async fn bs_run_policy_allow_permits_listed_action() {
    let policy = ActionPolicy::from_spec(None, Some("search,help"), None);
    let server = make_server_with_policy(policy);
    let ok = call_bs_run(&server, 47, json!({"action": "help"})).await;
    assert_ne!(ok["result"]["isError"], json!(true));
    let denied = call_bs_run(&server, 48, json!({"action": "status"})).await;
    assert_eq!(denied["result"]["isError"], json!(true));
    assert!(extract_text(&denied).contains("ACTION_DENIED_BY_POLICY"));
}

#[tokio::test]
async fn bs_run_recursive_batch_action_is_rejected() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        49,
        json!({
            "action": "batch",
            "batch": [{"id": "s1", "action": "batch"}]
        }),
    )
    .await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_ssrf_loopback_fetch_is_blocked() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        50,
        json!({"action": "fetch", "url": "http://127.0.0.1:8080/secret"}),
    )
    .await;
    assert_eq!(out["result"]["isError"], json!(true));
    let lower = extract_text(&out).to_ascii_lowercase();
    assert!(
        lower.contains("ssrf")
            || lower.contains("loopback")
            || lower.contains("blocked")
            || lower.contains("non-public")
            || lower.contains("not a public")
            || lower.contains("private"),
        "unexpected error text: {}",
        extract_text(&out)
    );
}

#[tokio::test]
async fn bs_run_ssrf_metadata_ip_is_blocked() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        51,
        json!({"action": "fetch", "url": "http://169.254.169.254/latest/meta-data/"}),
    )
    .await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_status_returns_healthy_payload() {
    let server = make_server();
    let out = call_bs_run(&server, 52, json!({"action": "status"})).await;
    assert_ne!(out["result"]["isError"], json!(true));
    assert!(!extract_text(&out).is_empty());
}

#[tokio::test]
async fn bs_run_search_alias_casing_and_whitespace_coerce() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        53,
        json!({"action": "  SEARCH  ", "query": "rust", "limit": 2}),
    )
    .await;
    assert_ne!(out["result"]["isError"], json!(true));
    assert!(extract_text(&out).contains("mock.example"));
}

#[tokio::test]
async fn bs_run_empty_search_query_returns_error() {
    let server = make_server();
    let out = call_bs_run(&server, 54, json!({"action": "search", "query": "   "})).await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_bang_search_query_returns_error() {
    let server = make_server();
    let out = call_bs_run(&server, 55, json!({"action": "search", "query": "!! rust"})).await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_fetch_with_params_json_string_coerces() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        56,
        json!({
            "action": "fetch",
            "url": "https://example.com/page",
            "params_json": "{\"format\":\"text\"}"
        }),
    )
    .await;
    assert_ne!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_params_json_array_is_rejected() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        57,
        json!({
            "action": "search",
            "query": "rust",
            "params_json": "[1,2,3]"
        }),
    )
    .await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_params_json_null_is_accepted_on_search() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        58,
        json!({
            "action": "search",
            "query": "rust",
            "params_json": null
        }),
    )
    .await;
    assert_ne!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_tools_list_exposes_only_bs_run() {
    let server = make_server();
    let out = rpc(&server, 59, "tools/list", json!({})).await;
    let tools = out["result"]["tools"].as_array().expect("tools");
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], json!("bs_run"));
}

#[tokio::test]
async fn bs_run_unknown_mcp_tool_name_returns_error() {
    let server = make_server();
    let out = rpc(
        &server,
        60,
        "tools/call",
        json!({"name": "totally_fake_tool", "arguments": {}}),
    )
    .await;
    assert!(out.get("error").is_some() || out["result"]["isError"] == json!(true));
}

#[tokio::test]
async fn bs_run_unknown_jsonrpc_method_returns_method_not_found() {
    let server = make_server();
    let out = rpc(&server, 61, "nonexistent/method", json!({})).await;
    assert_eq!(out["error"]["code"], json!(-32601));
}

#[tokio::test]
async fn bs_run_action_policy_read_only_profile_allows_help_and_search() {
    let policy = ActionPolicy::from_spec(Some("read_only"), None, None);
    assert!(policy.is_allowed("help"));
    assert!(policy.is_allowed("search"));
}

#[tokio::test]
async fn bs_run_action_policy_deny_takes_precedence_over_allow() {
    let policy = ActionPolicy::from_spec(None, Some("search,fetch"), Some("fetch"));
    assert!(policy.is_allowed("search"));
    assert!(!policy.is_allowed("fetch"));
}

#[tokio::test]
async fn bs_run_action_policy_empty_allows_all_canonical_actions() {
    let policy = ActionPolicy::default();
    for action in BS_RUN_ACTIONS {
        assert!(policy.is_allowed(action), "{action} should be allowed");
    }
}

#[tokio::test]
async fn bs_run_help_unknown_action_query_handles_gracefully() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        62,
        json!({"action": "help", "query": "nonexistent_xyz"}),
    )
    .await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_batch_empty_array_is_rejected() {
    let server = make_server();
    let out = call_bs_run(&server, 63, json!({"action": "batch", "batch": []})).await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_batch_executes_single_help_step() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        64,
        json!({
            "action": "batch",
            "batch": [{"id": "h1", "action": "help", "query": "search"}]
        }),
    )
    .await;
    assert_ne!(out["result"]["isError"], json!(true));
    assert!(extract_text(&out).contains("search"));
}

#[tokio::test]
async fn bs_run_batch_limit_over_32_steps_is_rejected() {
    let server = make_server();
    let steps: Vec<Value> = (0..33)
        .map(|i| json!({"id": format!("s{i}"), "action": "help"}))
        .collect();
    let out = call_bs_run(&server, 65, json!({"action": "batch", "batch": steps})).await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_colors_contrast_runs_pure_offline() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        66,
        json!({
            "action": "colors",
            "params_json": "{\"action\":\"contrast\",\"a\":\"#000000\",\"b\":\"#ffffff\"}"
        }),
    )
    .await;
    assert_ne!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_fonts_scale_runs_pure_offline() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        67,
        json!({
            "action": "fonts",
            "params_json": "{\"scale\":true,\"base_px\":16}"
        }),
    )
    .await;
    assert_ne!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_fetch_missing_url_returns_error_envelope() {
    let server = make_server();
    let out = call_bs_run(&server, 68, json!({"action": "fetch"})).await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_fetch_batch_empty_urls_returns_error() {
    let server = make_server();
    let out = call_bs_run(&server, 69, json!({"action": "fetch_batch", "urls": []})).await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_search_batch_empty_queries_returns_error() {
    let server = make_server();
    let out = call_bs_run(&server, 70, json!({"action": "search_batch"})).await;
    assert_eq!(out["result"]["isError"], json!(true));
}

#[tokio::test]
async fn bs_run_watch_status_runs_safely_in_memory_or_empty() {
    let server = make_server();
    let out = call_bs_run(
        &server,
        71,
        json!({"action": "watch", "params_json": "{\"subcommand\":\"status\"}"}),
    )
    .await;
    // Either ok or clean error envelope, never panic
    assert!(out.get("result").is_some() || out.get("error").is_some());
}

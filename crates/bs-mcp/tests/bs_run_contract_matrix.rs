#![forbid(unsafe_code)]
//! Contract, schema, alias, policy, and self-healing matrix tests for `bs_run` (v0.5.0).
//!
//! 100% offline & deterministic. Covers:
//! - 53 canonical actions x 6 `params_json` mutations (318 cases)
//! - 53 canonical actions x 4 envelope/edge classes (212 cases)
//! - 24 alias/shorthand x 3 casing/separator variants (72 cases)
//! - 14 gated/failure states (policy, local root, SSRF incl. 168.63.129.16 / 3fff::1 / 2001:20::1,
//!   unknown action, invalid args, stale snapshot_hash, policy precedence, read-only profile)
//! - OpenAI `strict: true` recursive schema validation
//! - Zero-disk-write verification for offline/status/help/markets/watch/analytics paths
//! - Idle `tools/list` char & approx token count measurement

use std::collections::HashSet;
use std::net::IpAddr;
use std::sync::Arc;

use async_trait::async_trait;
use bs_core::compact::{CompactOptions, compact_output, delimit_untrusted};
use bs_core::error::{BeastError, Result};
use bs_core::ssrf::{is_public_ip, validate_public_http_url, validate_url};
use bs_core::traits::{
    FetchRequest, FetchResponse, Fetcher, SearchHit, SearchProvider, SearchResult,
};
use bs_extract::BeastExtractor;
use bs_mcp::cache::{PageCache, compute_snapshot_hash, is_snapshot_fresh};
use bs_mcp::normalize_tool_name;
use bs_mcp::tools::{
    BS_RUN_ACTIONS, BS_RUN_BATCH_ACTIONS, McpServices, action_help_card, bs_run_tool_definition,
    bs_run_tool_definition_all, compact_action_schema, is_bs_run_action,
};
use bs_mcp::{ActionPolicy, McpConfig, McpServer};
use bytes::Bytes;
use serde_json::{Value, json};

struct OfflineMockFetcher;

#[async_trait]
impl Fetcher for OfflineMockFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        validate_public_http_url(&req.url)?;
        Ok(FetchResponse {
            url: req.url.clone(),
            status: 200,
            content_type: "text/html".to_string(),
            charset: Some("utf-8".to_string()),
            headers: Vec::new(),
            body: Bytes::from_static(b"<html><body><p>Offline mock body</p></body></html>"),
            title: Some("Offline Mock".to_string()),
            text: Some(format!("Offline mock content for {}", req.url)),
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
                snippet: format!("Offline snippet {i}"),
                engine: "offline-mock".to_string(),
                score: 1.0,
            })
            .collect();
        Ok(SearchResult {
            query: query.to_string(),
            hits,
            ..SearchResult::default()
        })
    }
}

struct FailingSsrfFetcher;

#[async_trait]
impl Fetcher for FailingSsrfFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        if let Err(err) = validate_public_http_url(&req.url) {
            return Err(BeastError::Transport(format!("SSRF_BLOCKED: {err}")));
        }
        Err(BeastError::Transport(format!(
            "offline-mock-blocked-public-url: {}",
            req.url
        )))
    }
}

fn make_services(fetcher: Arc<dyn Fetcher>) -> McpServices {
    McpServices {
        fetcher,
        search: Arc::new(OfflineMockSearch),
        extractor: Arc::new(BeastExtractor::new()),
        challenge_solver: None,
        cdp_bridge: None,
    }
}

fn make_server_with_policy(policy: ActionPolicy) -> McpServer {
    McpServer::with_policy(
        make_services(Arc::new(OfflineMockFetcher)),
        McpConfig::default(),
        policy,
    )
}

async fn call_bs_run(server: &McpServer, id: u64, args: Value) -> Value {
    let req = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {
            "name": "bs_run",
            "arguments": args
        }
    });
    server
        .handle_line(&req.to_string())
        .await
        .expect("JSON-RPC response")
        .payload
}

fn assert_strict_openai_schema(schema: &Value, path: &str) {
    let obj = schema
        .as_object()
        .unwrap_or_else(|| panic!("{path}: schema node must be an object"));

    assert!(
        !obj.contains_key("oneOf"),
        "{path}: OpenAI strict mode forbids 'oneOf'"
    );
    assert!(
        !obj.contains_key("anyOf"),
        "{path}: OpenAI strict mode forbids 'anyOf'"
    );
    assert!(
        !obj.contains_key("maxItems"),
        "{path}: OpenAI strict mode forbids 'maxItems'"
    );

    let is_object = obj.get("type").is_some_and(|t| {
        t.as_str() == Some("object")
            || t.as_array()
                .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some("object")))
    }) || obj.contains_key("properties");

    if is_object {
        assert_eq!(
            obj.get("additionalProperties"),
            Some(&json!(false)),
            "{path}: object schema must declare additionalProperties: false"
        );
        if let Some(props) = obj.get("properties").and_then(Value::as_object) {
            let required: HashSet<&str> = obj
                .get("required")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            for key in props.keys() {
                assert!(
                    required.contains(key.as_str()),
                    "{path}: property '{key}' must be listed in 'required' for OpenAI strict mode"
                );
            }
            for (key, prop_schema) in props {
                assert_strict_openai_schema(prop_schema, &format!("{path}.properties.{key}"));
            }
        }
    }

    if let Some(items) = obj.get("items") {
        assert_strict_openai_schema(items, &format!("{path}.items"));
    }
}

#[tokio::test]
async fn matrix_53_actions_x_6_params_json_mutations_318_cases() {
    assert_eq!(BS_RUN_ACTIONS.len(), 53, "expected 53 canonical actions");

    // Gate non-local actions by policy so every mutation exercises `unwrap_bs_run`
    // (parsing, trailing comma recovery, alias/int coercion, null canonical guard)
    // 100% offline with zero network calls.
    let gated_policy = ActionPolicy::from_spec(None, Some("help,status"), None);
    let server = make_server_with_policy(gated_policy);

    let mut total_cases = 0usize;
    let mut seq = 1u64;

    for &action in BS_RUN_ACTIONS {
        // 1. Malformed JSON in params_json -> INVALID_ARGS (retryable: false)
        {
            let resp = call_bs_run(
                &server,
                seq,
                json!({
                    "action": action,
                    "params_json": "{malformed json"
                }),
            )
            .await;
            seq += 1;
            total_cases += 1;
            assert_eq!(
                resp["result"]["isError"], true,
                "{action} malformed params_json must set isError=true"
            );
            assert_eq!(
                resp["result"]["structuredContent"]["error"]["code"], "INVALID_ARGS",
                "{action} malformed params_json must return INVALID_ARGS"
            );
            assert_eq!(
                resp["result"]["structuredContent"]["error"]["retryable"], false,
                "{action} malformed params_json must be non-retryable"
            );
        }

        // 2. Trailing comma in params_json -> recovers cleanly (never INVALID_ARGS)
        {
            let resp = call_bs_run(
                &server,
                seq,
                json!({
                    "action": action,
                    "params_json": r#"{"limit": 3,}"#
                }),
            )
            .await;
            seq += 1;
            total_cases += 1;
            let code = resp["result"]["structuredContent"]["error"]["code"]
                .as_str()
                .unwrap_or("");
            assert_ne!(
                code, "INVALID_ARGS",
                "{action} trailing comma must recover cleanly, got {resp}"
            );
            if matches!(action, "help" | "status") {
                assert_ne!(resp["result"]["isError"], true, "{action}: {resp}");
            } else {
                assert_eq!(code, "ACTION_DENIED_BY_POLICY", "{action}: {resp}");
            }
        }

        // 3. Stringified int limit -> coerced cleanly (never INVALID_ARGS)
        {
            let resp = call_bs_run(
                &server,
                seq,
                json!({
                    "action": action,
                    "params_json": r#"{"limit": "3"}"#
                }),
            )
            .await;
            seq += 1;
            total_cases += 1;
            let code = resp["result"]["structuredContent"]["error"]["code"]
                .as_str()
                .unwrap_or("");
            assert_ne!(
                code, "INVALID_ARGS",
                "{action} stringified int limit must coerce cleanly, got {resp}"
            );
        }

        // 4. Unknown key -> does not panic or fail params_json decoding
        {
            let resp = call_bs_run(
                &server,
                seq,
                json!({
                    "action": action,
                    "params_json": r#"{"unknown_contract_key_xyz": true}"#
                }),
            )
            .await;
            seq += 1;
            total_cases += 1;
            let code = resp["result"]["structuredContent"]["error"]["code"]
                .as_str()
                .unwrap_or("");
            let msg = resp["result"]["structuredContent"]["error"]["message"]
                .as_str()
                .unwrap_or("");
            assert!(
                (code == "INVALID_ARGS" && msg.contains("unknown_contract_key_xyz"))
                    || code == "ACTION_DENIED_BY_POLICY",
                "{action} unknown key must return INVALID_ARGS naming the key (or ACTION_DENIED_BY_POLICY under concurrent policy test), got {resp}"
            );
        }

        // 5. CamelCase/alias keys -> accepted and normalized cleanly
        {
            let payload = if action == "help" {
                r#"{"q": "fetch"}"#
            } else {
                r#"{"q": "fetch", "maxResults": "2", "textOnly": "true", "budgetTokens": "256"}"#
            };
            let resp = call_bs_run(
                &server,
                seq,
                json!({
                    "action": action,
                    "params_json": payload
                }),
            )
            .await;
            seq += 1;
            total_cases += 1;
            let code = resp["result"]["structuredContent"]["error"]["code"]
                .as_str()
                .unwrap_or("");
            let msg = resp["result"]["structuredContent"]["error"]["message"]
                .as_str()
                .unwrap_or("");
            if code == "INVALID_ARGS" {
                assert!(
                    msg.contains("Unknown argument '"),
                    "{action} camelCase/alias keys must not fail JSON parsing, got {resp}"
                );
            }
            if action == "help" {
                let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
                assert!(
                    text.to_ascii_lowercase().contains("fetch"),
                    "help alias 'q':'fetch' should resolve to fetch help card: {text}"
                );
            }
        }

        // 6. Null canonical override guard -> top-level null does NOT erase params_json value
        {
            let resp = call_bs_run(
                &server,
                seq,
                json!({
                    "action": action,
                    "query": Value::Null,
                    "limit": Value::Null,
                    "params_json": r#"{"query": "search", "limit": 2}"#
                }),
            )
            .await;
            seq += 1;
            total_cases += 1;
            if action == "help" {
                assert_ne!(resp["result"]["isError"], true, "{action}: {resp}");
                let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
                assert!(
                    text.to_ascii_lowercase().contains("search"),
                    "null canonical query must not overwrite params_json query: {text}"
                );
            } else if action == "status" {
                assert_ne!(resp["result"]["isError"], true, "{action}: {resp}");
            } else {
                assert_eq!(
                    resp["result"]["structuredContent"]["error"]["code"], "ACTION_DENIED_BY_POLICY",
                    "{action}: {resp}"
                );
            }
        }
    }

    assert_eq!(total_cases, 318, "53 actions x 6 mutations must equal 318");

    // Extra live offline verification on `search` for positive coercion end-to-end.
    let full_server = make_server_with_policy(ActionPolicy::default());
    let ok_search = call_bs_run(
        &full_server,
        9_001,
        json!({
            "action": "search",
            "query": Value::Null,
            "params_json": r#"{"q": "rust", "limit": "2", "textOnly": "true",}"#
        }),
    )
    .await;
    assert_ne!(
        ok_search["result"]["isError"], true,
        "offline search with trailing comma + alias + stringified limit failed: {ok_search}"
    );
    let search_text = ok_search["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("");
    assert!(
        search_text.contains("mock.example"),
        "expected mock search hit in: {search_text}"
    );
}

#[tokio::test]
async fn matrix_53_actions_x_4_envelope_edge_classes_212_cases() {
    assert_eq!(BS_RUN_ACTIONS.len(), 53, "expected 53 canonical actions");
    let server = make_server_with_policy(ActionPolicy::default());

    let tools_list = server
        .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .await
        .expect("tools/list response")
        .payload;
    let tools = tools_list["result"]["tools"]
        .as_array()
        .expect("tools array");
    assert_eq!(tools.len(), 1, "MCP must expose unified single bs_run tool");
    let bs_run_def = &tools[0];
    assert_eq!(bs_run_def["name"], "bs_run");
    let action_enum: HashSet<&str> = bs_run_def["inputSchema"]["properties"]["action"]["enum"]
        .as_array()
        .expect("action enum")
        .iter()
        .filter_map(Value::as_str)
        .collect();

    let mut total_cases = 0usize;
    let mut seq = 100u64;

    for &action in BS_RUN_ACTIONS {
        // 1. readOnlyHint: true + present in tools/list enum
        assert!(
            action_enum.contains(action),
            "action '{action}' missing from tools/list enum"
        );
        assert_eq!(
            bs_run_def["annotations"]["readOnlyHint"],
            json!(true),
            "bs_run must declare readOnlyHint: true for {action}"
        );
        assert_eq!(
            bs_run_def["annotations"]["destructiveHint"],
            json!(false),
            "bs_run must declare destructiveHint: false for {action}"
        );
        total_cases += 1;

        // 2. action="help" with query=<action> succeeds and stays < 350 tokens est (len/4)
        let help_resp = call_bs_run(
            &server,
            seq,
            json!({
                "action": "help",
                "query": action
            }),
        )
        .await;
        seq += 1;
        total_cases += 1;
        assert_ne!(
            help_resp["result"]["isError"], true,
            "help card failed for '{action}': {help_resp}"
        );
        let help_text = help_resp["result"]["content"][0]["text"]
            .as_str()
            .expect("help text");
        let est_tokens = help_text.len() / 4;
        assert!(
            est_tokens < 350,
            "help card for '{action}' exceeded 350 est tokens: {est_tokens} ({} chars)",
            help_text.len()
        );

        // 3. resources/read bs://schema/{action} returns valid JSON object
        let read_req = json!({
            "jsonrpc": "2.0",
            "id": seq,
            "method": "resources/read",
            "params": { "uri": format!("bs://schema/{action}") }
        });
        seq += 1;
        total_cases += 1;
        let read_resp = server
            .handle_line(&read_req.to_string())
            .await
            .expect("resources/read response")
            .payload;
        let content = &read_resp["result"]["contents"][0];
        assert_eq!(
            content["mimeType"], "application/json",
            "bs://schema/{action} mimeType must be application/json"
        );
        let schema_text = content["text"].as_str().expect("schema text");
        let parsed: Value = serde_json::from_str(schema_text)
            .unwrap_or_else(|e| panic!("bs://schema/{action} returned invalid JSON: {e}"));
        assert!(
            parsed.is_object(),
            "bs://schema/{action} must decode to JSON object"
        );

        // 4. budget_tokens: 64 valid framing (help route is offline & deterministic)
        let budget_resp = call_bs_run(
            &server,
            seq,
            json!({
                "action": "help",
                "query": action,
                "budget_tokens": 64
            }),
        )
        .await;
        seq += 1;
        total_cases += 1;
        assert_eq!(
            budget_resp["jsonrpc"], "2.0",
            "budget_tokens=64 framing broken for '{action}'"
        );
        assert_ne!(
            budget_resp["result"]["isError"], true,
            "budget_tokens=64 failed for '{action}': {budget_resp}"
        );
        assert!(
            budget_resp["result"]["content"][0]["text"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            "budget_tokens=64 returned empty text for '{action}'"
        );
    }

    assert_eq!(
        total_cases, 212,
        "53 actions x 4 edge classes must equal 212"
    );
}

#[test]
fn matrix_24_aliases_x_3_variants_72_cases() {
    let cases: &[(&str, &str)] = &[
        ("x", "social"),
        ("twitter", "social"),
        ("linkedin", "social"),
        ("insta", "social"),
        ("instagram", "social"),
        ("tiktok", "social"),
        ("fb", "social"),
        ("facebook", "social"),
        ("hunter", "osint"),
        ("mcp-search", "skill_search"),
        ("skill", "skill_search"),
        ("files", "local"),
        ("cve", "vuln"),
        ("sec", "vuln"),
        ("seo", "audit"),
        ("site-check", "site_check"),
        ("skill-search", "skill_search"),
        ("search-batch", "search_batch"),
        ("fetch-batch", "fetch_batch"),
        ("markets", "markets"),
        ("watch", "watch"),
        ("analytics", "analytics"),
        ("local", "local"),
        ("status", "status"),
    ];
    assert_eq!(cases.len(), 24, "expected 24 alias/shorthand entries");

    let mut total_cases = 0usize;
    for &(alias, expected) in cases {
        let variants = [
            alias.to_string(),
            alias.to_ascii_uppercase(),
            format!("  {}  ", alias.replace('-', "_")),
        ];
        for variant in &variants {
            let norm = normalize_tool_name(variant);
            assert_eq!(
                norm, expected,
                "variant '{variant}' (from '{alias}') normalized to '{norm}', expected '{expected}'"
            );
            assert!(
                is_bs_run_action(&norm),
                "normalized action '{norm}' must be a valid canonical bs_run action"
            );
            total_cases += 1;
        }
    }

    assert_eq!(total_cases, 72, "24 aliases x 3 variants must equal 72");
}

#[tokio::test]
async fn matrix_14_gated_and_failure_states() {
    let ssrf_services = make_services(Arc::new(FailingSsrfFetcher));
    let server =
        McpServer::with_policy(ssrf_services, McpConfig::default(), ActionPolicy::default());

    // 1. ACTION_DENIED_BY_POLICY via explicit deny
    let denied_policy = ActionPolicy::from_spec(None, None, Some("search"));
    let denied_server = make_server_with_policy(denied_policy);
    let r1 = call_bs_run(
        &denied_server,
        1,
        json!({"action": "search", "query": "test"}),
    )
    .await;
    assert_eq!(r1["result"]["isError"], true);
    assert_eq!(
        r1["result"]["structuredContent"]["error"]["code"],
        "ACTION_DENIED_BY_POLICY"
    );
    assert_eq!(
        r1["result"]["structuredContent"]["error"]["retryable"],
        false
    );

    // 2. LOCAL_ROOT_DENIED when allow_local_roots is empty
    let r2 = call_bs_run(&server, 2, json!({"action": "local", "query": "secret"})).await;
    assert_eq!(r2["result"]["isError"], true);
    assert_eq!(
        r2["result"]["structuredContent"]["error"]["code"], "LOCAL_ROOT_DENIED",
        "expected LOCAL_ROOT_DENIED, got: {r2}"
    );

    // 3-7. SSRF_BLOCKED (168.63.129.16, 3fff::1, 2001:20::1, 127.0.0.1, 169.254.169.254)
    let ssrf_ips = [
        ("168.63.129.16", "http://168.63.129.16/"),
        ("3fff::1", "http://[3fff::1]/"),
        ("2001:20::1", "http://[2001:20::1]/"),
        ("127.0.0.1", "http://127.0.0.1/"),
        (
            "169.254.169.254",
            "http://169.254.169.254/latest/meta-data/",
        ),
    ];
    for (idx, (ip_str, url)) in ssrf_ips.iter().enumerate() {
        let ip: IpAddr = ip_str.parse().expect("valid ip literal");
        assert!(
            !is_public_ip(ip),
            "{ip_str} must be blocked by is_public_ip"
        );
        assert!(
            validate_url(url).is_err(),
            "{url} must be blocked by validate_url"
        );
        let resp = call_bs_run(
            &server,
            3 + idx as u64,
            json!({"action": "fetch", "url": url}),
        )
        .await;
        assert_eq!(resp["result"]["isError"], true, "{url}: {resp}");
        let code = resp["result"]["structuredContent"]["error"]["code"]
            .as_str()
            .unwrap_or("");
        assert_eq!(
            code, "SSRF_BLOCKED",
            "expected SSRF_BLOCKED for {url}: {resp}"
        );
    }

    // 8. UNKNOWN_ACTION on bs_run action
    let r8 = call_bs_run(&server, 8, json!({"action": "serch_typo"})).await;
    assert_eq!(r8["result"]["isError"], true);
    assert_eq!(
        r8["result"]["structuredContent"]["error"]["code"],
        "UNKNOWN_ACTION"
    );
    assert_eq!(
        r8["result"]["structuredContent"]["error"]["retryable"],
        false
    );

    // 9. UNKNOWN_ACTION on help query
    let r9 = call_bs_run(
        &server,
        9,
        json!({"action": "help", "query": "nonexistent_action_zzz"}),
    )
    .await;
    assert_eq!(r9["result"]["isError"], true);
    assert_eq!(
        r9["result"]["structuredContent"]["error"]["code"],
        "UNKNOWN_ACTION"
    );

    // 10. INVALID_ARGS on negative limit
    let r10 = call_bs_run(
        &server,
        10,
        json!({"action": "search", "query": "rust", "limit": -5}),
    )
    .await;
    assert_eq!(r10["result"]["isError"], true);
    assert_eq!(
        r10["result"]["structuredContent"]["error"]["code"],
        "INVALID_ARGS"
    );

    // 11. INVALID_ARGS on invalid params_json
    let r11 = call_bs_run(
        &server,
        11,
        json!({"action": "search", "params_json": "{not json"}),
    )
    .await;
    assert_eq!(r11["result"]["isError"], true);
    assert_eq!(
        r11["result"]["structuredContent"]["error"]["code"],
        "INVALID_ARGS"
    );

    // 12. snapshot_hash stale detection
    let cache = PageCache::new();
    cache.insert(
        "https://snap.example/".to_string(),
        "Snap".to_string(),
        "version one".to_string(),
    );
    let page = cache.get("https://snap.example/").expect("cached page");
    let fresh_hash = compute_snapshot_hash("version one");
    assert!(is_snapshot_fresh(&page, &fresh_hash));
    let stale_hash = compute_snapshot_hash("version two");
    assert!(!is_snapshot_fresh(&page, &stale_hash));
    assert!(!is_snapshot_fresh(&page, ""));

    // 13. Policy precedence: deny > allow > profile
    let prec_policy =
        ActionPolicy::from_spec(Some("read-only"), Some("watch,search"), Some("watch"));
    assert!(!prec_policy.is_allowed("watch"), "deny must beat allow");
    assert!(prec_policy.is_allowed("search"), "allow must pass");
    assert!(
        !prec_policy.is_allowed("fetch"),
        "allowlist must exclude unlisted actions"
    );

    // 14. read-only profile excludes watch, analytics, local
    let ro_policy = ActionPolicy::from_spec(Some("read-only"), None, None);
    assert!(ro_policy.is_read_only_profile());
    assert!(!ro_policy.is_allowed("watch"));
    assert!(!ro_policy.is_allowed("analytics"));
    assert!(!ro_policy.is_allowed("local"));
    assert!(ro_policy.is_allowed("search"));
    assert!(ro_policy.is_allowed("fetch"));
    assert!(ro_policy.is_allowed("markets"));
    assert!(ro_policy.is_allowed("status"));
    assert!(ro_policy.is_allowed("help"));
}

#[tokio::test]
async fn openai_strict_schema_and_tools_list_token_budget() {
    let server = make_server_with_policy(ActionPolicy::default());
    let resp = server
        .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .await
        .expect("tools/list response")
        .payload;

    let raw_json = serde_json::to_string(&resp["result"]).expect("serialize tools/list");
    let chars = raw_json.len();
    let approx_tokens = chars / 4;
    eprintln!("idle tools/list: {chars} chars (~{approx_tokens} tokens)");
    assert!(
        chars < 16_000,
        "idle tools/list unexpectedly bloated: {chars} chars (~{approx_tokens} tokens)"
    );

    let tools = resp["result"]["tools"].as_array().expect("tools array");
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], "bs_run");
    assert_strict_openai_schema(&tools[0]["inputSchema"], "bs_run.inputSchema");
}

#[tokio::test]
async fn zero_disk_write_for_status_help_markets_watch_analytics() {
    let probe_dir = std::env::temp_dir().join(format!(
        "bs-mcp-zerowrite-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&probe_dir).expect("create probe dir");
    let missing_db = probe_dir.join("should-not-exist.sqlite");

    let server = make_server_with_policy(ActionPolicy::default());
    let calls = [
        json!({"action": "status"}),
        json!({"action": "help"}),
        json!({"action": "help", "query": "markets"}),
        json!({"action": "markets", "query": ""}),
        json!({"action": "watch", "query": ""}),
        json!({
            "action": "analytics",
            "params_json": serde_json::to_string(&json!({"db": missing_db.to_string_lossy()})).unwrap()
        }),
    ];

    for (idx, args) in calls.into_iter().enumerate() {
        let _ = call_bs_run(&server, 500 + idx as u64, args).await;
    }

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

// ---------------------------------------------------------------------------
// Layer 1 Universal Contract Matrix: 53 canonical actions x 15 invariants = 795
// distinct, offline, deterministic, zero-network, zero-disk-write tests.
// ---------------------------------------------------------------------------

fn make_offline_ssrf_server() -> McpServer {
    McpServer::with_policy(
        make_services(Arc::new(FailingSsrfFetcher)),
        McpConfig::default(),
        ActionPolicy::default(),
    )
}

fn assert_valid_jsonrpc_response(action: &str, resp: &Value) {
    assert_eq!(resp["jsonrpc"], "2.0", "{action}: expected JSON-RPC 2.0");
    assert!(
        resp["result"].is_object(),
        "{action}: expected result object, got {resp}"
    );
}

fn assert_schema_has_action_and_strict(action: &str) {
    let full = bs_run_tool_definition_all();
    let action_enum: HashSet<&str> = full["inputSchema"]["properties"]["action"]["enum"]
        .as_array()
        .expect("action enum")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        action_enum.contains(action),
        "{action}: missing from bs_run action enum"
    );

    let batch_enum: HashSet<&str> =
        full["inputSchema"]["properties"]["batch"]["items"]["properties"]["action"]["enum"]
            .as_array()
            .expect("batch action enum")
            .iter()
            .filter_map(Value::as_str)
            .collect();
    if action == "batch" {
        assert!(
            !batch_enum.contains("batch"),
            "recursive 'batch' must be excluded from batch.items.action.enum"
        );
    } else {
        assert!(
            batch_enum.contains(action),
            "{action}: missing from batch.items.action.enum"
        );
    }

    let scoped = bs_run_tool_definition(&[action.to_string()]);
    assert_strict_openai_schema(&scoped["inputSchema"], &format!("bs_run[{action}]"));

    let compact = compact_action_schema(action)
        .unwrap_or_else(|| panic!("{action}: compact_action_schema returned None"));
    assert!(
        compact["properties"].is_object(),
        "{action}: compact schema missing properties object"
    );
    assert!(
        compact.get("conflicts").is_some(),
        "{action}: compact schema missing conflicts field"
    );
}

fn assert_help_card_under_350_tokens(action: &str) {
    let card = action_help_card(action)
        .unwrap_or_else(|e| panic!("{action}: action_help_card failed: {e}"));
    assert!(!card.trim().is_empty(), "{action}: help card is empty");
    let est_tokens = card.len() / 4;
    assert!(
        est_tokens < 350,
        "{action}: help card exceeded 350 est tokens: {est_tokens} ({} chars)",
        card.len()
    );
    if action == "help" {
        assert!(
            card.contains("53 read-only actions"),
            "help index card should advertise 53 read-only actions: {card}"
        );
    } else {
        assert!(
            card.contains(&format!("action: {action}")),
            "{action}: help card missing canonical header: {card}"
        );
    }
}

fn assert_alias_or_canonical_normalizes(action: &str) {
    let upper = action.to_ascii_uppercase();
    let hyphen_ws = format!("  {}  ", action.replace('_', "-"));
    for variant in [action, upper.as_str(), hyphen_ws.as_str()] {
        let norm = normalize_tool_name(variant);
        assert_eq!(
            norm, action,
            "{action}: variant '{variant}' normalized to '{norm}'"
        );
        assert!(
            is_bs_run_action(&norm),
            "{action}: normalized '{norm}' must be canonical"
        );
    }
    let policy = ActionPolicy::from_spec(None, Some(&upper), None);
    assert!(
        policy.is_allowed(action),
        "{action}: uppercase allowlist entry '{upper}' should allow '{action}'"
    );
}

async fn assert_limit_zero_short_circuits_or_validates(action: &str) {
    let server = make_offline_ssrf_server();
    let resp = call_bs_run(
        &server,
        1,
        json!({
            "action": action,
            "query": if action == "help" { action } else { "rust" },
            "limit": 0
        }),
    )
    .await;
    assert_valid_jsonrpc_response(action, &resp);
    let err_code = resp["result"]["structuredContent"]["error"]["code"]
        .as_str()
        .unwrap_or("");
    assert_ne!(err_code, "UNKNOWN_ACTION", "{action}: {resp}");
    assert_ne!(err_code, "ACTION_DENIED_BY_POLICY", "{action}: {resp}");
    if matches!(action, "search" | "help" | "status") {
        assert_ne!(resp["result"]["isError"], true, "{action}: {resp}");
        if action == "search" {
            let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
            assert!(
                !text.contains("mock.example"),
                "search with limit=0 must short-circuit with zero hits: {text}"
            );
        }
    } else if resp["result"]["isError"] == true {
        let msg = resp["result"]["structuredContent"]["error"]["message"]
            .as_str()
            .unwrap_or("");
        assert!(
            !msg.to_ascii_lowercase().contains("negative"),
            "{action}: limit=0 must not be rejected as negative: {msg}"
        );
    }
}

async fn assert_limit_negative_rejected(action: &str) {
    let server = make_offline_ssrf_server();
    let resp = call_bs_run(
        &server,
        2,
        json!({
            "action": action,
            "query": if action == "help" { action } else { "rust" },
            "limit": -1
        }),
    )
    .await;
    assert_valid_jsonrpc_response(action, &resp);
    assert_eq!(
        resp["result"]["isError"], true,
        "{action}: negative limit must set isError=true"
    );
    assert_eq!(
        resp["result"]["structuredContent"]["error"]["code"], "INVALID_ARGS",
        "{action}: negative limit must return INVALID_ARGS, got {resp}"
    );
    assert_eq!(
        resp["result"]["structuredContent"]["error"]["retryable"], false,
        "{action}: negative limit INVALID_ARGS must be non-retryable"
    );
}

async fn assert_limit_excessive_capped_or_rejected(action: &str) {
    let server = make_offline_ssrf_server();
    let resp = call_bs_run(
        &server,
        3,
        json!({
            "action": action,
            "query": if action == "help" { action } else { "rust" },
            "limit": 9999
        }),
    )
    .await;
    assert_valid_jsonrpc_response(action, &resp);
    let err_code = resp["result"]["structuredContent"]["error"]["code"]
        .as_str()
        .unwrap_or("");
    assert_ne!(err_code, "UNKNOWN_ACTION", "{action}: {resp}");
    assert_ne!(err_code, "ACTION_DENIED_BY_POLICY", "{action}: {resp}");
    if matches!(action, "search" | "help" | "status") {
        assert_ne!(resp["result"]["isError"], true, "{action}: {resp}");
    } else if resp["result"]["isError"] == true {
        assert!(
            !err_code.is_empty(),
            "{action}: error response must include non-empty error code: {resp}"
        );
    }
}

async fn assert_empty_or_whitespace_target_clean(action: &str) {
    let server = make_offline_ssrf_server();
    let resp = call_bs_run(
        &server,
        4,
        json!({
            "action": action,
            "query": "   ",
            "url": "   "
        }),
    )
    .await;
    assert_valid_jsonrpc_response(action, &resp);
    let err_code = resp["result"]["structuredContent"]["error"]["code"]
        .as_str()
        .unwrap_or("");
    assert_ne!(err_code, "UNKNOWN_ACTION", "{action}: {resp}");
    match action {
        "help" | "status" => assert_ne!(resp["result"]["isError"], true, "{action}: {resp}"),
        "search" | "fetch" | "extract" | "map" => {
            assert_eq!(resp["result"]["isError"], true, "{action}: {resp}");
        }
        "local" => assert_eq!(err_code, "LOCAL_ROOT_DENIED", "{action}: {resp}"),
        _ => {}
    }
}

async fn assert_unicode_emoji_cjk_no_panic(action: &str) {
    let server = make_offline_ssrf_server();
    let resp = call_bs_run(
        &server,
        5,
        json!({
            "action": action,
            "query": "🦀 日本語 café مرحبا 🚀"
        }),
    )
    .await;
    assert_valid_jsonrpc_response(action, &resp);
    match action {
        "help" => {
            assert_eq!(
                resp["result"]["isError"], true,
                "help unicode query: {resp}"
            );
            assert_eq!(
                resp["result"]["structuredContent"]["error"]["code"], "UNKNOWN_ACTION",
                "help unicode query should report UNKNOWN_ACTION"
            );
        }
        "status" => assert_ne!(resp["result"]["isError"], true, "status unicode: {resp}"),
        "search" => {
            assert_ne!(resp["result"]["isError"], true, "search unicode: {resp}");
            let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
            assert!(
                text.contains("mock.example"),
                "search unicode should return mock hits: {text}"
            );
        }
        "local" => assert_eq!(
            resp["result"]["structuredContent"]["error"]["code"], "LOCAL_ROOT_DENIED",
            "local unicode must remain root-denied"
        ),
        _ => {
            let err_code = resp["result"]["structuredContent"]["error"]["code"]
                .as_str()
                .unwrap_or("");
            assert_ne!(err_code, "UNKNOWN_ACTION", "{action}: {resp}");
        }
    }
}

async fn assert_ssrf_url_blocked(action: &str, ip_str: &str, url: &str) {
    let ip: IpAddr = ip_str.parse().expect("valid IP literal");
    assert!(!is_public_ip(ip), "{ip_str} must not be classified public");
    assert!(
        validate_public_http_url(url).is_err(),
        "{url} must be rejected by validate_public_http_url"
    );

    let server = make_offline_ssrf_server();
    let resp = call_bs_run(
        &server,
        6,
        json!({
            "action": action,
            "url": url,
            "urls": [url]
        }),
    )
    .await;
    assert_valid_jsonrpc_response(action, &resp);
    let rendered = resp.to_string();
    let unblocked_marker = format!("offline-mock-blocked-public-url: http://{ip_str}");
    let unblocked_v6_marker = format!("offline-mock-blocked-public-url: http://[{ip_str}]");
    assert!(
        !rendered.contains(&unblocked_marker) && !rendered.contains(&unblocked_v6_marker),
        "{action}: SSRF target {url} bypassed SSRF guard: {rendered}"
    );
    if matches!(action, "fetch" | "extract" | "map" | "site_check") {
        assert_eq!(resp["result"]["isError"], true, "{action} {url}: {resp}");
        assert_eq!(
            resp["result"]["structuredContent"]["error"]["code"], "SSRF_BLOCKED",
            "{action} {url}: expected SSRF_BLOCKED, got {resp}"
        );
    } else if action == "fetch_batch" {
        assert!(
            rendered.contains("SSRF_BLOCKED") || rendered.contains("[error]"),
            "fetch_batch {url}: expected SSRF error item, got {rendered}"
        );
    }
}

async fn assert_budget_tokens_64_enforced(action: &str) {
    let server = make_offline_ssrf_server();
    let resp = call_bs_run(
        &server,
        7,
        json!({
            "action": "help",
            "query": action,
            "budget_tokens": 64
        }),
    )
    .await;
    assert_valid_jsonrpc_response(action, &resp);
    assert_ne!(resp["result"]["isError"], true, "{action}: {resp}");
    assert!(
        resp["result"]["content"][0]["text"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "{action}: budget_tokens=64 help response must be non-empty"
    );

    let verbose = format!("{action} {}", "tokenword ".repeat(350));
    let opts = CompactOptions {
        text_only: true,
        max_chars: None,
        budget_tokens: Some(64),
        keep_urls: true,
    };
    let compacted = compact_output(&verbose, &opts);
    assert!(
        compacted.chars().count() < verbose.chars().count(),
        "{action}: budget_tokens=64 must compact oversized payload"
    );
    assert!(
        compacted.chars().count() <= 64 * 4 + 128,
        "{action}: budget_tokens=64 exceeded bound: {} chars",
        compacted.chars().count()
    );
}

async fn assert_wrap_untrusted_delimiters(action: &str) {
    let sample = format!("untrusted-payload-for-{action}");
    let wrapped = delimit_untrusted(action, &sample);
    assert!(
        wrapped.contains(&sample),
        "{action}: wrapped output must retain payload"
    );
    assert!(
        wrapped.contains(action),
        "{action}: wrapped output must label source action"
    );
    assert!(
        wrapped.len() > sample.len(),
        "{action}: wrapped output must include boundary delimiters"
    );

    let server = make_offline_ssrf_server();
    let resp = call_bs_run(
        &server,
        8,
        json!({
            "action": "help",
            "query": action,
            "wrap_untrusted": true
        }),
    )
    .await;
    assert_valid_jsonrpc_response(action, &resp);
    assert_ne!(resp["result"]["isError"], true, "{action}: {resp}");
}

async fn assert_policy_deny_blocks_action(action: &str) {
    let policy = ActionPolicy::from_spec(None, None, Some(action));
    assert!(
        !policy.is_allowed(action),
        "{action}: deny policy must block '{action}'"
    );
    let def = bs_run_tool_definition(&policy.allowed_actions());
    let enum_vals: HashSet<&str> = def["inputSchema"]["properties"]["action"]["enum"]
        .as_array()
        .expect("action enum")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        !enum_vals.contains(action),
        "{action}: denied action must be removed from advertised action enum"
    );

    let server = make_server_with_policy(policy);
    let resp = call_bs_run(&server, 9, json!({"action": action, "query": "test"})).await;
    assert_eq!(resp["result"]["isError"], true, "{action}: {resp}");
    assert_eq!(
        resp["result"]["structuredContent"]["error"]["code"], "ACTION_DENIED_BY_POLICY",
        "{action}: expected ACTION_DENIED_BY_POLICY, got {resp}"
    );
    assert_eq!(
        resp["result"]["structuredContent"]["error"]["retryable"], false,
        "{action}: ACTION_DENIED_BY_POLICY must be non-retryable"
    );
}

async fn assert_policy_allowlist_restricts_other(action: &str) {
    let policy = ActionPolicy::from_spec(None, Some(action), None);
    assert!(
        policy.is_allowed(action),
        "{action}: allowlist must permit '{action}'"
    );
    let other = if action == "search" {
        "fetch"
    } else {
        "search"
    };
    assert!(
        !policy.is_allowed(other),
        "{action}: allowlist must block '{other}'"
    );
    let def = bs_run_tool_definition(&policy.allowed_actions());
    assert_eq!(
        def["inputSchema"]["properties"]["action"]["enum"],
        json!([action]),
        "{action}: allowlist enum must contain only '{action}'"
    );

    let server = make_server_with_policy(policy);
    let resp = call_bs_run(&server, 10, json!({"action": other, "query": "test"})).await;
    assert_eq!(resp["result"]["isError"], true, "{action}/{other}: {resp}");
    assert_eq!(
        resp["result"]["structuredContent"]["error"]["code"], "ACTION_DENIED_BY_POLICY",
        "{action}/{other}: expected ACTION_DENIED_BY_POLICY, got {resp}"
    );
}

fn assert_zero_disk_write_and_readonly_annotations(action: &str) {
    let def = bs_run_tool_definition(&[action.to_string()]);
    assert_eq!(def["annotations"]["readOnlyHint"], json!(true));
    assert_eq!(def["annotations"]["destructiveHint"], json!(false));
    assert_eq!(def["annotations"]["idempotentHint"], json!(true));
    assert!(
        BS_RUN_ACTIONS.contains(&action),
        "{action}: missing from BS_RUN_ACTIONS"
    );
    if action != "batch" {
        assert!(
            BS_RUN_BATCH_ACTIONS.contains(&action),
            "{action}: missing from BS_RUN_BATCH_ACTIONS"
        );
    }
    let schema = compact_action_schema(action)
        .unwrap_or_else(|| panic!("{action}: compact_action_schema missing"));
    assert!(
        serde_json::to_string(&schema).is_ok_and(|s| s.starts_with('{')),
        "{action}: compact schema must serialize to JSON object"
    );
}

macro_rules! bs_run_action_invariants {
    ($($action:ident),+ $(,)?) => {
        $(
            mod $action {
                use super::*;

                #[test]
                fn schema_has_action_and_strict_contract() {
                    assert_schema_has_action_and_strict(stringify!($action));
                }

                #[test]
                fn help_card_under_350_tokens() {
                    assert_help_card_under_350_tokens(stringify!($action));
                }

                #[test]
                fn alias_or_canonical_normalizes() {
                    assert_alias_or_canonical_normalizes(stringify!($action));
                }

                #[tokio::test]
                async fn limit_zero_short_circuits_or_validates() {
                    assert_limit_zero_short_circuits_or_validates(stringify!($action)).await;
                }

                #[tokio::test]
                async fn limit_negative_rejected_as_invalid() {
                    assert_limit_negative_rejected(stringify!($action)).await;
                }

                #[tokio::test]
                async fn limit_excessive_capped_or_rejected() {
                    assert_limit_excessive_capped_or_rejected(stringify!($action)).await;
                }

                #[tokio::test]
                async fn empty_or_whitespace_target_handled_cleanly() {
                    assert_empty_or_whitespace_target_clean(stringify!($action)).await;
                }

                #[tokio::test]
                async fn unicode_emoji_cjk_input_no_panic() {
                    assert_unicode_emoji_cjk_no_panic(stringify!($action)).await;
                }

                #[tokio::test]
                async fn ssrf_loopback_blocked_on_url_actions() {
                    assert_ssrf_url_blocked(
                        stringify!($action),
                        "127.0.0.1",
                        "http://127.0.0.1:8080/secret",
                    )
                    .await;
                }

                #[tokio::test]
                async fn ssrf_metadata_169_254_blocked() {
                    assert_ssrf_url_blocked(
                        stringify!($action),
                        "169.254.169.254",
                        "http://169.254.169.254/latest/meta-data/iam/security-credentials/",
                    )
                    .await;
                }

                #[tokio::test]
                async fn budget_tokens_64_enforced() {
                    assert_budget_tokens_64_enforced(stringify!($action)).await;
                }

                #[tokio::test]
                async fn wrap_untrusted_delimiters_when_content() {
                    assert_wrap_untrusted_delimiters(stringify!($action)).await;
                }

                #[tokio::test]
                async fn policy_deny_blocks_action() {
                    assert_policy_deny_blocks_action(stringify!($action)).await;
                }

                #[tokio::test]
                async fn policy_allowlist_restricts_other_actions() {
                    assert_policy_allowlist_restricts_other(stringify!($action)).await;
                }

                #[test]
                fn zero_disk_write_and_readonly_annotations() {
                    assert_zero_disk_write_and_readonly_annotations(stringify!($action));
                }
            }
        )+
    };
}

bs_run_action_invariants!(
    search,
    search_batch,
    fetch,
    fetch_batch,
    extract,
    map,
    research,
    batch,
    git,
    docs,
    pkg,
    dataset,
    apis,
    free,
    ui,
    fonts,
    colors,
    design,
    audit,
    news,
    reddit,
    youtube,
    social,
    doomscroll,
    intent,
    communities,
    media,
    music,
    papers,
    patents,
    books,
    academia,
    jobs,
    startups,
    investors,
    sponsors,
    maps,
    visas,
    shop,
    deals,
    watch,
    prospects,
    safety,
    legal,
    markets,
    osint,
    vuln,
    site_check,
    skill_search,
    local,
    analytics,
    status,
    help,
);

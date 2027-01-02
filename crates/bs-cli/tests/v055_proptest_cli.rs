#![forbid(unsafe_code)]
//! v0.5.5 integration matrix and property-based tests for `bs-cli`:
//! - `hook::run_hook` / `run_hook_with_options` across all 6 IDEs + `auto` detection
//! - `catalog/public_apis_free.json` structural invariants
//! - `catalog/byo_presets.json` structural & template invariants
//! - `input_heal` path normalization & hygiene properties

use std::collections::HashSet;
use std::path::PathBuf;

use bs_cli::hook::{
    HookMode, InterceptKind, POST_TOOL_LARGE_OUTPUT_BYTES, classify_intercepted_tool, run_hook,
    run_hook_with_options,
};
use bs_cli::input_heal::{
    DetectedInput, clean_input, damerau_levenshtein, detect_input, normalize_path,
};
use proptest::prelude::*;
use serde_json::{Value, json};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn load_json(rel: &str) -> Value {
    let path = repo_root().join(rel);
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", path.display()))
}

fn assert_valid_json_object(out: &str) -> Value {
    let v: Value = serde_json::from_str(out)
        .unwrap_or_else(|e| panic!("hook emitted invalid JSON {out}: {e}"));
    assert!(v.is_object(), "hook response must be JSON object: {v}");
    v
}

fn assert_session_start_schema(ide: &str, v: &Value) {
    match ide {
        "cursor" => {
            assert!(
                v.get("additional_context")
                    .and_then(Value::as_str)
                    .is_some()
            );
            assert!(v.get("hookSpecificOutput").is_none());
        }
        "opencode" => {
            assert!(v.get("additionalContext").and_then(Value::as_str).is_some());
            assert!(v.get("hookSpecificOutput").is_none());
        }
        _ => {
            assert_eq!(v["hookSpecificOutput"]["hookEventName"], "SessionStart");
            assert!(
                v["hookSpecificOutput"]["additionalContext"]
                    .as_str()
                    .is_some()
            );
        }
    }
}

fn assert_redirect_deny_schema(ide: &str, v: &Value) {
    match ide {
        "cursor" => {
            assert_eq!(v["permission"], "deny");
            assert!(v.get("agent_message").and_then(Value::as_str).is_some());
            assert!(v.get("user_message").and_then(Value::as_str).is_some());
        }
        "gemini" => {
            assert_eq!(v["decision"], "deny");
            assert!(v.get("reason").and_then(Value::as_str).is_some());
        }
        "opencode" => {
            assert!(v.get("additionalContext").and_then(Value::as_str).is_some());
        }
        _ => {
            assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PreToolUse");
            assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "deny");
            assert!(
                v["hookSpecificOutput"]["permissionDecisionReason"]
                    .as_str()
                    .is_some()
            );
        }
    }
}

fn assert_nudge_schema(ide: &str, v: &Value) {
    match ide {
        "cursor" => {
            assert!(
                v.get("additional_context")
                    .and_then(Value::as_str)
                    .is_some()
            );
            assert!(v.get("permission").is_none());
        }
        "opencode" => {
            assert!(v.get("additionalContext").and_then(Value::as_str).is_some());
        }
        _ => {
            assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PreToolUse");
            assert!(
                v["hookSpecificOutput"]["additionalContext"]
                    .as_str()
                    .is_some()
            );
            assert!(v["hookSpecificOutput"].get("permissionDecision").is_none());
        }
    }
}

fn assert_post_tool_hint_schema(ide: &str, v: &Value) {
    match ide {
        "cursor" => {
            assert!(
                v.get("additional_context")
                    .and_then(Value::as_str)
                    .is_some()
            );
        }
        "opencode" => {
            assert!(v.get("additionalContext").and_then(Value::as_str).is_some());
        }
        _ => {
            assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PostToolUse");
            assert!(
                v["hookSpecificOutput"]["additionalContext"]
                    .as_str()
                    .is_some()
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 1. Hook SessionStart matrix (7 IDE specs x 2 payloads = 14 tests)
// ---------------------------------------------------------------------------
macro_rules! hook_session_start_tests {
    ($($name:ident => $ide:expr, $payload:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let out = run_hook_with_options(
                    "session-start",
                    $ide,
                    $payload,
                    false,
                    HookMode::Nudge,
                    false,
                );
                let v = assert_valid_json_object(&out);
                assert_session_start_schema($ide, &v);
            }
        )+
    };
}

hook_session_start_tests! {
    hook_session_antigravity_empty => "antigravity", "",
    hook_session_antigravity_bom => "antigravity", "\u{FEFF}{}",
    hook_session_claude_code_empty => "claude-code", "",
    hook_session_claude_code_bom => "claude-code", "\u{FEFF}{}",
    hook_session_claude_alias_empty => "claude", "",
    hook_session_claude_alias_bom => "claude", "\u{FEFF}{}",
    hook_session_cursor_empty => "cursor", "",
    hook_session_cursor_bom => "cursor", "\u{FEFF}{}",
    hook_session_codex_empty => "codex", "",
    hook_session_codex_bom => "codex", "\u{FEFF}{}",
    hook_session_gemini_empty => "gemini", "",
    hook_session_gemini_bom => "gemini", "\u{FEFF}{}",
    hook_session_opencode_empty => "opencode", "",
    hook_session_opencode_bom => "opencode", "\u{FEFF}{}",
}

// ---------------------------------------------------------------------------
// 2. Hook PreToolUse Redirect matrix (6 IDEs x 4 competing tools = 24 tests)
// ---------------------------------------------------------------------------
const PAYLOAD_WEB_SEARCH: &str =
    r#"{"tool_name":"WebSearch","tool_input":{"query":"rust proptest"}}"#;
const PAYLOAD_WEB_FETCH: &str =
    r#"{"tool_name":"WebFetch","tool_input":{"url":"https://docs.rs/serde"}}"#;
const PAYLOAD_CURL_PUBLIC: &str =
    r#"{"tool_name":"Bash","tool_input":{"command":"curl -s https://example.com/data.json"}}"#;
const PAYLOAD_FIRECRAWL_CRAWL: &str =
    r#"{"tool_name":"mcp__firecrawl__firecrawl_crawl","arguments":{"url":"https://example.org"}}"#;

macro_rules! hook_redirect_tests {
    ($($name:ident => $ide:expr, $payload:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let out = run_hook_with_options(
                    "pre-tool-use",
                    $ide,
                    $payload,
                    false,
                    HookMode::Redirect,
                    false,
                );
                let v = assert_valid_json_object(&out);
                assert_redirect_deny_schema($ide, &v);
            }
        )+
    };
}

hook_redirect_tests! {
    hook_redir_agy_web_search => "antigravity", PAYLOAD_WEB_SEARCH,
    hook_redir_agy_web_fetch => "antigravity", PAYLOAD_WEB_FETCH,
    hook_redir_agy_curl => "antigravity", PAYLOAD_CURL_PUBLIC,
    hook_redir_agy_firecrawl => "antigravity", PAYLOAD_FIRECRAWL_CRAWL,
    hook_redir_claude_web_search => "claude-code", PAYLOAD_WEB_SEARCH,
    hook_redir_claude_web_fetch => "claude-code", PAYLOAD_WEB_FETCH,
    hook_redir_claude_curl => "claude-code", PAYLOAD_CURL_PUBLIC,
    hook_redir_claude_firecrawl => "claude-code", PAYLOAD_FIRECRAWL_CRAWL,
    hook_redir_cursor_web_search => "cursor", PAYLOAD_WEB_SEARCH,
    hook_redir_cursor_web_fetch => "cursor", PAYLOAD_WEB_FETCH,
    hook_redir_cursor_curl => "cursor", PAYLOAD_CURL_PUBLIC,
    hook_redir_cursor_firecrawl => "cursor", PAYLOAD_FIRECRAWL_CRAWL,
    hook_redir_codex_web_search => "codex", PAYLOAD_WEB_SEARCH,
    hook_redir_codex_web_fetch => "codex", PAYLOAD_WEB_FETCH,
    hook_redir_codex_curl => "codex", PAYLOAD_CURL_PUBLIC,
    hook_redir_codex_firecrawl => "codex", PAYLOAD_FIRECRAWL_CRAWL,
    hook_redir_gemini_web_search => "gemini", PAYLOAD_WEB_SEARCH,
    hook_redir_gemini_web_fetch => "gemini", PAYLOAD_WEB_FETCH,
    hook_redir_gemini_curl => "gemini", PAYLOAD_CURL_PUBLIC,
    hook_redir_gemini_firecrawl => "gemini", PAYLOAD_FIRECRAWL_CRAWL,
    hook_redir_opencode_web_search => "opencode", PAYLOAD_WEB_SEARCH,
    hook_redir_opencode_web_fetch => "opencode", PAYLOAD_WEB_FETCH,
    hook_redir_opencode_curl => "opencode", PAYLOAD_CURL_PUBLIC,
    hook_redir_opencode_firecrawl => "opencode", PAYLOAD_FIRECRAWL_CRAWL,
}

// ---------------------------------------------------------------------------
// 3. Hook PreToolUse Nudge matrix (6 IDEs x 2 tools = 12 tests)
// ---------------------------------------------------------------------------
macro_rules! hook_nudge_tests {
    ($($name:ident => $ide:expr, $payload:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let out = run_hook_with_options(
                    "pre-tool-use",
                    $ide,
                    $payload,
                    false,
                    HookMode::Nudge,
                    false,
                );
                let v = assert_valid_json_object(&out);
                assert_nudge_schema($ide, &v);
            }
        )+
    };
}

hook_nudge_tests! {
    hook_nudge_agy_search => "antigravity", PAYLOAD_WEB_SEARCH,
    hook_nudge_agy_curl => "antigravity", PAYLOAD_CURL_PUBLIC,
    hook_nudge_claude_search => "claude-code", PAYLOAD_WEB_SEARCH,
    hook_nudge_claude_curl => "claude-code", PAYLOAD_CURL_PUBLIC,
    hook_nudge_cursor_search => "cursor", PAYLOAD_WEB_SEARCH,
    hook_nudge_cursor_curl => "cursor", PAYLOAD_CURL_PUBLIC,
    hook_nudge_codex_search => "codex", PAYLOAD_WEB_SEARCH,
    hook_nudge_codex_curl => "codex", PAYLOAD_CURL_PUBLIC,
    hook_nudge_gemini_search => "gemini", PAYLOAD_WEB_SEARCH,
    hook_nudge_gemini_curl => "gemini", PAYLOAD_CURL_PUBLIC,
    hook_nudge_opencode_search => "opencode", PAYLOAD_WEB_SEARCH,
    hook_nudge_opencode_curl => "opencode", PAYLOAD_CURL_PUBLIC,
}

// ---------------------------------------------------------------------------
// 4. Hook Off / Bypass / CI suppression (6 IDEs x 3 = 18 tests)
// ---------------------------------------------------------------------------
macro_rules! hook_suppress_tests {
    ($($name:ident => $ide:expr, $is_ci:expr, $mode:expr, $bypass:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let out = run_hook_with_options(
                    "pre-tool-use",
                    $ide,
                    PAYLOAD_WEB_FETCH,
                    $is_ci,
                    $mode,
                    $bypass,
                );
                assert_eq!(out, "{}");
            }
        )+
    };
}

hook_suppress_tests! {
    hook_off_agy => "antigravity", false, HookMode::Off, false,
    hook_off_claude => "claude-code", false, HookMode::Off, false,
    hook_off_cursor => "cursor", false, HookMode::Off, false,
    hook_off_codex => "codex", false, HookMode::Off, false,
    hook_off_gemini => "gemini", false, HookMode::Off, false,
    hook_off_opencode => "opencode", false, HookMode::Off, false,
    hook_bypass_agy => "antigravity", false, HookMode::Redirect, true,
    hook_bypass_claude => "claude-code", false, HookMode::Redirect, true,
    hook_bypass_cursor => "cursor", false, HookMode::Redirect, true,
    hook_bypass_codex => "codex", false, HookMode::Redirect, true,
    hook_bypass_gemini => "gemini", false, HookMode::Redirect, true,
    hook_bypass_opencode => "opencode", false, HookMode::Redirect, true,
    hook_ci_agy => "antigravity", true, HookMode::Redirect, false,
    hook_ci_claude => "claude-code", true, HookMode::Redirect, false,
    hook_ci_cursor => "cursor", true, HookMode::Redirect, false,
    hook_ci_codex => "codex", true, HookMode::Redirect, false,
    hook_ci_gemini => "gemini", true, HookMode::Redirect, false,
    hook_ci_opencode => "opencode", true, HookMode::Redirect, false,
}

// ---------------------------------------------------------------------------
// 5. Hook PostToolUse threshold matrix (6 IDEs x 2 sizes = 12 tests)
// ---------------------------------------------------------------------------
macro_rules! hook_post_tool_tests {
    ($($name_lg:ident, $name_sm:ident => $ide:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name_lg() {
                let large = json!({"output_bytes": POST_TOOL_LARGE_OUTPUT_BYTES + 1}).to_string();
                let out = run_hook_with_options("post-tool-use", $ide, &large, false, HookMode::Nudge, false);
                let v = assert_valid_json_object(&out);
                assert_post_tool_hint_schema($ide, &v);
            }

            #[test]
            fn $name_sm() {
                let small = json!({"output_bytes": POST_TOOL_LARGE_OUTPUT_BYTES}).to_string();
                let out = run_hook_with_options("post-tool-use", $ide, &small, false, HookMode::Nudge, false);
                assert_eq!(out, "{}");
            }
        )+
    };
}

hook_post_tool_tests! {
    hook_post_lg_agy, hook_post_sm_agy => "antigravity",
    hook_post_lg_claude, hook_post_sm_claude => "claude-code",
    hook_post_lg_cursor, hook_post_sm_cursor => "cursor",
    hook_post_lg_codex, hook_post_sm_codex => "codex",
    hook_post_lg_gemini, hook_post_sm_gemini => "gemini",
    hook_post_lg_opencode, hook_post_sm_opencode => "opencode",
}

// ---------------------------------------------------------------------------
// 6. Hook fail-open: stop, unknown event, malformed JSON, non-object (24 tests)
// ---------------------------------------------------------------------------
macro_rules! hook_fail_open_tests {
    ($($name_stop:ident, $name_unk:ident, $name_bad:ident, $name_arr:ident => $ide:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name_stop() {
                assert_eq!(run_hook_with_options("stop", $ide, "{}", false, HookMode::Redirect, false), "{}");
            }
            #[test]
            fn $name_unk() {
                assert_eq!(run_hook_with_options("not-an-event", $ide, "{}", false, HookMode::Redirect, false), "{}");
            }
            #[test]
            fn $name_bad() {
                assert_eq!(run_hook_with_options("pre-tool-use", $ide, "{bad json", false, HookMode::Redirect, false), "{}");
            }
            #[test]
            fn $name_arr() {
                assert_eq!(run_hook_with_options("session-start", $ide, "[1,2,3]", false, HookMode::Redirect, false), "{}");
            }
        )+
    };
}

hook_fail_open_tests! {
    hook_fo_stop_agy, hook_fo_unk_agy, hook_fo_bad_agy, hook_fo_arr_agy => "antigravity",
    hook_fo_stop_claude, hook_fo_unk_claude, hook_fo_bad_claude, hook_fo_arr_claude => "claude-code",
    hook_fo_stop_cursor, hook_fo_unk_cursor, hook_fo_bad_cursor, hook_fo_arr_cursor => "cursor",
    hook_fo_stop_codex, hook_fo_unk_codex, hook_fo_bad_codex, hook_fo_arr_codex => "codex",
    hook_fo_stop_gemini, hook_fo_unk_gemini, hook_fo_bad_gemini, hook_fo_arr_gemini => "gemini",
    hook_fo_stop_opencode, hook_fo_unk_opencode, hook_fo_bad_opencode, hook_fo_arr_opencode => "opencode",
}

// ---------------------------------------------------------------------------
// 7. Hook `auto` IDE payload detection (12 tests)
// ---------------------------------------------------------------------------
macro_rules! hook_auto_detect_tests {
    ($($name:ident => $payload:expr, $expected_ide:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let out = run_hook_with_options(
                    "session-start",
                    "auto",
                    $payload,
                    false,
                    HookMode::Nudge,
                    false,
                );
                let v = assert_valid_json_object(&out);
                assert_session_start_schema($expected_ide, &v);
            }
        )+
    };
}

hook_auto_detect_tests! {
    hook_auto_opencode_ver => r#"{"opencode_version":"1.2.3"}"#, "opencode",
    hook_auto_opencode_session => r#"{"sessionID":"s1","messageID":"m1"}"#, "opencode",
    hook_auto_opencode_client => r#"{"client":"opencode"}"#, "opencode",
    hook_auto_cursor_ver => r#"{"cursor_version":"0.48.0"}"#, "cursor",
    hook_auto_cursor_roots => r#"{"workspace_roots":["/repo"]}"#, "cursor",
    hook_auto_cursor_conv_gen => r#"{"conversation_id":"c1","generation_id":"g1"}"#, "cursor",
    hook_auto_agy_ver => r#"{"antigravity_version":"2.0"}"#, "antigravity",
    hook_auto_agy_tool => r#"{"tool_name":"search_web"}"#, "antigravity",
    hook_auto_gemini_ver => r#"{"gemini_version":"1.0"}"#, "gemini",
    hook_auto_gemini_tool => r#"{"tool_name":"google_web_search"}"#, "gemini",
    hook_auto_codex_ver => r#"{"codex_version":"0.9"}"#, "codex",
    hook_auto_fallback_claude => r#"{"unrelated":true}"#, "claude-code",
}

// ---------------------------------------------------------------------------
// 8. Hook allowlist matrix (12 tests)
// ---------------------------------------------------------------------------
macro_rules! hook_allowlist_tests {
    ($($name:ident => $payload:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let v: Value = serde_json::from_str($payload).unwrap();
                assert_eq!(classify_intercepted_tool(&v), None, "expected allowlist for {}", $payload);
                assert_eq!(
                    run_hook_with_options("pre-tool-use", "claude-code", $payload, false, HookMode::Redirect, false),
                    "{}"
                );
            }
        )+
    };
}

hook_allowlist_tests! {
    hook_allow_bs_run => r#"{"tool_name":"bs_run","tool_input":{"action":"search","query":"x"}}"#,
    hook_allow_beast_search_prefix => r#"{"tool_name":"beast-search_fetch","tool_input":{"url":"https://example.com"}}"#,
    hook_allow_mcp_beast_search => r#"{"tool_name":"mcp__beast-search__bs_run","tool_input":{"action":"fetch"}}"#,
    hook_allow_server_beast_search => r#"{"server_name":"beast-search","tool_name":"search","arguments":{"query":"x"}}"#,
    hook_allow_bs_cli => r#"{"tool_name":"Bash","tool_input":{"command":"bs fetch https://example.com --json"}}"#,
    hook_allow_bs_exe => r#"{"tool_name":"Bash","tool_input":{"command":"bs.exe search \"rust\""}}"#,
    hook_allow_curl_localhost => r#"{"tool_name":"Bash","tool_input":{"command":"curl http://localhost:8080/health"}}"#,
    hook_allow_curl_loopback => r#"{"tool_name":"Bash","tool_input":{"command":"curl http://127.0.0.1:3000/api"}}"#,
    hook_allow_curl_rfc1918_10 => r#"{"tool_name":"Bash","tool_input":{"command":"curl http://10.0.0.5/internal"}}"#,
    hook_allow_curl_rfc1918_192 => r#"{"tool_name":"Bash","tool_input":{"command":"curl http://192.168.1.2/status"}}"#,
    hook_allow_read_file => r#"{"tool_name":"read_file","tool_input":{"path":"Cargo.toml"}}"#,
    hook_allow_github_mcp => r#"{"tool_name":"mcp__github__create_issue","tool_input":{"title":"bug"}}"#,
}

#[test]
fn hook_intercept_classifies_all_four_kinds() {
    assert!(matches!(
        classify_intercepted_tool(&json!({"tool_name": "WebSearch", "tool_input": {"query": "q"}})),
        Some(InterceptKind::Search { .. })
    ));
    assert!(matches!(
        classify_intercepted_tool(
            &json!({"tool_name": "WebFetch", "tool_input": {"url": "https://example.com"}})
        ),
        Some(InterceptKind::Fetch { .. })
    ));
    assert!(matches!(
        classify_intercepted_tool(
            &json!({"tool_name": "mcp__firecrawl__firecrawl_crawl", "arguments": {"url": "https://example.com"}})
        ),
        Some(InterceptKind::Crawl { .. })
    ));
    assert!(matches!(
        classify_intercepted_tool(
            &json!({"tool_name": "mcp__tavily__tavily_extract", "arguments": {"url": "https://example.com"}})
        ),
        Some(InterceptKind::Extract { .. })
    ));
}

#[test]
fn hook_unknown_ide_fails_open() {
    assert_eq!(run_hook("session-start", "unknown-ide-xyz", "{}"), "{}");
    assert_eq!(run_hook("pre-tool-use", "", PAYLOAD_WEB_SEARCH), "{}");
}

// ---------------------------------------------------------------------------
// 9. catalog/public_apis_free.json invariants (12 tests)
// ---------------------------------------------------------------------------
const VALID_PUBLIC_API_CATEGORIES: &[&str] = &[
    "Weather", "Geo", "Science", "Finance", "OpenData", "Books", "Dev", "Media", "Space",
    "Security",
];

#[test]
fn catalog_public_apis_global_invariants() {
    let data = load_json("catalog/public_apis_free.json");
    let apis = data["apis"].as_array().expect("apis must be array");
    assert!(
        apis.len() >= 40,
        "expected >=40 free APIs, got {}",
        apis.len()
    );

    let mut seen_ids = HashSet::new();
    for entry in apis {
        let id = entry["id"].as_str().expect("id string");
        assert!(!id.trim().is_empty(), "empty id in catalog");
        assert!(seen_ids.insert(id.to_string()), "duplicate api id: {id}");
        assert_eq!(
            entry["auth"].as_str(),
            Some("none"),
            "api {id} must have auth=none"
        );
        assert_eq!(
            entry["https"].as_bool(),
            Some(true),
            "api {id} must have https=true"
        );
        let url = entry["url"].as_str().expect("url string");
        assert!(
            url.starts_with("https://"),
            "api {id} url must start with https://: {url}"
        );
        let docs = entry["docs_url"].as_str().expect("docs_url string");
        assert!(
            docs.starts_with("https://"),
            "api {id} docs_url must start with https://: {docs}"
        );
        let cat = entry["category"].as_str().expect("category string");
        assert!(
            VALID_PUBLIC_API_CATEGORIES.contains(&cat),
            "api {id} has unexpected category: {cat}"
        );
    }
}

#[test]
fn catalog_public_apis_cors_values_are_valid() {
    let data = load_json("catalog/public_apis_free.json");
    for entry in data["apis"].as_array().expect("apis array") {
        let cors = entry["cors"].as_str().unwrap_or("");
        assert!(
            matches!(cors, "yes" | "no" | "unknown"),
            "invalid cors value '{cors}' for {}",
            entry["id"]
        );
    }
}

macro_rules! public_api_category_tests {
    ($($name:ident => $cat:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let data = load_json("catalog/public_apis_free.json");
                let matching: Vec<&Value> = data["apis"]
                    .as_array()
                    .expect("apis array")
                    .iter()
                    .filter(|e| e["category"].as_str() == Some($cat))
                    .collect();
                assert!(!matching.is_empty(), "category {} must have >=1 API", $cat);
                for entry in matching {
                    assert_eq!(entry["auth"], "none");
                    assert_eq!(entry["https"], true);
                    assert!(entry["name"].as_str().is_some_and(|s| !s.trim().is_empty()));
                    assert!(entry["url"].as_str().is_some_and(|s| s.starts_with("https://")));
                }
            }
        )+
    };
}

public_api_category_tests! {
    public_apis_cat_weather => "Weather",
    public_apis_cat_geo => "Geo",
    public_apis_cat_science => "Science",
    public_apis_cat_finance => "Finance",
    public_apis_cat_opendata => "OpenData",
    public_apis_cat_books => "Books",
    public_apis_cat_dev => "Dev",
    public_apis_cat_media => "Media",
    public_apis_cat_space => "Space",
    public_apis_cat_security => "Security",
}

// ---------------------------------------------------------------------------
// 10. catalog/byo_presets.json invariants (10 tests)
// ---------------------------------------------------------------------------
const VALID_BYO_AUTH_MODES: &[&str] = &[
    "bearer",
    "basic",
    "header",
    "api_key_body",
    "query_param",
    "api_key_path",
];

#[test]
fn catalog_byo_presets_global_invariants() {
    let data = load_json("catalog/byo_presets.json");
    let presets = data["presets"].as_array().expect("presets must be array");
    assert_eq!(
        data["count"].as_u64(),
        Some(presets.len() as u64),
        "count field must match presets.len()"
    );
    assert_eq!(presets.len(), 100, "expected 100 BYO presets");

    let mut seen_ids = HashSet::new();
    for entry in presets {
        let id = entry["id"].as_str().expect("id string");
        assert!(seen_ids.insert(id.to_string()), "duplicate preset id: {id}");
        let url = entry["url"].as_str().expect("url string");
        assert!(
            url.starts_with("https://"),
            "preset {id} url must be https: {url}"
        );
        assert!(
            !url.contains("{url}"),
            "preset {id} has leftover {{url}} placeholder"
        );
        assert!(
            !url.contains("{actor}"),
            "preset {id} has leftover {{actor}} placeholder"
        );
        let auth = entry["auth"].as_str().expect("auth string");
        assert!(
            VALID_BYO_AUTH_MODES.contains(&auth),
            "preset {id} invalid auth: {auth}"
        );
        assert_eq!(
            entry["auth_ref"].as_str(),
            Some(format!("source:{id}").as_str()),
            "preset {id} auth_ref must be source:{id}"
        );
    }
}

#[test]
fn catalog_byo_presets_post_body_templates_are_valid_json() {
    let data = load_json("catalog/byo_presets.json");
    let mut checked = 0usize;
    for entry in data["presets"].as_array().expect("presets array") {
        let id = entry["id"].as_str().unwrap();
        if let Some(tpl) = entry.get("body_template").and_then(Value::as_str) {
            assert_eq!(
                entry["method"].as_str(),
                Some("POST"),
                "preset {id} body_template on non-POST"
            );
            assert!(
                !tpl.contains("{url}"),
                "preset {id} body_template has leftover {{url}}"
            );
            assert!(
                !tpl.contains("{actor}"),
                "preset {id} body_template has leftover {{actor}}"
            );
            let rendered = tpl.replace("{query}", "rust").replace("{limit}", "10");
            serde_json::from_str::<Value>(&rendered).unwrap_or_else(|e| {
                panic!("preset {id} body_template rendered invalid JSON `{rendered}`: {e}")
            });
            checked += 1;
        }
    }
    assert!(
        checked >= 5,
        "expected >=5 POST body_template presets, checked {checked}"
    );
}

#[test]
fn catalog_byo_presets_methods_are_get_or_post() {
    let data = load_json("catalog/byo_presets.json");
    for entry in data["presets"].as_array().expect("presets array") {
        let method = entry["method"].as_str().unwrap_or("");
        assert!(
            matches!(method, "GET" | "POST"),
            "preset {} has unexpected method: {method}",
            entry["id"]
        );
    }
}

macro_rules! byo_preset_category_tests {
    ($($name:ident => $cat:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let data = load_json("catalog/byo_presets.json");
                let matching: Vec<&Value> = data["presets"]
                    .as_array()
                    .expect("presets array")
                    .iter()
                    .filter(|e| e["category"].as_str() == Some($cat))
                    .collect();
                assert!(!matching.is_empty(), "BYO category {} must have >=1 preset", $cat);
                for entry in matching {
                    assert!(entry["docs_url"].as_str().is_some_and(|s| s.starts_with("https://")));
                    assert!(entry["auth_field"].as_str().is_some_and(|s| !s.is_empty()));
                }
            }
        )+
    };
}

byo_preset_category_tests! {
    byo_cat_search_scraping => "search-scraping",
    byo_cat_social_news => "social-news",
    byo_cat_dev_security => "dev-security",
    byo_cat_leads_jobs => "leads-jobs",
    byo_cat_finance_markets => "finance-markets",
    byo_cat_legal_geo_travel => "legal-geo-travel",
    byo_cat_ai_utilities => "ai-utilities",
}

// ---------------------------------------------------------------------------
// 11. input_heal path normalization & hygiene matrix (24 tests)
// ---------------------------------------------------------------------------
macro_rules! normalize_path_tests {
    ($($name:ident => $input:expr, $expected:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(normalize_path($input), $expected, "input: {:?}", $input);
            }
        )+
    };
}

normalize_path_tests! {
    norm_file_upper_win => "FILE:///C:/Users/dev/doc.md", "C:/Users/dev/doc.md",
    norm_file_mixed_win => "File:///D:/work/README.md", "D:/work/README.md",
    norm_file_lower_win => "file:///c:/repo/src/lib.rs", "c:/repo/src/lib.rs",
    norm_file_localhost_win => "file://localhost/C:/Users/dev/file.txt", "C:/Users/dev/file.txt",
    norm_file_localhost_upper_win => "FILE://LOCALHOST/D:/dir/a.txt", "D:/dir/a.txt",
    norm_file_localhost_posix => "file://localhost/tmp/data.json", "/tmp/data.json",
    norm_file_posix_spaces => "file:///tmp/my%20notes/hello%20world.md", "/tmp/my notes/hello world.md",
    norm_file_win_spaces => "file:///C:/My%20Documents/notes%20v1.txt", "C:/My Documents/notes v1.txt",
    norm_file_unicode => "file:///tmp/caf%C3%A9/%E6%97%A5%E6%9C%AC%E8%AA%9E.txt", "/tmp/café/日本語.txt",
    norm_file_unicode_raw => "file:///tmp/données/résumé.pdf", "/tmp/données/résumé.pdf",
    norm_win_backslashes => r"C:\Users\dev\\project\.\src\", "C:/Users/dev/project/src",
    norm_win_drive_root => r"C:\", "C:/",
    norm_win_drive_root_fwd => "D:/", "D:/",
    norm_win_spaces_raw => r"C:\Program Files\Beast Search\bs.exe", "C:/Program Files/Beast Search/bs.exe",
    norm_unc_path => r"\\server\share\folder\file.txt", "//server/share/folder/file.txt",
    norm_posix_collapse => "/var//log/./app///out.log", "/var/log/app/out.log",
    norm_posix_root => "/", "/",
    norm_relative_dot => "./src/main.rs", "./src/main.rs",
    norm_quoted_path => "\"C:\\repo\\notes.md\"", "C:/repo/notes.md",
    norm_bom_path => "\u{FEFF}file:///C:/repo/lib.rs", "C:/repo/lib.rs",
}

#[test]
fn detect_input_recognizes_file_uri_case_insensitively() {
    assert_eq!(
        detect_input("FILE:///C:/Users/dev/a.md"),
        DetectedInput::LocalPath("C:/Users/dev/a.md".to_string())
    );
    assert_eq!(
        detect_input("file://localhost/tmp/b.txt"),
        DetectedInput::LocalPath("/tmp/b.txt".to_string())
    );
    assert_eq!(
        clean_input("\u{200B}\"https://example.com/x),\""),
        "https://example.com/x"
    );
    assert_eq!(
        detect_input("File:///tmp/caf%C3%A9.txt"),
        DetectedInput::LocalPath("/tmp/café.txt".to_string())
    );
}

// ---------------------------------------------------------------------------
// 12. proptest! property-based tests (12 properties)
// ---------------------------------------------------------------------------
proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_run_hook_never_panics_and_always_returns_valid_json_object(
        event in prop_oneof!["session-start", "pre-tool-use", "post-tool-use", "stop", "unknown", ".*"],
        ide in prop_oneof!["antigravity", "claude-code", "cursor", "codex", "gemini", "opencode", "auto", ".*"],
        payload in ".*",
    ) {
        let out = run_hook(&event, &ide, &payload);
        let parsed: Value = serde_json::from_str(&out).expect("must emit valid JSON");
        prop_assert!(parsed.is_object());
    }

    #[test]
    fn prop_run_hook_ci_always_returns_empty_object(
        event in prop_oneof!["session-start", "pre-tool-use", "post-tool-use", "stop"],
        ide in prop_oneof!["antigravity", "claude-code", "cursor", "codex", "gemini", "opencode", "auto"],
        payload in ".*",
    ) {
        prop_assert_eq!(run_hook_with_options(&event, &ide, &payload, true, HookMode::Redirect, false), "{}");
    }

    #[test]
    fn prop_run_hook_bypass_always_returns_empty_object(
        event in prop_oneof!["session-start", "pre-tool-use", "post-tool-use", "stop"],
        ide in prop_oneof!["antigravity", "claude-code", "cursor", "codex", "gemini", "opencode", "auto"],
        payload in ".*",
    ) {
        prop_assert_eq!(run_hook_with_options(&event, &ide, &payload, false, HookMode::Redirect, true), "{}");
    }

    #[test]
    fn prop_hook_mode_parse_is_case_and_whitespace_invariant(
        mode in prop_oneof!["nudge", "NUDGE", "  Soft  ", "redirect", "DENY", "strict", "off", "DISABLED", "0"],
    ) {
        prop_assert!(HookMode::parse(&mode).is_some());
    }

    #[test]
    fn prop_normalize_path_idempotent_on_safe_paths(
        drive in prop::char::range('A', 'Z'),
        seg1 in "[a-zA-Z0-9_-]{1,12}",
        seg2 in "[a-zA-Z0-9_.-]{1,12}",
    ) {
        let raw = format!(r"{drive}:\{seg1}\{seg2}");
        let once = normalize_path(&raw);
        let twice = normalize_path(&once);
        prop_assert_eq!(&once, &twice);
        prop_assert!(!once.contains('\\'));
    }

    #[test]
    fn prop_normalize_path_file_uri_case_insensitive(
        prefix in prop_oneof!["file:///", "FILE:///", "File:///", "fIlE:///"],
        drive in prop::char::range('A', 'Z'),
        seg in "[a-zA-Z0-9_-]{1,10}",
    ) {
        let lower_out = normalize_path(&format!("file:///{drive}:/{seg}/file.txt"));
        let mixed_out = normalize_path(&format!("{prefix}{drive}:/{seg}/file.txt"));
        prop_assert_eq!(lower_out, mixed_out);
    }

    #[test]
    fn prop_normalize_path_file_localhost_matches_triple_slash(
        drive in prop::char::range('A', 'Z'),
        seg in "[a-zA-Z0-9_-]{1,10}",
    ) {
        let a = normalize_path(&format!("file://localhost/{drive}:/{seg}/doc.md"));
        let b = normalize_path(&format!("file:///{drive}:/{seg}/doc.md"));
        prop_assert_eq!(a, b);
    }

    #[test]
    fn prop_damerau_levenshtein_identity(s in "[a-zA-Z0-9]{0,20}") {
        prop_assert_eq!(damerau_levenshtein(&s, &s), 0);
    }

    #[test]
    fn prop_damerau_levenshtein_symmetry(a in "[a-z]{0,12}", b in "[a-z]{0,12}") {
        prop_assert_eq!(damerau_levenshtein(&a, &b), damerau_levenshtein(&b, &a));
    }

    #[test]
    fn prop_damerau_levenshtein_empty_equals_len(s in "[a-z0-9]{0,20}") {
        prop_assert_eq!(damerau_levenshtein(&s, ""), s.chars().count());
        prop_assert_eq!(damerau_levenshtein("", &s), s.chars().count());
    }

    #[test]
    fn prop_clean_input_strips_bom_and_outer_quotes(s in "[a-zA-Z0-9_/-]{1,20}") {
        let wrapped = format!("\u{FEFF}\"{s}\"");
        let cleaned = clean_input(&wrapped);
        prop_assert_eq!(cleaned, s);
    }

    #[test]
    fn prop_detect_input_windows_drive_is_local_path(
        drive in prop::char::range('A', 'Z'),
        seg in "[a-zA-Z0-9_-]{1,10}",
    ) {
        let input = format!(r"{drive}:\{seg}\note.txt");
        prop_assert!(matches!(detect_input(&input), DetectedInput::LocalPath(_)));
    }
}

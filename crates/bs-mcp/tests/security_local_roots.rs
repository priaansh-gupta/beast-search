#![forbid(unsafe_code)]
//! Security regression tests for fail-closed `allow_local_roots` enforcement
//! across all local-path MCP actions and per-tool `batch.rs` `$prev` taint blocking.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use bs_core::error::Result;
use bs_core::traits::{
    ExtractOptions, ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher, SearchHit,
    SearchProvider, SearchResult,
};
use bs_mcp::batch::{BatchRequest, BatchStep, run_batch_with_policy};
use bs_mcp::cache::PageCache;
#[allow(deprecated)]
use bs_mcp::{ActionPolicy, McpMode, McpServices, execute_tool_with_config};
use bytes::Bytes;
use serde_json::{Map, Value, json};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempWorkspace {
    root: PathBuf,
    allowed: PathBuf,
    outside: PathBuf,
}

impl TempWorkspace {
    fn new(label: &str) -> Self {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("bs_mcp_sec_{label}_{}_{}", std::process::id(), seq));
        let allowed = root.join("allowed");
        let outside = root.join("outside");
        fs::create_dir_all(&allowed).expect("create allowed dir");
        fs::create_dir_all(&outside).expect("create outside dir");
        Self {
            root,
            allowed,
            outside,
        }
    }

    fn write_outside(&self, rel: &str, contents: &[u8]) -> PathBuf {
        let path = self.outside.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create fixture parent dir");
        }
        fs::write(&path, contents).expect("write fixture file");
        path
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct StubFetcher;

#[async_trait]
impl Fetcher for StubFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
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

struct StubSearch;

#[async_trait]
impl SearchProvider for StubSearch {
    fn name(&self) -> &'static str {
        "stub-search"
    }

    async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
        Ok(SearchResult {
            query: query.to_string(),
            hits: vec![SearchHit {
                title: "Result".to_string(),
                url: "https://example.com/safe".to_string(),
                snippet: "safe snippet".to_string(),
                engine: "stub-search".to_string(),
                score: 1.0,
            }],
            ..SearchResult::default()
        })
    }
}

struct StubExtractor;

impl Extractor for StubExtractor {
    fn extract_into(
        &self,
        raw: &[u8],
        opts: &ExtractOptions,
        out: &mut String,
    ) -> Result<ExtractedPage> {
        let text = String::from_utf8_lossy(raw).to_string();
        out.push_str(&text);
        Ok(ExtractedPage {
            url: opts.base_url.clone(),
            title: "Mock".to_string(),
            text,
            link_count: 0,
        })
    }
}

fn services() -> McpServices {
    McpServices {
        fetcher: Arc::new(StubFetcher),
        search: Arc::new(StubSearch),
        extractor: Arc::new(StubExtractor),
        challenge_solver: None,
        cdp_bridge: None,
    }
}

fn assert_local_root_denied(res: std::result::Result<String, String>, context: &str) {
    let err = res.expect_err(&format!("{context}: expected LOCAL_ROOT_DENIED error"));
    assert!(
        err.contains("LOCAL_ROOT_DENIED") || err.contains("SENSITIVE_PATH_DENIED"),
        "{context}: expected LOCAL_ROOT_DENIED/SENSITIVE_PATH_DENIED, got: {err}"
    );
}

#[allow(deprecated)]
async fn call_tool(
    tool: &str,
    args: Value,
    roots: &[PathBuf],
) -> std::result::Result<String, String> {
    let map: Map<String, Value> = serde_json::from_value(args).expect("args must be JSON object");
    execute_tool_with_config(
        tool,
        &map,
        &services(),
        &PageCache::new(),
        McpMode::Full,
        true,
        false,
        &[],
        roots,
    )
    .await
}

#[tokio::test]
async fn skill_search_denies_local_paths_when_roots_empty_or_outside() {
    let ws = TempWorkspace::new("skill_search");
    let pin = ws.write_outside("pin.json", br#"{"files":[]}"#);
    let skill_md = ws.write_outside("skill_dir/SKILL.md", b"# test skill\n");
    let skill_dir = skill_md.parent().expect("skill_dir").to_path_buf();
    let zip = ws.write_outside(
        "skill.zip",
        b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
    );
    let mcp_json = ws.write_outside("mcp.json", br#"{"mcpServers":{}}"#);

    let root_sets: Vec<(&str, Vec<PathBuf>)> = vec![
        ("empty_roots", Vec::new()),
        ("outside_root", vec![ws.allowed.clone()]),
    ];

    for (label, roots) in root_sets {
        let pin_res = call_tool(
            "skill_search",
            json!({
                "target": "rust",
                "verify_pin": pin.to_string_lossy()
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(pin_res, &format!("skill_search.verify_pin ({label})"));

        let dir_res = call_tool(
            "skill_search",
            json!({
                "target": skill_dir.to_string_lossy()
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(dir_res, &format!("skill_search.LocalDir ({label})"));

        let zip_res = call_tool(
            "skill_search",
            json!({
                "target": zip.to_string_lossy()
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(zip_res, &format!("skill_search.ZipArchive ({label})"));

        let mcp_res = call_tool(
            "skill_search",
            json!({
                "target": mcp_json.to_string_lossy()
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(mcp_res, &format!("skill_search.McpJson ({label})"));
    }
}

#[tokio::test]
async fn pkg_manifest_denies_empty_and_outside_roots() {
    let ws = TempWorkspace::new("pkg_manifest");
    let manifest = ws.write_outside(
        "Cargo.toml",
        b"[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    );

    for (label, roots) in [
        ("empty_roots", Vec::new()),
        ("outside_root", vec![ws.allowed.clone()]),
    ] {
        let res = call_tool(
            "pkg",
            json!({
                "manifest": manifest.to_string_lossy(),
                "advisories": false
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(res, &format!("pkg.manifest ({label})"));
    }
}

#[tokio::test]
async fn colors_from_image_denies_empty_and_outside_roots() {
    let ws = TempWorkspace::new("colors_img");
    // Minimal invalid/tiny PNG header bytes — security check must fire before decoding.
    let img = ws.write_outside("palette.png", b"\x89PNG\r\n\x1a\n");

    for (label, roots) in [
        ("empty_roots", Vec::new()),
        ("outside_root", vec![ws.allowed.clone()]),
    ] {
        let res = call_tool(
            "colors",
            json!({
                "from_image": img.to_string_lossy(),
                "limit": 4
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(res, &format!("colors.from_image ({label})"));
    }
}

#[tokio::test]
async fn design_lint_denies_local_file_path_when_roots_empty_or_outside() {
    let ws = TempWorkspace::new("design_lint");
    let design_md = ws.write_outside("DESIGN.md", b"# Design\n\nPrimary: #2563eb\n");

    for (label, roots) in [
        ("empty_roots", Vec::new()),
        ("outside_root", vec![ws.allowed.clone()]),
    ] {
        let res = call_tool(
            "design",
            json!({
                "lint": design_md.to_string_lossy()
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(res, &format!("design.lint ({label})"));
    }

    // Inline markdown content (not a local file path) must continue to work.
    let inline_res = call_tool(
        "design",
        json!({
            "lint": "# Design\n\nPrimary color: #2563eb\n"
        }),
        &[],
    )
    .await;
    assert!(
        inline_res.is_ok(),
        "inline design.lint should succeed with empty roots, got: {inline_res:?}"
    );
}

#[tokio::test]
async fn local_denies_sessions_props_and_scan_for_empty_and_outside_roots() {
    let ws = TempWorkspace::new("local_ops");
    let secret = ws.write_outside("secret.txt", b"secret-content");

    for (label, roots) in [
        ("empty_roots", Vec::new()),
        ("outside_root", vec![ws.allowed.clone()]),
    ] {
        let sessions_res = call_tool(
            "local",
            json!({
                "query": "token",
                "sessions": true
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(sessions_res, &format!("local.sessions ({label})"));

        let props_res = call_tool(
            "local",
            json!({
                "props": secret.to_string_lossy()
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(props_res, &format!("local.props ({label})"));

        let scan_res = call_tool(
            "local",
            json!({
                "scan": secret.to_string_lossy()
            }),
            &roots,
        )
        .await;
        assert_local_root_denied(scan_res, &format!("local.scan ({label})"));
    }
}

#[tokio::test]
async fn git_denies_local_targets_without_existence_oracle() {
    let ws = TempWorkspace::new("git_oracle");
    let existing_dir = ws.outside.join("existing_repo");
    fs::create_dir_all(&existing_dir).expect("create existing repo dir");
    fs::write(existing_dir.join("README.md"), b"# demo\n").expect("write README");
    let missing_dir = ws.outside.join("nonexistent_repo");

    let existing_str = existing_dir.to_string_lossy().to_string();
    let missing_str = missing_dir.to_string_lossy().to_string();

    for (label, roots) in [
        ("empty_roots", Vec::new()),
        ("outside_root", vec![ws.allowed.clone()]),
    ] {
        for action in ["ingest", "diagram", "wiki"] {
            let err_existing = call_tool(
                "git",
                json!({
                    "action": action,
                    "target": existing_str
                }),
                &roots,
            )
            .await
            .expect_err(&format!("git.{action} existing path must fail ({label})"));

            let err_missing = call_tool(
                "git",
                json!({
                    "action": action,
                    "target": missing_str
                }),
                &roots,
            )
            .await
            .expect_err(&format!("git.{action} missing path must fail ({label})"));

            assert!(
                err_existing.contains("LOCAL_ROOT_DENIED"),
                "git.{action} existing ({label}) expected LOCAL_ROOT_DENIED, got: {err_existing}"
            );
            assert!(
                err_missing.contains("LOCAL_ROOT_DENIED"),
                "git.{action} missing ({label}) expected LOCAL_ROOT_DENIED, got: {err_missing}"
            );

            let norm_existing = err_existing.replace(&existing_str, "<PATH>");
            let norm_missing = err_missing.replace(&missing_str, "<PATH>");
            assert_eq!(
                norm_existing, norm_missing,
                "git.{action} ({label}) leaked existence oracle:\n  existing={err_existing}\n  missing={err_missing}"
            );
        }
    }
}

async fn assert_batch_taint_blocked(tool: &str, expected_tool: &str, key: &str, args: Value) {
    let args_map: Map<String, Value> = serde_json::from_value(args).expect("args object");
    let req = BatchRequest {
        steps: vec![
            BatchStep {
                id: "s1".to_string(),
                tool: "search".to_string(),
                args: serde_json::from_value(json!({"query": "seed"})).expect("seed args"),
                depends_on: Vec::new(),
                select: Vec::new(),
            },
            BatchStep {
                id: "s2".to_string(),
                tool: tool.to_string(),
                args: args_map,
                depends_on: Vec::new(),
                select: Vec::new(),
            },
        ],
        compact: false,
        max_concurrency: 2,
    };
    let err = run_batch_with_policy(
        req,
        &services(),
        &PageCache::new(),
        false,
        &[],
        &ActionPolicy::default(),
    )
    .await
    .expect_err(&format!("expected tainted '$prev' error for {tool}.{key}"));
    assert!(
        err.contains("tainted '$prev'") && err.contains(&format!("{expected_tool}.{key}")),
        "expected tainted '$prev' for {expected_tool}.{key}, got: {err}"
    );
}

#[tokio::test]
async fn batch_per_tool_taint_blocks_all_local_path_args_and_aliases() {
    let cases: &[(&str, &str, &str)] = &[
        // local (direct)
        ("local", "local", "path"),
        ("local", "local", "paths"),
        ("local", "local", "root"),
        ("local", "local", "roots"),
        ("local", "local", "query"),
        ("local", "local", "props"),
        ("local", "local", "scan"),
        ("local", "local", "dir"),
        ("local", "local", "file"),
        ("local", "local", "files"),
        ("local", "local", "all_drives"),
        ("local", "local", "sessions"),
        ("local", "local", "allow_local_roots"),
        // local (alias)
        ("files", "local", "query"),
        ("files", "local", "path"),
        // pkg
        ("pkg", "pkg", "manifest"),
        // colors
        ("colors", "colors", "from_image"),
        ("colors", "colors", "from-image"),
        // design
        ("design", "design", "lint"),
        // skill_search
        ("skill_search", "skill_search", "target"),
        ("skill_search", "skill_search", "verify_pin"),
        ("skill_search", "skill_search", "verify-pin"),
        ("skill_search", "skill_search", "local_dir"),
        ("skill_search", "skill_search", "local-dir"),
        ("skill_search", "skill_search", "zip"),
        ("skill_search", "skill_search", "mcp_json"),
        ("skill_search", "skill_search", "mcp-json"),
        // git
        ("git", "git", "target"),
        ("git", "git", "subpath"),
    ];

    for &(tool, expected_tool, key) in cases {
        let mut args = Map::new();
        args.insert(key.to_string(), json!("$prev.s1"));
        assert_batch_taint_blocked(tool, expected_tool, key, Value::Object(args)).await;
    }
}

#[tokio::test]
async fn batch_taint_blocks_local_path_args_inside_params_json() {
    let cases: &[(&str, &str)] = &[
        ("local", "path"),
        ("local", "query"),
        ("local", "sessions"),
        ("local", "props"),
        ("local", "scan"),
        ("pkg", "manifest"),
        ("colors", "from_image"),
        ("design", "lint"),
        ("skill_search", "target"),
        ("skill_search", "verify_pin"),
        ("skill_search", "local_dir"),
        ("skill_search", "zip"),
        ("skill_search", "mcp_json"),
        ("git", "target"),
        ("git", "subpath"),
    ];

    for &(tool, key) in cases {
        let payload = format!(r#"{{"{key}":"$prev.s1"}}"#);
        assert_batch_taint_blocked(tool, tool, key, json!({ "params_json": payload })).await;

        let mut inner = Map::new();
        inner.insert(key.to_string(), json!("$prev.s1"));
        assert_batch_taint_blocked(tool, tool, key, json!({ "params_json": inner })).await;
    }
}

#[tokio::test]
async fn batch_taint_allows_safe_non_local_prev_substitution() {
    let req = BatchRequest {
        steps: vec![
            BatchStep {
                id: "s1".to_string(),
                tool: "search".to_string(),
                args: serde_json::from_value(json!({"query": "rust"})).expect("search args"),
                depends_on: Vec::new(),
                select: Vec::new(),
            },
            BatchStep {
                id: "f1".to_string(),
                tool: "fetch".to_string(),
                args: serde_json::from_value(json!({"url": "$prev.s1.first_url"}))
                    .expect("fetch args"),
                depends_on: Vec::new(),
                select: Vec::new(),
            },
        ],
        compact: true,
        max_concurrency: 2,
    };

    let outcome = run_batch_with_policy(
        req,
        &services(),
        &PageCache::new(),
        false,
        &[],
        &ActionPolicy::default(),
    )
    .await
    .expect("safe fetch.url chaining must succeed");
    assert_eq!(outcome.succeeded, 2);
}

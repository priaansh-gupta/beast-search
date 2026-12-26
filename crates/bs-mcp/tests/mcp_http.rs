#![forbid(unsafe_code)]
//! HTTP transport security, full-mode tools, and search fixture parity tests for `bs-mcp`.

use std::sync::Arc;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    FetchRequest, FetchResponse, Fetcher, SearchHit, SearchInfobox, SearchProvider, SearchResult,
};
use bs_extract::BeastExtractor;
use bs_mcp::format_search_result;
use bs_mcp::http::{HttpConfig, HttpState, MAX_BODY, build_router, validate_http_security};
use bs_mcp::tools::{McpMode, McpServices, validate_cdp_url};
use bs_mcp::{McpConfig, McpServer};
use bytes::Bytes;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

struct StubFetcher;

#[async_trait]
impl Fetcher for StubFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        match req.url.as_str() {
            "https://one.example/" => Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/html".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::new(),
                title: Some("One".to_string()),
                text: Some("hello".to_string()),
                elapsed_ms: 1,
            }),
            "https://html.example/" => Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/html".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from_static(
                    b"<html><title>Page</title><body><p class='item'>Alpha 42</p><p class='other'>Beta</p></body></html>",
                ),
                title: None,
                text: None,
                elapsed_ms: 1,
            }),
            _ => Err(BeastError::Transport("could not load the page".to_string())),
        }
    }
}

struct StubSearch;

#[async_trait]
impl SearchProvider for StubSearch {
    fn name(&self) -> &'static str {
        "stub"
    }

    async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
        Ok(SearchResult {
            query: query.to_string(),
            answers: vec!["42".to_string()],
            ..SearchResult::default()
        })
    }
}

fn make_server(mode: McpMode) -> McpServer {
    McpServer::new(
        McpServices {
            fetcher: Arc::new(StubFetcher),
            search: Arc::new(StubSearch),
            extractor: Arc::new(BeastExtractor::new()),
            challenge_solver: None,
            cdp_bridge: None,
        },
        McpConfig {
            mode,
            ..McpConfig::default()
        },
    )
}

#[tokio::test]
async fn http_security_auth_origin_host_limits_and_methods() {
    let server = make_server(McpMode::Lean);

    let bad_cfg = HttpConfig {
        host: "0.0.0.0".to_string(),
        port: 8080,
        auth_token: None,
        allowed_hosts: Vec::new(),
        no_auth: false,
        rate_limit_max: 10,
        rate_limit_window_secs: 60,
    };
    assert!(validate_http_security(&bad_cfg).is_err());

    let no_auth_cfg = HttpConfig {
        no_auth: true,
        ..bad_cfg.clone()
    };
    assert!(validate_http_security(&no_auth_cfg).is_ok());

    let cfg = HttpConfig {
        host: "127.0.0.1".to_string(),
        port: 8080,
        auth_token: Some("secret-token".to_string()),
        allowed_hosts: vec!["mcp.example.com:8080".to_string()],
        no_auth: false,
        rate_limit_max: 4,
        rate_limit_window_secs: 60,
    };
    let app = build_router(HttpState::new(server, &cfg));

    let req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("host", "evil.example")
        .header("authorization", "Bearer secret-token")
        .body(Body::from(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );

    let req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("host", "mcp.example.com:8080")
        .header("origin", "https://attacker.example")
        .header("authorization", "Bearer secret-token")
        .body(Body::from(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );

    let req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("host", "mcp.example.com:8080")
        .body(Body::from(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    let req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("host", "mcp.example.com:8080")
        .header("authorization", "Bearer secret-token")
        .body(Body::from(
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::ACCEPTED
    );

    let req = Request::builder()
        .method("GET")
        .uri("/mcp")
        .header("host", "mcp.example.com:8080")
        .header("authorization", "Bearer secret-token")
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(resp.headers().get("allow").unwrap(), "POST");

    let big = vec![b' '; MAX_BODY + 1];
    let req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("host", "mcp.example.com:8080")
        .header("authorization", "Bearer secret-token")
        .body(Body::from(big))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    let req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("host", "mcp.example.com:8080")
        .header("authorization", "Bearer secret-token")
        .body(Body::from(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(parsed["result"], json!({}));

    let req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("host", "mcp.example.com:8080")
        .header("authorization", "Bearer secret-token")
        .body(Body::from(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#))
        .unwrap();
    assert_eq!(
        app.oneshot(req).await.unwrap().status(),
        StatusCode::TOO_MANY_REQUESTS
    );

    // Loopback default (empty allowed_hosts) still blocks foreign Host header (DNS rebinding).
    let loop_cfg = HttpConfig {
        host: "127.0.0.1".to_string(),
        port: 8080,
        auth_token: None,
        allowed_hosts: Vec::new(),
        no_auth: false,
        rate_limit_max: 10,
        rate_limit_window_secs: 60,
    };
    let loop_app = build_router(HttpState::new(make_server(McpMode::Lean), &loop_cfg));
    let evil_host = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("host", "attacker.example:8080")
        .body(Body::from(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#))
        .unwrap();
    assert_eq!(
        loop_app.clone().oneshot(evil_host).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let ok_host = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("host", "127.0.0.1:8080")
        .body(Body::from(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#))
        .unwrap();
    assert_eq!(
        loop_app.oneshot(ok_host).await.unwrap().status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn full_mode_extract_fetch_batch_and_cdp_validation() {
    assert!(validate_cdp_url("ws://127.0.0.1:9222/devtools/browser/1").is_ok());
    assert!(validate_cdp_url("http://127.0.0.1:9222").is_err());

    let server = make_server(McpMode::Full);
    let list = server
        .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .await
        .unwrap()
        .payload;
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "academia",
            "apis",
            "audit",
            "batch",
            "books",
            "colors",
            "communities",
            "dataset",
            "deals",
            "design",
            "docs",
            "doomscroll",
            "extract",
            "fetch",
            "fetch_batch",
            "fonts",
            "free",
            "git",
            "intent",
            "investors",
            "jobs",
            "legal",
            "map",
            "maps",
            "media",
            "music",
            "news",
            "osint",
            "papers",
            "patents",
            "pkg",
            "prospects",
            "reddit",
            "research",
            "safety",
            "search",
            "search_batch",
            "shop",
            "site_check",
            "skill_search",
            "social",
            "sponsors",
            "startups",
            "ui",
            "visas",
            "vuln",
            "youtube"
        ]
    );

    let ext = server
        .handle_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {"name": "extract", "arguments": {"url": "https://html.example/", "regex": r"Alpha \d+"}}
            })
            .to_string(),
        )
        .await
        .unwrap()
        .payload;
    assert_eq!(ext["result"]["content"][0]["text"], "Alpha 42");

    let batch = server
        .handle_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {"name": "fetch_batch", "arguments": {"urls": ["https://one.example/", "https://html.example/"], "max_chars": 500}}
            })
            .to_string(),
        )
        .await
        .unwrap()
        .payload;
    let batch_txt = batch["result"]["content"][0]["text"].as_str().unwrap();
    assert!(batch_txt.contains("# One"));
    assert!(batch_txt.contains("Alpha 42"));
}

#[tokio::test]
async fn search_formatting_and_errors_match_fixture() {
    let raw = include_str!("../../../testdata/search_cases.json");
    let cases: Value = serde_json::from_str(raw).unwrap();

    let res = SearchResult {
        query: "rust".to_string(),
        answers: vec!["42".to_string(), "forty-two".to_string()],
        infoboxes: vec![SearchInfobox {
            title: "Rust".to_string(),
            content: "A  language\nfor systems.".to_string(),
        }],
        hits: vec![
            SearchHit {
                title: " First ".to_string(),
                url: "https://one.example".to_string(),
                snippet: "One\n  two".to_string(),
                engine: "ddg".to_string(),
                score: 1.0,
            },
            SearchHit {
                title: "No address".to_string(),
                url: String::new(),
                snippet: String::new(),
                engine: "ddg".to_string(),
                score: 0.9,
            },
            SearchHit {
                title: String::new(),
                url: "https://three.example".to_string(),
                snippet: String::new(),
                engine: "ddg".to_string(),
                score: 0.8,
            },
            SearchHit {
                title: "Fourth".to_string(),
                url: "https://four.example".to_string(),
                snippet: String::new(),
                engine: "ddg".to_string(),
                score: 0.7,
            },
        ],
        unresponsive_engines: vec![("duckduckgo".to_string(), "CAPTCHA".to_string())],
        elapsed_ms: 1,
    };

    assert_eq!(
        format_search_result(&res, 2),
        cases["results"]["limit_2_expected"].as_str().unwrap()
    );

    let trunc = SearchResult {
        hits: vec![SearchHit {
            title: String::new(),
            url: "https://x.example".to_string(),
            snippet: "a".repeat(900),
            engine: "ddg".to_string(),
            score: 1.0,
        }],
        ..SearchResult::default()
    };
    assert_eq!(
        format_search_result(&trunc, 8),
        cases["snippets_truncated"]["expected"].as_str().unwrap()
    );

    let failed = SearchResult {
        unresponsive_engines: vec![
            ("duckduckgo".to_string(), "CAPTCHA".to_string()),
            ("google".to_string(), "timeout".to_string()),
        ],
        ..SearchResult::default()
    };
    assert_eq!(
        format_search_result(&failed, 8),
        cases["nothing_found_with_failures"]["expected"]
            .as_str()
            .unwrap()
    );
    assert_eq!(
        format_search_result(&SearchResult::default(), 8),
        cases["nothing_found_empty"]["expected"].as_str().unwrap()
    );

    let server = make_server(McpMode::Lean);
    for err_case in cases["errors"].as_array().unwrap() {
        let q = err_case["query"].as_str().unwrap();
        let expected_txt = err_case["expected_text"].as_str().unwrap();
        let resp = server
            .handle_line(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 99,
                    "method": "tools/call",
                    "params": {"name": "search", "arguments": {"query": q}}
                })
                .to_string(),
            )
            .await
            .unwrap()
            .payload;
        assert_eq!(resp["result"]["isError"], true);
        let msg = resp["result"]["content"][0]["text"]
            .as_str()
            .expect("error text");
        assert!(
            msg.contains(expected_txt),
            "expected error detail '{expected_txt}' in self-healing message: {msg}"
        );
        assert!(msg.contains("Why:"), "missing Why: in {msg}");
        assert!(msg.contains("Fix:"), "missing Fix: in {msg}");
        assert!(msg.contains("Example:"), "missing Example: in {msg}");
    }
}

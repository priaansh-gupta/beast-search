#![forbid(unsafe_code)]
//! Offline parity and integration tests for `bs-search`.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use bs_core::{
    BeastError, FetchRequest, FetchResponse, Fetcher, Result, SearchHit, SearchInfobox,
    SearchProvider, SearchResult,
};
use bs_search::{MetaSearchConfig, MetaSearchEngine, format_search_result, validate_query};
use bytes::Bytes;
use serde::Deserialize;

fn fixture_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("testdata")
        .join(rel)
}

#[derive(Debug, Deserialize)]
struct SearchFixture {
    results: ResultsCase,
    snippets_truncated: SimpleCase,
    nothing_found_with_failures: SimpleCase,
    nothing_found_empty: SimpleCase,
    errors: Vec<ErrorCase>,
}

#[derive(Debug, Deserialize)]
struct ResultsCase {
    input: RawSearchJson,
    query: String,
    expected_asked_query: String,
    limit_2_expected: String,
    limit_0_contains: String,
    limit_0_not_contains: String,
}

#[derive(Debug, Deserialize)]
struct SimpleCase {
    input: RawSearchJson,
    expected: String,
}

#[derive(Debug, Deserialize)]
struct ErrorCase {
    query: String,
    expected_text: String,
    is_error: bool,
}

#[derive(Debug, Deserialize)]
struct RawSearchJson {
    #[serde(default)]
    answers: Vec<serde_json::Value>,
    #[serde(default)]
    infoboxes: Vec<RawInfobox>,
    #[serde(default)]
    results: Vec<RawHit>,
    #[serde(default)]
    unresponsive_engines: Vec<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct RawInfobox {
    #[serde(default)]
    infobox: String,
    #[serde(default)]
    content: String,
}

#[derive(Debug, Deserialize)]
struct RawHit {
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    content: String,
}

fn to_search_result(query: &str, raw: &RawSearchJson) -> SearchResult {
    let answers = raw
        .answers
        .iter()
        .filter_map(|v| match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Object(map) => map
                .get("answer")
                .and_then(|a| a.as_str())
                .map(str::to_string),
            _ => None,
        })
        .collect();

    let infoboxes = raw
        .infoboxes
        .iter()
        .map(|ib| SearchInfobox {
            title: ib.infobox.clone(),
            content: ib.content.clone(),
        })
        .collect();

    let hits = raw
        .results
        .iter()
        .map(|h| SearchHit {
            title: h.title.clone(),
            url: h.url.clone(),
            snippet: h.content.clone(),
            engine: "mock".to_string(),
            score: 1.0,
        })
        .collect();

    let unresponsive_engines = raw
        .unresponsive_engines
        .iter()
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let eng = pair.first().cloned().unwrap_or_default();
            let reason = pair.get(1).cloned().unwrap_or_default();
            (eng, reason)
        })
        .collect();

    SearchResult {
        query: query.to_string(),
        answers,
        infoboxes,
        hits,
        unresponsive_engines,
        elapsed_ms: 0,
    }
}

#[test]
fn search_formatting_fixture_parity() {
    let raw = std::fs::read_to_string(fixture_path("search_cases.json"))
        .expect("read testdata/search_cases.json");
    let fixture: SearchFixture = serde_json::from_str(&raw).expect("parse search_cases.json");

    let asked = validate_query(&fixture.results.query).unwrap();
    assert_eq!(asked, fixture.results.expected_asked_query);

    let res = to_search_result(&asked, &fixture.results.input);
    assert_eq!(
        format_search_result(&res, 2),
        fixture.results.limit_2_expected
    );

    let lim0 = format_search_result(&res, 0);
    assert!(lim0.contains(&fixture.results.limit_0_contains));
    assert!(!lim0.contains(&fixture.results.limit_0_not_contains));

    let trunc = to_search_result("x", &fixture.snippets_truncated.input);
    assert_eq!(
        format_search_result(&trunc, 8),
        fixture.snippets_truncated.expected
    );

    let failed = to_search_result("x", &fixture.nothing_found_with_failures.input);
    assert_eq!(
        format_search_result(&failed, 8),
        fixture.nothing_found_with_failures.expected
    );

    let empty = to_search_result("x", &fixture.nothing_found_empty.input);
    assert_eq!(
        format_search_result(&empty, 8),
        fixture.nothing_found_empty.expected
    );

    for err_case in fixture.errors {
        assert!(err_case.is_error);
        let err = validate_query(&err_case.query).unwrap_err();
        assert_eq!(err.to_string(), err_case.expected_text);
    }
}

struct MockFetcher {
    calls: Arc<AtomicUsize>,
    per_host_calls: Arc<tokio::sync::Mutex<HashMap<String, usize>>>,
    routes: HashMap<&'static str, (u16, String, &'static str, u64)>,
}

impl MockFetcher {
    fn new(routes: HashMap<&'static str, (u16, String, &'static str, u64)>) -> Self {
        Self {
            calls: Arc::new(AtomicUsize::new(0)),
            per_host_calls: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            routes,
        }
    }
}

#[async_trait]
impl Fetcher for MockFetcher {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let host = url::Url::parse(&request.url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        {
            let mut guard = self.per_host_calls.lock().await;
            *guard.entry(host.clone()).or_insert(0) += 1;
        }

        if let Some((status, body, ct, delay_ms)) = self.routes.get(host.as_str()) {
            if *delay_ms > 0 {
                tokio::time::sleep(Duration::from_millis(*delay_ms)).await;
            }
            return Ok(FetchResponse {
                url: request.url,
                status: *status,
                content_type: (*ct).to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from(body.clone()),
                title: None,
                text: None,
                elapsed_ms: *delay_ms,
            });
        }
        Err(BeastError::Transport("unmocked host".to_string()))
    }
}

fn sample_routes() -> HashMap<&'static str, (u16, String, &'static str, u64)> {
    let mut routes = HashMap::new();
    routes.insert(
        "html.duckduckgo.com",
        (
            200,
            r#"<div class="web-result">
                 <a class="result__a" href="https://duckduckgo.com/l/?uddg=https%3A%2F%2Fwww.rust-lang.org%2F%3Futm_source%3Dddg">Rust Language</a>
                 <a class="result__snippet">Official Rust site.</a>
               </div>
               <div class="web-result">
                 <a class="result__a" href="https://example.org/other">Other</a>
                 <a class="result__snippet">Other hit.</a>
               </div>"#.to_string(),
            "text/html",
            10,
        ),
    );
    routes.insert(
        "www.bing.com",
        (
            200,
            r#"<li class="b_algo"><h2><a href="https://www.bing.com/ck/a?u=a1aHR0cHM6Ly93d3cucnVzdC1sYW5nLm9yZy8">Rust</a></h2><div class="b_caption"><p>A language empowering everyone to build reliable and efficient software.</p></div></li>"#.to_string(),
            "text/html",
            15,
        ),
    );
    routes.insert(
        "api.duckduckgo.com",
        (
            200,
            r#"{"Answer":"42","Heading":"Rust","AbstractText":"Systems language","AbstractURL":""}"#.to_string(),
            "application/json",
            5,
        ),
    );
    routes.insert(
        "en.wikipedia.org",
        (
            200,
            r#"{"query":{"pages":{"1":{"index":1,"title":"Rust (programming language)","fullurl":"https://en.wikipedia.org/wiki/Rust_(programming_language)","extract":"Rust is a systems language."}}}}"#.to_string(),
            "application/json",
            20,
        ),
    );
    routes.insert(
        "www.mojeek.com",
        (429, "<title>Captcha</title>".to_string(), "text/html", 5),
    );
    routes
}

#[tokio::test]
async fn meta_search_fuses_rrf_trips_breaker_and_coalesces() {
    let mock = Arc::new(MockFetcher::new(sample_routes()));
    let cfg = MetaSearchConfig {
        soft_timeout: Duration::from_millis(500),
        hard_timeout: Duration::from_millis(1000),
        quorum_grace: Some(Duration::from_millis(80)),
        circuit_breaker_cooldown: Duration::from_secs(60),
        rrf_k: 60.0,
    };
    let engine = Arc::new(MetaSearchEngine::with_config_in_memory(mock.clone(), cfg));

    // Reject invalid queries before hitting fetcher.
    assert!(matches!(
        engine.search("   ", 8).await.unwrap_err(),
        BeastError::SearchEmptyQuery
    ));
    assert!(matches!(
        engine.search("!! rust", 8).await.unwrap_err(),
        BeastError::SearchBangUnsupported
    ));
    assert_eq!(mock.calls.load(Ordering::SeqCst), 0);

    // Concurrent identical searches coalesce into a single fan-out.
    let e1 = Arc::clone(&engine);
    let e2 = Arc::clone(&engine);
    let (r1, r2) = tokio::join!(e1.search(" rust ", 8), e2.search("rust", 8));
    let r1 = r1.unwrap();
    let r2 = r2.unwrap();
    assert_eq!(r1.hits, r2.hits);
    assert_eq!(r1.answers, vec!["42"]);
    assert_eq!(r1.hits[0].url, "https://www.rust-lang.org/");
    assert_eq!(
        r1.hits[0].snippet,
        "A language empowering everyone to build reliable and efficient software."
    );
    let calls_after_first = mock.calls.load(Ordering::SeqCst);
    assert_eq!(calls_after_first, 13);

    // Second sequential search skips mojeek due to 60s circuit breaker.
    let _r3 = engine.search("rust", 8).await.unwrap();
    let host_counts = mock.per_host_calls.lock().await;
    assert_eq!(host_counts.get("www.mojeek.com").copied(), Some(1));
}

#[tokio::test]
async fn meta_search_all_engines_fail_reports_unresponsive() {
    let mock = Arc::new(MockFetcher::new(HashMap::new()));
    let cfg = MetaSearchConfig {
        soft_timeout: Duration::from_millis(100),
        hard_timeout: Duration::from_millis(200),
        quorum_grace: Some(Duration::from_millis(20)),
        circuit_breaker_cooldown: Duration::from_secs(60),
        rrf_k: 60.0,
    };
    let engine = MetaSearchEngine::with_config_in_memory(mock, cfg);
    let res = engine.search("rust", 8).await.unwrap();
    assert!(res.hits.is_empty());
    assert!(!res.unresponsive_engines.is_empty());
    let formatted = format_search_result(&res, 8);
    assert!(formatted.starts_with("No results found. Engines that failed:"));
}

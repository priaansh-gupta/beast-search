#![forbid(unsafe_code)]

use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
    sync::{Arc, Mutex},
};

use async_trait::async_trait;
use bs_core::{
    Result,
    traits::{FetchRequest, FetchResponse, Fetcher},
};
use bs_dev::{
    AuditRequest, BotAccessStatus, ConfidenceTier, DesignRequest, DevService, EcosystemKind,
    EcosystemSearchRequest, GeoEndpointStatus, IngestLimits, RULE_CATALOG, RepoIngestRequest,
    audit::{AimdPacer, compute_redb_pagerank},
    design::extract_static_design,
    git::{build_mermaid_diagram, build_repo_wiki, format_token_count, ingest_entries},
};
use bytes::Bytes;
use serde_json::Value;
use zip::{ZipWriter, write::SimpleFileOptions};

struct MockFetcher {
    responses: BTreeMap<String, (u16, Vec<u8>)>,
    recorded_requests: Mutex<Vec<FetchRequest>>,
}

impl MockFetcher {
    fn new(responses: BTreeMap<String, (u16, Vec<u8>)>) -> Self {
        Self {
            responses,
            recorded_requests: Mutex::new(Vec::new()),
        }
    }

    fn requests(&self) -> Vec<FetchRequest> {
        self.recorded_requests.lock().unwrap().clone()
    }
}

#[async_trait]
impl Fetcher for MockFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        self.recorded_requests.lock().unwrap().push(req.clone());
        let (status, body) = self
            .responses
            .get(&req.url)
            .cloned()
            .unwrap_or((404, b"not found".to_vec()));
        Ok(FetchResponse {
            url: req.url,
            status,
            content_type: "application/json".to_string(),
            charset: Some("utf-8".to_string()),
            headers: vec![("content-type".to_string(), "application/json".to_string())],
            body: Bytes::from(body),
            title: None,
            text: None,
            elapsed_ms: 5,
        })
    }
}

#[test]
fn parity_bs_git_fixture() {
    let raw = include_str!("fixtures/bs_git_parity.json");
    let fixture: Value = serde_json::from_str(raw).expect("valid git fixture");

    let limits = IngestLimits::default();
    assert_eq!(
        limits.max_file_size_bytes,
        fixture["expected_heuristics"]["limits"]["max_file_size_bytes"]
            .as_u64()
            .unwrap() as usize
    );
    assert_eq!(
        limits.max_directory_depth,
        fixture["expected_heuristics"]["limits"]["max_directory_depth"]
            .as_u64()
            .unwrap() as usize
    );
    assert_eq!(
        limits.max_files,
        fixture["expected_heuristics"]["limits"]["max_files"]
            .as_u64()
            .unwrap() as usize
    );
    assert_eq!(
        limits.max_total_size_bytes,
        fixture["expected_heuristics"]["limits"]["max_total_size_bytes"]
            .as_u64()
            .unwrap() as usize
    );

    let mut req = RepoIngestRequest::new(fixture["input"]["repo"].as_str().unwrap());
    req.branch = fixture["input"]["branch"].as_str().map(ToString::to_string);
    req.commit = fixture["input"]["commit"].as_str().map(ToString::to_string);
    req.subpath = fixture["input"]["subpath"]
        .as_str()
        .map(ToString::to_string);

    let entries = vec![
        (
            "src/main.rs".to_string(),
            "mod lib;\nfn main() { println!(\"hi\"); }\n".to_string(),
        ),
        (
            "src/lib.rs".to_string(),
            "//! Core library\npub fn greet() {}\n".to_string(),
        ),
    ];
    let digest = ingest_entries(&req, &entries).expect("ingest entries");

    for needle in fixture["expected_output"]["summary_contains"]
        .as_array()
        .unwrap()
    {
        let s = needle.as_str().unwrap();
        assert!(
            digest.summary.contains(s),
            "summary missing `{s}`:\n{}",
            digest.summary
        );
    }

    // Default branches `main` and `master` are omitted from summary.
    let mut main_req = req.clone();
    main_req.branch = Some("main".to_string());
    let main_digest = ingest_entries(&main_req, &entries).expect("main ingest");
    assert!(!main_digest.summary.contains("Branch:"));

    assert_eq!(format_token_count(1_500), "1.5k");
    assert_eq!(format_token_count(2_000_000), "2.0M");

    let diagram = build_mermaid_diagram(&digest);
    assert_eq!(diagram.format, "mermaid");
    assert!(diagram.mermaid.starts_with("flowchart TD"));
    assert!(!diagram.edges.is_empty());

    let wiki = build_repo_wiki(&digest, &diagram);
    assert!(wiki.llms_txt.contains("# octocat/hello-world"));
    assert!(wiki.markdown.contains("```mermaid"));
}

#[test]
fn parity_bs_design_fixture() {
    let raw = include_str!("fixtures/bs_design_parity.json");
    let fixture: Value = serde_json::from_str(raw).expect("valid design fixture");

    let url = fixture["input"]["url"].as_str().unwrap();
    let html = fixture["input"]["html_sample"].as_str().unwrap();
    let spec = extract_static_design(url, html);

    let expected_sem = &fixture["expected_output"]["colors"]["semantic"];
    for role in ["primary", "background", "text", "accent"] {
        assert_eq!(
            spec.colors.semantic.get(role).map(String::as_str),
            expected_sem[role].as_str(),
            "mismatch on semantic color role `{role}`"
        );
    }

    assert_eq!(spec.typography.styles.len(), 2);
    assert_eq!(spec.typography.styles[0].family, "Inter");
    assert_eq!(spec.typography.styles[0].size, "16px");
    assert_eq!(spec.typography.styles[0].weight, 400);
    assert_eq!(
        spec.typography.styles[0].line_height.as_deref(),
        Some("1.5")
    );
    assert_eq!(spec.typography.styles[0].context, "body");

    assert_eq!(spec.typography.styles[1].family, "Inter");
    assert_eq!(spec.typography.styles[1].size, "32px");
    assert_eq!(spec.typography.styles[1].weight, 700);
    assert_eq!(spec.typography.styles[1].context, "heading");

    assert_eq!(spec.spacing.common_px, vec![16, 24]);
    assert_eq!(spec.border_radius, vec!["8px".to_string()]);
    assert_eq!(spec.confidence, ConfidenceTier::High);
    assert!(spec.design_md.starts_with("---\n"));
    assert!(spec.design_md.contains("```yaml"));
    assert!(spec.design_md.contains("{color.primary}"));
}

#[tokio::test]
async fn parity_bs_audit_fixture() {
    let raw = include_str!("fixtures/bs_audit_parity.json");
    let fixture: Value = serde_json::from_str(raw).expect("valid audit fixture");

    assert!(
        RULE_CATALOG.len() >= 120,
        "expected >= 120 rules, got {}",
        RULE_CATALOG.len()
    );
    for rule in RULE_CATALOG {
        assert!(
            rule.code
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'),
            "rule code `{}` is not SCREAMING_SNAKE_CASE",
            rule.code
        );
    }

    let base_url = fixture["input"]["base_url"].as_str().unwrap();
    let mut responses = BTreeMap::new();
    responses.insert(
        format!("{base_url}/llms.txt"),
        (200, b"# Example\n> Guide".to_vec()),
    );
    let fetcher = Arc::new(MockFetcher::new(responses));
    let svc = DevService::new(fetcher);

    let mut req = AuditRequest::new(base_url);
    req.html_override = fixture["input"]["html_sample"]
        .as_str()
        .map(ToString::to_string);
    req.robots_override = fixture["input"]["robots_txt"]
        .as_str()
        .map(ToString::to_string);

    let report = svc.audit_site(&req).await.expect("audit_site");

    assert_eq!(report.geo_endpoints.llms_txt, GeoEndpointStatus::Present);
    assert!(report.robots_txt.found);
    assert!(!report.robots_txt.wildcard_disallow_all);
    assert_eq!(
        report.robots_txt.ai_bot_status.get("GPTBot"),
        Some(&BotAccessStatus::Blocked)
    );
    assert_eq!(
        report.robots_txt.ai_bot_status.get("ClaudeBot"),
        Some(&BotAccessStatus::Allowed)
    );

    for bot in fixture["expected_heuristics"]["ai_bots_checked"]
        .as_array()
        .unwrap()
    {
        let name = bot.as_str().unwrap();
        assert!(
            report.robots_txt.ai_bot_status.contains_key(name),
            "missing AI bot `{name}`"
        );
    }

    assert!(report.aeo.schema_org.found);
    assert!(report.aeo.schema_org.types.contains(&"FAQPage".to_string()));
    assert!(report.aeo.schema_org.has_faq_schema);
    assert_eq!(
        report.aeo.schema_org.date_published.as_deref(),
        Some("2026-01-15")
    );
    assert_eq!(report.aeo.schema_org.authors, vec!["Ada".to_string()]);
    assert!(!report.issues.iter().any(|i| i.code == "TITLE_MISSING"));
}

#[tokio::test]
async fn integration_zipball_ingest_and_structured_apis_disable_fallbacks() {
    let mut zip_buf = Vec::new();
    {
        let cursor = Cursor::new(&mut zip_buf);
        let mut zw = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default();
        zw.start_file("octocat-demo-abc/src/lib.rs", opts).unwrap();
        zw.write_all(b"//! Demo\npub fn run() {}\n").unwrap();
        zw.finish().unwrap();
    }

    let mut responses = BTreeMap::new();
    responses.insert(
        "https://api.github.com/repos/octocat/demo".to_string(),
        (200, br#"{"default_branch":"main"}"#.to_vec()),
    );
    responses.insert(
        "https://codeload.github.com/octocat/demo/zip/main".to_string(),
        (200, zip_buf),
    );
    responses.insert(
        "https://crates.io/api/v1/crates?q=tokio&per_page=5".to_string(),
        (
            200,
            br#"{"crates":[{"name":"tokio","max_stable_version":"1.40.0","description":"Async runtime","downloads":1000}]}"#.to_vec(),
        ),
    );
    responses.insert(
        "https://registry.npmjs.org/-/v1/search?text=vite&size=5".to_string(),
        (
            200,
            br#"{"objects":[{"package":{"name":"vite","version":"6.0.0","description":"Build tool"}}]}"#.to_vec(),
        ),
    );
    responses.insert(
        "https://pypi.org/pypi/fastapi/json".to_string(),
        (
            200,
            br#"{"info":{"name":"fastapi","version":"0.115.0","summary":"Web framework","project_url":"https://pypi.org/project/fastapi/"}}"#.to_vec(),
        ),
    );
    responses.insert(
        "http://127.0.0.1:9222/json/computed-styles?url=https%3A%2F%2Fexample.com".to_string(),
        (
            200,
            br##"{"colors":{"primary":"#ff00aa"},"body_font":"Geist"}"##.to_vec(),
        ),
    );

    let fetcher = Arc::new(MockFetcher::new(responses));
    let svc = DevService::new(fetcher.clone());

    let digest = svc
        .ingest_repo(&RepoIngestRequest::new("octocat/demo"))
        .await
        .expect("zip ingest");
    assert_eq!(digest.files_analyzed, 1);
    assert_eq!(digest.files[0].path, "src/lib.rs");

    let mut crates_req = EcosystemSearchRequest::new(EcosystemKind::Crates, "tokio");
    crates_req.limit = 5;
    let crates_res = svc.search_ecosystem(&crates_req).await.expect("crates");
    assert_eq!(crates_res.items[0].name, "tokio");

    let mut npm_req = EcosystemSearchRequest::new(EcosystemKind::Npm, "vite");
    npm_req.limit = 5;
    let npm_res = svc.search_ecosystem(&npm_req).await.expect("npm");
    assert_eq!(npm_res.items[0].name, "vite");

    let pypi_req = EcosystemSearchRequest::new(EcosystemKind::Pypi, "fastapi");
    let pypi_res = svc.search_ecosystem(&pypi_req).await.expect("pypi");
    assert_eq!(pypi_res.items[0].name, "fastapi");

    let mut design_req = DesignRequest::new("https://example.com");
    design_req.html_override = Some(
        "<html><head><style>body{font-family:Arial;font-size:16px;}</style></head><body></body></html>"
            .to_string(),
    );
    design_req.cdp_url = Some("http://127.0.0.1:9222".to_string());
    let design = svc.extract_design(&design_req).await.expect("design cdp");
    assert!(design.cdp_used);
    assert_eq!(
        design.colors.semantic.get("primary").map(String::as_str),
        Some("#ff00aa")
    );
    assert_eq!(design.typography.styles[0].family, "Geist");

    for req in fetcher.requests() {
        assert!(
            !req.allow_fallbacks,
            "structured API request `{}` must set allow_fallbacks = false",
            req.url
        );
    }
}

#[test]
fn redb_pagerank_and_aimd_pacer() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("graph.redb");
    let edges = vec![
        (
            "https://a.test/".to_string(),
            "https://a.test/b".to_string(),
        ),
        (
            "https://a.test/b".to_string(),
            "https://a.test/c".to_string(),
        ),
        (
            "https://a.test/c".to_string(),
            "https://a.test/".to_string(),
        ),
    ];
    let ranks = compute_redb_pagerank(&db_path, &edges).expect("redb pagerank");
    assert_eq!(ranks.len(), 3);
    let sum: f64 = ranks.values().sum();
    assert!((sum - 1.0).abs() < 1e-6, "pagerank sum was {sum}");

    let mut pacer = AimdPacer::default();
    let initial = pacer.delay_ms;
    pacer.on_throttle();
    assert_eq!(pacer.delay_ms, initial * 2);
    pacer.on_success();
    assert_eq!(pacer.delay_ms, initial * 2 - 25);
}

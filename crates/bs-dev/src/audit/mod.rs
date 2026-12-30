//! Unified SEO + GEO + AEO visibility engine (`bs audit <url>` / `bs seo`).

pub mod a11y;
pub mod aeo;
pub mod cro;
pub mod graph;
pub mod keywords;
pub mod robots;
pub mod rules;
pub mod sarif;
pub mod seo_checks;

use std::sync::atomic::{AtomicU64, Ordering};
use std::{collections::BTreeMap, path::PathBuf};

static GRAPH_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempGraphFile(PathBuf);

impl Drop for TempGraphFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use bs_extract::Selector;
use serde::{Deserialize, Serialize};
use url::Url;

pub use a11y::{A11yFinding, A11yIssueKind, A11yReport, check_a11y};
pub use aeo::{AeoReport, SchemaOrgReport, analyze_aeo};
pub use cro::{CroAuditFinding, CroAuditReport, CroFrameworkEntry, cro_checklist, evaluate_cro};
pub use graph::{AimdPacer, compute_redb_pagerank, power_iteration_pagerank};
pub use keywords::{
    DiscoveredKeyword, HeadingGapReport, KeywordCluster, KeywordDiscoveryOptions,
    KeywordDiscoveryReport, QUESTION_MODIFIERS, QuestionCategory, SuggestEngine, WikiDemandProxy,
    categorize_question, cluster_by_serp_overlap, discover_keywords, expand_seed_queries,
    fetch_wikimedia_pageviews, heading_gap_from_texts, heading_gap_report, parse_suggest_response,
    parse_wikimedia_pageviews,
};
pub use robots::{
    AI_BOT_MATRIX, AI_BOTS, AiBotMatrixEntry, AiBotMatrixReport, AiBotRole, AiBotToken,
    AiDiscoveryCheck, BotAccessStatus, GeoEndpointStatus, GeoEndpointsReport, RobotsAudit,
    RobotsRules, analyze_ai_bot_matrix, check_ai_discovery_content, has_any_geo_endpoint,
    probe_geo_endpoints,
};
pub use rules::{AuditIssue, RULE_CATALOG, RuleCategory, RuleDef, Severity, evaluate_rules};
pub use sarif::{build_sarif, format_sarif};
pub use seo_checks::{
    AnchorCheckReport, HreflangEntry, HreflangIssueKind, HreflangReciprocityIssue, HreflangReport,
    NearDuplicatePair, RedirectChainSummary, RedirectHop, check_fragment_anchors,
    check_hreflang_reciprocity, compute_simhash64, detect_near_duplicates, extract_hreflang_links,
    simhash_hamming_distance, summarize_redirect_chain,
};

/// Request parameters for `bs audit` / `bs seo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRequest {
    /// Target page or site root URL.
    pub url: String,
    /// Optional HTML override (for offline/test evaluation).
    pub html_override: Option<String>,
    /// Optional `robots.txt` override (for offline/test evaluation).
    pub robots_override: Option<String>,
    /// Optional `redb` database path for link-graph PageRank persistence.
    pub graph_db_path: Option<PathBuf>,
    /// Maximum additional internal pages to probe for link-graph PageRank (0 = single page).
    pub max_graph_pages: usize,
}

impl AuditRequest {
    /// Creates a default audit request for a URL.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            html_override: None,
            robots_override: None,
            graph_db_path: None,
            max_graph_pages: 0,
        }
    }
}

/// Complete SEO + GEO + AEO audit report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditReport {
    /// Audited URL.
    pub url: String,
    /// `robots.txt` analysis across `*` and 12+ AI bots.
    pub robots_txt: RobotsAudit,
    /// GEO discovery endpoints (`/llms.txt`, `/llms-full.txt`, `/.well-known/ai.json`).
    pub geo_endpoints: GeoEndpointsReport,
    /// AEO `Schema.org`, question-headings, snippet readiness, and `keywords` report.
    pub aeo: AeoReport,
    /// `redb`-backed PageRank scores (URL -> rank).
    pub pagerank: BTreeMap<String, f64>,
    /// Triggered rules from the 120+ rule catalog.
    pub issues: Vec<AuditIssue>,
    /// Count of `Critical` issues.
    pub critical_count: usize,
    /// Count of `Warning` issues.
    pub warning_count: usize,
    /// Count of `Notice` issues.
    pub notice_count: usize,
    /// Overall visibility score in `[0, 100]`.
    pub score: u8,
}

/// Executes the unified SEO + GEO + AEO visibility audit.
pub async fn audit_site(fetcher: &dyn Fetcher, req: &AuditRequest) -> Result<AuditReport> {
    let parsed_url =
        Url::parse(&req.url).map_err(|e| BeastError::InvalidUrl(format!("{}: {e}", req.url)))?;
    if req.html_override.is_none() && !matches!(parsed_url.scheme(), "http" | "https") {
        return Err(BeastError::InvalidUrl(format!(
            "unsupported scheme `{}` for audit",
            parsed_url.scheme()
        )));
    }
    let origin = format!(
        "{}://{}{}",
        parsed_url.scheme(),
        parsed_url.host_str().unwrap_or(""),
        parsed_url
            .port()
            .map_or_else(String::new, |p| format!(":{p}"))
    );

    let (html, headers) = match &req.html_override {
        Some(raw) => (raw.clone(), Vec::new()),
        None => {
            let fetch_req = FetchRequest {
                url: req.url.clone(),
                method: HttpMethod::Get,
                ..Default::default()
            };
            let resp = fetcher.fetch(fetch_req).await?;
            if resp.status >= 400 {
                return Err(BeastError::HttpStatus(resp.status));
            }
            (
                String::from_utf8_lossy(&resp.body).into_owned(),
                resp.headers,
            )
        }
    };

    let robots_audit = match &req.robots_override {
        Some(raw) => RobotsRules::parse_multi(raw, AI_BOTS),
        None => fetch_and_parse_robots(fetcher, &origin).await,
    };

    let geo_endpoints = probe_geo_endpoints(fetcher, &origin).await?;

    let url_clone = req.url.clone();
    let html_clone = html.clone();
    let robots_clone = robots_audit.clone();
    let geo_clone = geo_endpoints.clone();

    let (aeo, issues, edges) = tokio::task::spawn_blocking(move || {
        let sel = Selector::parse_bytes(html_clone.as_bytes(), &url_clone, None);
        let aeo = analyze_aeo(&sel);
        let issues = evaluate_rules(
            &url_clone,
            &html_clone,
            &headers,
            &sel,
            &robots_clone,
            &geo_clone,
            &aeo,
        );
        let edges = extract_internal_edges(&url_clone, &sel);
        (aeo, issues, edges)
    })
    .await
    .map_err(|e| BeastError::ExtractionFailed(format!("audit DOM pass panicked: {e}")))?;

    let pagerank = if !edges.is_empty() {
        let db_path = req.graph_db_path.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(path) = db_path {
                compute_redb_pagerank(&path, &edges)
            } else {
                let seq = GRAPH_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
                let tmp = TempGraphFile(
                    std::env::temp_dir()
                        .join(format!("bs_dev_graph_{}_{seq}.redb", std::process::id())),
                );
                compute_redb_pagerank(&tmp.0, &edges)
            }
        })
        .await
        .map_err(|e| BeastError::ExtractionFailed(format!("pagerank task panicked: {e}")))??
    } else {
        BTreeMap::new()
    };

    let critical_count = issues
        .iter()
        .filter(|i| i.severity == Severity::Critical)
        .count();
    let warning_count = issues
        .iter()
        .filter(|i| i.severity == Severity::Warning)
        .count();
    let notice_count = issues
        .iter()
        .filter(|i| i.severity == Severity::Notice)
        .count();

    let penalty = critical_count
        .saturating_mul(15)
        .saturating_add(warning_count.saturating_mul(5))
        .saturating_add(notice_count);
    let score = 100usize.saturating_sub(penalty).min(100) as u8;

    Ok(AuditReport {
        url: req.url.clone(),
        robots_txt: robots_audit,
        geo_endpoints,
        aeo,
        pagerank,
        issues,
        critical_count,
        warning_count,
        notice_count,
        score,
    })
}

async fn fetch_and_parse_robots(fetcher: &dyn Fetcher, origin: &str) -> RobotsAudit {
    let req = FetchRequest {
        url: format!("{origin}/robots.txt"),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        ..Default::default()
    };

    match fetcher.fetch(req).await {
        Ok(resp) if (200..300).contains(&resp.status) => {
            let text = String::from_utf8_lossy(&resp.body);
            RobotsRules::parse_multi(&text, AI_BOTS)
        }
        _ => RobotsAudit {
            found: false,
            wildcard_disallow_all: false,
            ai_bot_status: BTreeMap::new(),
            sitemaps: Vec::new(),
        },
    }
}

fn extract_internal_edges(base_url: &str, sel: &Selector) -> Vec<(String, String)> {
    let Ok(base) = Url::parse(base_url) else {
        return Vec::new();
    };
    let Ok(elements) = sel.css("a[href]") else {
        return Vec::new();
    };
    let mut edges = Vec::new();
    for el in elements {
        if let Some(href) = el.attr("href")
            && let Ok(resolved) = base.join(href)
            && resolved.host_str() == base.host_str()
        {
            edges.push((base_url.to_string(), resolved.to_string()));
        }
    }
    edges
}

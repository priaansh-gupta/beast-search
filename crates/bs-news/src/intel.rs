#![forbid(unsafe_code)]
//! Native zero-key news intelligence module.
//!
//! Synthesizes four complementary patterns using Beast Search's SSRF-safe
//! [`bs_core::traits::Fetcher`]:
//! - **Country-risk & chokepoint feeds**: static registry of strategic maritime
//!   chokepoints and keyword-based risk classification.
//! - **Real-time aggregator source registry**: curated zero-key RSS, Atom, and
//!   JSON sources grouped by domain category.
//! - **Trend-radar topic scoring**: cross-source topic extraction and ranking.
//! - **GDELT Doc 2.0 JSON API**: zero-key global event/article search.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use bs_core::traits::{FetchRequest, Fetcher};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

/// GDELT Doc 2.0 zero-key JSON endpoint.
pub const GDELT_DOC_API_URL: &str = "https://api.gdeltproject.org/api/v2/doc/doc";

/// Default maximum items returned in an [`IntelReport`].
pub const DEFAULT_MAX_ITEMS: usize = 25;

/// Hard upper bound for requested GDELT records per query.
const MAX_GDELT_RECORDS: usize = 100;

/// Maximum response bytes accepted from an upstream news feed.
const MAX_FEED_BYTES: usize = 2 * 1024 * 1024;

/// Upstream fetch timeout in milliseconds.
const FEED_TIMEOUT_MS: u64 = 15_000;

/// Percent-encoding set for query values.
const QUERY_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b'=')
    .add(b'?');

/// Result alias for news intelligence operations.
pub type IntelResult<T> = Result<T, IntelError>;

/// Errors produced by the news intelligence module.
#[derive(Debug, Error)]
pub enum IntelError {
    /// Upstream HTTP fetch failed.
    #[error("fetch failed for {source_id}: {message}")]
    Fetch { source_id: String, message: String },
    /// Response payload could not be parsed.
    #[error("parse error for {source_id}: {message}")]
    Parse { source_id: String, message: String },
    /// Query was empty or invalid.
    #[error("invalid query: {0}")]
    InvalidQuery(String),
}

/// High-level category for aggregator sources and news items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IntelCategory {
    /// Global affairs and geopolitics.
    World,
    /// Technology, AI, and infrastructure.
    Tech,
    /// Macro, markets, and commodities.
    Finance,
    /// Energy grids, oil, gas, and renewables.
    Energy,
    /// Cybersecurity, advisories, and defense.
    Security,
    /// Science, climate, and public health.
    Science,
}

/// Wire format of a registered upstream feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedFormat {
    /// JSON API response (e.g. GDELT).
    Json,
    /// RSS 2.0 XML feed.
    Rss,
    /// Atom 1.0 XML feed.
    Atom,
}

/// Classified risk level for an intelligence item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RiskLevel {
    /// Routine reporting with no elevated risk keywords.
    #[default]
    Low,
    /// Notable operational, market, or policy friction.
    Moderate,
    /// Active disruption, outage, or diplomatic escalation.
    Elevated,
    /// Armed conflict, severe sanctions, or major infrastructure shock.
    High,
    /// Acute systemic or catastrophic threat signal.
    Critical,
}

/// Metadata for a curated zero-key real-time news source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct IntelSourceEntry {
    /// Stable short identifier (e.g. `"gdelt"`, `"bbc-world"`).
    pub id: &'static str,
    /// Human-readable publisher or feed name.
    pub name: &'static str,
    /// Domain category.
    pub category: IntelCategory,
    /// Zero-key endpoint URL.
    pub url: &'static str,
    /// Payload format.
    pub format: FeedFormat,
    /// Suggested polling cadence in seconds.
    pub refresh_secs: u64,
}

/// Metadata for a monitored strategic maritime or trade chokepoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ChokepointInfo {
    /// Stable short identifier.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Geographic region.
    pub region: &'static str,
    /// Baseline structural risk.
    pub baseline: RiskLevel,
    /// Lowercase match keywords used for lightweight tagging.
    pub keywords: &'static [&'static str],
}

/// Curated zero-key source registry.
pub const INTEL_SOURCE_REGISTRY: &[IntelSourceEntry] = &[
    IntelSourceEntry {
        id: "gdelt",
        name: "GDELT Doc 2.0",
        category: IntelCategory::World,
        url: GDELT_DOC_API_URL,
        format: FeedFormat::Json,
        refresh_secs: 900,
    },
    IntelSourceEntry {
        id: "bbc-world",
        name: "BBC World",
        category: IntelCategory::World,
        url: "https://feeds.bbci.co.uk/news/world/rss.xml",
        format: FeedFormat::Rss,
        refresh_secs: 600,
    },
    IntelSourceEntry {
        id: "aljazeera",
        name: "Al Jazeera",
        category: IntelCategory::World,
        url: "https://www.aljazeera.com/xml/rss/all.xml",
        format: FeedFormat::Rss,
        refresh_secs: 600,
    },
    IntelSourceEntry {
        id: "hn-front",
        name: "Hacker News Front",
        category: IntelCategory::Tech,
        url: "https://hnrss.org/frontpage",
        format: FeedFormat::Rss,
        refresh_secs: 300,
    },
    IntelSourceEntry {
        id: "bbc-tech",
        name: "BBC Technology",
        category: IntelCategory::Tech,
        url: "https://feeds.bbci.co.uk/news/technology/rss.xml",
        format: FeedFormat::Rss,
        refresh_secs: 600,
    },
    IntelSourceEntry {
        id: "cisa-alerts",
        name: "CISA Advisories",
        category: IntelCategory::Security,
        url: "https://www.cisa.gov/cybersecurity-advisories/all.xml",
        format: FeedFormat::Rss,
        refresh_secs: 900,
    },
    IntelSourceEntry {
        id: "oilprice",
        name: "OilPrice Energy",
        category: IntelCategory::Energy,
        url: "https://oilprice.com/rss/main",
        format: FeedFormat::Rss,
        refresh_secs: 900,
    },
    IntelSourceEntry {
        id: "fed-press",
        name: "Federal Reserve Press",
        category: IntelCategory::Finance,
        url: "https://www.federalreserve.gov/feeds/press_all.xml",
        format: FeedFormat::Rss,
        refresh_secs: 1800,
    },
];

/// Strategic global chokepoints for lightweight country-risk and trade tagging.
pub const CHOKEPOINT_REGISTRY: &[ChokepointInfo] = &[
    ChokepointInfo {
        id: "hormuz",
        name: "Strait of Hormuz",
        region: "Persian Gulf",
        baseline: RiskLevel::High,
        keywords: &["hormuz", "persian gulf", "strait of hormuz"],
    },
    ChokepointInfo {
        id: "bab-el-mandeb",
        name: "Bab el-Mandeb",
        region: "Red Sea / Horn of Africa",
        baseline: RiskLevel::High,
        keywords: &["bab el-mandeb", "bab-el-mandeb", "houthi", "red sea"],
    },
    ChokepointInfo {
        id: "suez",
        name: "Suez Canal",
        region: "Egypt / Mediterranean",
        baseline: RiskLevel::Elevated,
        keywords: &["suez", "suez canal"],
    },
    ChokepointInfo {
        id: "malacca",
        name: "Strait of Malacca",
        region: "Southeast Asia",
        baseline: RiskLevel::Moderate,
        keywords: &["malacca", "strait of malacca"],
    },
    ChokepointInfo {
        id: "panama",
        name: "Panama Canal",
        region: "Central America",
        baseline: RiskLevel::Moderate,
        keywords: &["panama canal"],
    },
    ChokepointInfo {
        id: "taiwan-strait",
        name: "Taiwan Strait",
        region: "East Asia",
        baseline: RiskLevel::High,
        keywords: &["taiwan strait", "taiwan"],
    },
    ChokepointInfo {
        id: "bosphorus",
        name: "Bosphorus Strait",
        region: "Black Sea / Turkey",
        baseline: RiskLevel::Elevated,
        keywords: &["bosphorus", "bosporus", "black sea grain"],
    },
];

/// Compact normalized intelligence item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntelItem {
    /// Headline or article title.
    pub title: String,
    /// Canonical article URL.
    pub url: String,
    /// Source registry ID (e.g. `"gdelt"`, `"bbc-world"`).
    pub source: String,
    /// Publication timestamp string when provided upstream.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
    /// ISO-like domain or publisher hostname when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Country name or code when provided by the feed (e.g. GDELT `sourcecountry`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// Two-letter or upstream language tag when provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Brief snippet/summary trimmed for minimal token burn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Detected strategic chokepoint IDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chokepoints: Vec<String>,
    /// Lightweight keyword-derived risk level.
    #[serde(default, skip_serializing_if = "is_low_risk")]
    pub risk: RiskLevel,
}

fn is_low_risk(level: &RiskLevel) -> bool {
    *level == RiskLevel::Low
}

/// Aggregated trend-radar topic ranked across fetched items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrendTopic {
    /// Normalized topic token or keyword.
    pub topic: String,
    /// Number of distinct items mentioning this topic.
    pub mentions: usize,
    /// Number of distinct sources covering this topic.
    pub source_count: usize,
    /// Weighted score (`mentions + source_count * 2 + risk_bonus`).
    pub score: usize,
    /// Highest risk level observed among matching items.
    #[serde(default, skip_serializing_if = "is_low_risk")]
    pub max_risk: RiskLevel,
}

/// Non-fatal per-source diagnostic included in an [`IntelReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntelDiagnostic {
    /// Source registry ID.
    pub source: String,
    /// Compact error or status reason.
    pub error: String,
}

/// Query parameters for [`fetch_intel_brief`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntelQuery {
    /// Search query passed to GDELT and used to filter RSS/Atom feeds.
    pub query: String,
    /// Optional category filter for RSS/Atom sources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<IntelCategory>,
    /// Optional GDELT timespan expression (e.g. `"24h"`, `"7d"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timespan: Option<String>,
    /// Maximum items to include after deduplication.
    pub limit: usize,
    /// Include GDELT Doc 2.0 JSON query when true.
    pub include_gdelt: bool,
    /// Maximum number of RSS/Atom registry feeds to poll alongside GDELT.
    pub max_feeds: usize,
}

impl IntelQuery {
    /// Constructs a compact default query.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            category: None,
            timespan: Some("24h".to_string()),
            limit: DEFAULT_MAX_ITEMS,
            include_gdelt: true,
            max_feeds: 3,
        }
    }
}

/// Compact structured output returned by [`fetch_intel_brief`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntelReport {
    /// Original trimmed query string.
    pub query: String,
    /// Number of deduplicated items returned.
    pub count: usize,
    /// Deduplicated, risk-tagged intelligence items.
    pub items: Vec<IntelItem>,
    /// Top ranked cross-source trend topics.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trends: Vec<TrendTopic>,
    /// Non-fatal errors from individual sources.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<IntelDiagnostic>,
}

/// Returns all registered zero-key news intelligence sources.
#[must_use]
pub const fn list_sources() -> &'static [IntelSourceEntry] {
    INTEL_SOURCE_REGISTRY
}

/// Returns registered sources matching the requested [`IntelCategory`].
#[must_use]
pub fn sources_by_category(category: IntelCategory) -> Vec<&'static IntelSourceEntry> {
    INTEL_SOURCE_REGISTRY
        .iter()
        .filter(|entry| entry.category == category)
        .collect()
}

/// Builds a GDELT Doc 2.0 zero-key JSON API URL.
#[must_use]
pub fn build_gdelt_doc_url(query: &str, max_records: usize, timespan: Option<&str>) -> String {
    let encoded_q = utf8_percent_encode(query.trim(), QUERY_ENCODE_SET);
    let capped = max_records.clamp(1, MAX_GDELT_RECORDS);
    let mut url = format!(
        "{GDELT_DOC_API_URL}?query={encoded_q}&mode=artlist&format=json&maxrecords={capped}"
    );
    if let Some(ts) = timespan.map(str::trim).filter(|s| !s.is_empty()) {
        let encoded_ts = utf8_percent_encode(ts, QUERY_ENCODE_SET);
        url.push_str("&timespan=");
        url.push_str(&encoded_ts.to_string());
    }
    url
}

/// Parses a GDELT Doc 2.0 `artlist` JSON payload into normalized [`IntelItem`]s.
pub fn parse_gdelt_doc_json(body: &str) -> IntelResult<Vec<IntelItem>> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|err| IntelError::Parse {
            source_id: "gdelt".to_string(),
            message: err.to_string(),
        })?;
    let Some(articles) = value.get("articles").and_then(serde_json::Value::as_array) else {
        return Ok(Vec::new());
    };

    let mut items = Vec::with_capacity(articles.len());
    for art in articles {
        let Some(title) = art
            .get("title")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(url) = art
            .get("url")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let domain = clean_opt_str(art.get("domain").and_then(serde_json::Value::as_str));
        let country = clean_opt_str(art.get("sourcecountry").and_then(serde_json::Value::as_str));
        let language = clean_opt_str(art.get("language").and_then(serde_json::Value::as_str));
        let published_at = clean_opt_str(art.get("seendate").and_then(serde_json::Value::as_str));

        let mut item = IntelItem {
            title: title.to_string(),
            url: url.to_string(),
            source: "gdelt".to_string(),
            published_at,
            domain,
            country,
            language,
            summary: None,
            chokepoints: Vec::new(),
            risk: RiskLevel::Low,
        };
        enrich_item(&mut item);
        items.push(item);
    }
    Ok(items)
}

/// Parses an RSS 2.0 or Atom 1.0 XML feed into normalized [`IntelItem`]s without heavy XML deps.
#[must_use]
pub fn parse_feed_xml(xml: &str, source_id: &str) -> Vec<IntelItem> {
    let mut items = Vec::new();
    for block in extract_blocks(xml, "item") {
        if let Some(item) = parse_rss_item(block, source_id) {
            items.push(item);
        }
    }
    if items.is_empty() {
        for block in extract_blocks(xml, "entry") {
            if let Some(item) = parse_atom_entry(block, source_id) {
                items.push(item);
            }
        }
    }
    items
}

fn parse_rss_item(block: &str, source_id: &str) -> Option<IntelItem> {
    let title = extract_tag_text(block, "title")?;
    let url = extract_tag_text(block, "link")?;
    let published_at = extract_tag_text(block, "pubDate");
    let summary = extract_tag_text(block, "description").map(|s| truncate_chars(&s, 220));
    let domain = host_from_url(&url);
    let mut item = IntelItem {
        title,
        url,
        source: source_id.to_string(),
        published_at,
        domain,
        country: None,
        language: None,
        summary,
        chokepoints: Vec::new(),
        risk: RiskLevel::Low,
    };
    enrich_item(&mut item);
    Some(item)
}

fn parse_atom_entry(block: &str, source_id: &str) -> Option<IntelItem> {
    let title = extract_tag_text(block, "title")?;
    let url = extract_atom_link(block).or_else(|| extract_tag_text(block, "link"))?;
    let published_at =
        extract_tag_text(block, "updated").or_else(|| extract_tag_text(block, "published"));
    let summary = extract_tag_text(block, "summary")
        .or_else(|| extract_tag_text(block, "content"))
        .map(|s| truncate_chars(&s, 220));
    let domain = host_from_url(&url);
    let mut item = IntelItem {
        title,
        url,
        source: source_id.to_string(),
        published_at,
        domain,
        country: None,
        language: None,
        summary,
        chokepoints: Vec::new(),
        risk: RiskLevel::Low,
    };
    enrich_item(&mut item);
    Some(item)
}

/// Detects strategic chokepoint IDs referenced in text.
#[must_use]
pub fn detect_chokepoints(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    CHOKEPOINT_REGISTRY
        .iter()
        .filter(|cp| cp.keywords.iter().any(|kw| lower.contains(kw)))
        .map(|cp| cp.id.to_string())
        .collect()
}

/// Classifies risk level from headline/summary keywords.
#[must_use]
pub fn classify_risk(text: &str) -> RiskLevel {
    let lower = text.to_ascii_lowercase();
    const CRITICAL: &[&str] = &[
        "nuclear strike",
        "blockade",
        "war declared",
        "catastrophic",
        "zero-day worm",
    ];
    const HIGH: &[&str] = &[
        "missile",
        "airstrike",
        "sanctions",
        "ransomware",
        "explosion",
        "martial law",
        "embargo",
        "seized",
        "attack",
    ];
    const ELEVATED: &[&str] = &[
        "outage",
        "disruption",
        "breach",
        "vulnerability",
        "closure",
        "strike",
        "escalation",
        "tariff",
    ];
    const MODERATE: &[&str] = &[
        "delay",
        "warning",
        "advisory",
        "volatility",
        "probe",
        "shortage",
        "surge",
    ];

    if CRITICAL.iter().any(|kw| lower.contains(kw)) {
        RiskLevel::Critical
    } else if HIGH.iter().any(|kw| lower.contains(kw)) {
        RiskLevel::High
    } else if ELEVATED.iter().any(|kw| lower.contains(kw)) {
        RiskLevel::Elevated
    } else if MODERATE.iter().any(|kw| lower.contains(kw)) {
        RiskLevel::Moderate
    } else {
        RiskLevel::Low
    }
}

fn enrich_item(item: &mut IntelItem) {
    let combined = match &item.summary {
        Some(summary) => format!("{} {}", item.title, summary),
        None => item.title.clone(),
    };
    item.chokepoints = detect_chokepoints(&combined);
    item.risk = classify_risk(&combined);
}

/// Normalizes a URL for deduplication (lowercases scheme/host, strips tracking params and trailing slash).
#[must_use]
pub fn normalize_url_key(raw: &str) -> String {
    let trimmed = raw.trim();
    let Ok(mut parsed) = Url::parse(trimmed) else {
        return trimmed.to_ascii_lowercase();
    };
    parsed.set_fragment(None);
    let kept_query: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            let lk = k.to_ascii_lowercase();
            !(lk.starts_with("utm_") || lk == "fbclid" || lk == "gclid" || lk == "ref")
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if kept_query.is_empty() {
        parsed.set_query(None);
    } else {
        let mut ser = parsed.query_pairs_mut();
        ser.clear();
        for (k, v) in kept_query {
            ser.append_pair(&k, &v);
        }
    }
    let mut s = parsed.to_string();
    if s.ends_with('/') {
        s.pop();
    }
    s.to_ascii_lowercase()
}

/// Normalizes a title into an alphanumeric fingerprint for near-exact deduplication.
#[must_use]
pub fn normalize_title_key(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut prev_space = true;
    for ch in title.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

/// Deduplicates items by normalized URL and title fingerprint, preserving first occurrence order.
#[must_use]
pub fn dedupe_items(items: Vec<IntelItem>) -> Vec<IntelItem> {
    let mut seen_urls = HashSet::new();
    let mut seen_titles = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let url_key = normalize_url_key(&item.url);
        let title_key = normalize_title_key(&item.title);
        if (!url_key.is_empty() && !seen_urls.insert(url_key))
            || (!title_key.is_empty() && !seen_titles.insert(title_key))
        {
            continue;
        }
        out.push(item);
    }
    out
}

/// Aggregates cross-source trending topics from intelligence items.
#[must_use]
pub fn aggregate_trends(items: &[IntelItem], max_topics: usize) -> Vec<TrendTopic> {
    const STOPWORDS: &[&str] = &[
        "about", "after", "again", "against", "being", "below", "between", "could", "first",
        "found", "from", "have", "into", "more", "most", "news", "over", "report", "reports",
        "says", "should", "some", "still", "than", "that", "their", "them", "then", "there",
        "these", "they", "this", "through", "under", "until", "very", "what", "when", "where",
        "which", "while", "with", "would", "your",
    ];

    struct Accum {
        mentions: usize,
        sources: HashSet<String>,
        max_risk: RiskLevel,
    }

    let mut map: BTreeMap<String, Accum> = BTreeMap::new();
    for item in items {
        let mut item_tokens = HashSet::new();
        for tok in normalize_title_key(&item.title).split_whitespace() {
            if tok.len() >= 4 && !STOPWORDS.contains(&tok) {
                item_tokens.insert(tok.to_string());
            }
        }
        for cp in &item.chokepoints {
            item_tokens.insert(cp.clone());
        }
        for token in item_tokens {
            let entry = map.entry(token).or_insert_with(|| Accum {
                mentions: 0,
                sources: HashSet::new(),
                max_risk: RiskLevel::Low,
            });
            entry.mentions += 1;
            entry.sources.insert(item.source.clone());
            if item.risk > entry.max_risk {
                entry.max_risk = item.risk;
            }
        }
    }

    let mut topics: Vec<TrendTopic> = map
        .into_iter()
        .map(|(topic, acc)| {
            let source_count = acc.sources.len();
            let risk_bonus = match acc.max_risk {
                RiskLevel::Low => 0,
                RiskLevel::Moderate => 1,
                RiskLevel::Elevated => 2,
                RiskLevel::High => 3,
                RiskLevel::Critical => 5,
            };
            let score = acc.mentions + source_count * 2 + risk_bonus;
            TrendTopic {
                topic,
                mentions: acc.mentions,
                source_count,
                score,
                max_risk: acc.max_risk,
            }
        })
        .collect();

    topics.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.mentions.cmp(&a.mentions))
            .then_with(|| a.topic.cmp(&b.topic))
    });
    topics.truncate(max_topics);
    topics
}

/// Fetches and parses zero-key GDELT Doc 2.0 articles via the provided [`Fetcher`].
pub async fn fetch_gdelt_intel(
    fetcher: &Arc<dyn Fetcher>,
    query: &str,
    max_records: usize,
    timespan: Option<&str>,
) -> IntelResult<Vec<IntelItem>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(IntelError::InvalidQuery(
            "query must not be empty".to_string(),
        ));
    }
    let url = build_gdelt_doc_url(trimmed, max_records, timespan);
    let req = FetchRequest {
        url,
        max_bytes: MAX_FEED_BYTES,
        timeout_ms: FEED_TIMEOUT_MS,
        ..FetchRequest::default()
    };
    let resp = fetcher.fetch(req).await.map_err(|err| IntelError::Fetch {
        source_id: "gdelt".to_string(),
        message: err.to_string(),
    })?;
    let body = resp
        .text
        .unwrap_or_else(|| String::from_utf8_lossy(&resp.body).into_owned());
    parse_gdelt_doc_json(&body)
}

/// Runs a compact multi-source intelligence brief using GDELT and selected registry feeds.
pub async fn fetch_intel_brief(
    fetcher: &Arc<dyn Fetcher>,
    query: &IntelQuery,
) -> IntelResult<IntelReport> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(IntelError::InvalidQuery(
            "query must not be empty".to_string(),
        ));
    }

    let mut collected = Vec::new();
    let mut diagnostics = Vec::new();

    if query.include_gdelt {
        match fetch_gdelt_intel(fetcher, trimmed, query.limit, query.timespan.as_deref()).await {
            Ok(items) => collected.extend(items),
            Err(err) => diagnostics.push(IntelDiagnostic {
                source: "gdelt".to_string(),
                error: err.to_string(),
            }),
        }
    }

    let q_lower = trimmed.to_ascii_lowercase();
    let rss_sources: Vec<&IntelSourceEntry> = INTEL_SOURCE_REGISTRY
        .iter()
        .filter(|src| matches!(src.format, FeedFormat::Rss | FeedFormat::Atom))
        .filter(|src| query.category.is_none_or(|cat| src.category == cat))
        .take(query.max_feeds)
        .collect();

    for src in rss_sources {
        let req = FetchRequest {
            url: src.url.to_string(),
            max_bytes: MAX_FEED_BYTES,
            timeout_ms: FEED_TIMEOUT_MS,
            ..FetchRequest::default()
        };
        match fetcher.fetch(req).await {
            Ok(resp) => {
                let body = resp
                    .text
                    .unwrap_or_else(|| String::from_utf8_lossy(&resp.body).into_owned());
                let parsed = parse_feed_xml(&body, src.id);
                let matched = parsed.into_iter().filter(|item| {
                    q_lower == "*"
                        || item.title.to_ascii_lowercase().contains(&q_lower)
                        || item
                            .summary
                            .as_deref()
                            .is_some_and(|s| s.to_ascii_lowercase().contains(&q_lower))
                });
                collected.extend(matched);
            }
            Err(err) => diagnostics.push(IntelDiagnostic {
                source: src.id.to_string(),
                error: err.to_string(),
            }),
        }
    }

    let mut items = dedupe_items(collected);
    items.truncate(query.limit);
    let trends = aggregate_trends(&items, 10);
    let count = items.len();

    Ok(IntelReport {
        query: trimmed.to_string(),
        count,
        items,
        trends,
        diagnostics,
    })
}

fn clean_opt_str(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn host_from_url(raw: &str) -> Option<String> {
    Url::parse(raw)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
}

fn extract_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut blocks = Vec::new();
    let mut rest = xml;
    while let Some(start_idx) = rest.find(&open) {
        let after_open = &rest[start_idx + open.len()..];
        let Some(gt_rel) = after_open.find('>') else {
            break;
        };
        let body_start = start_idx + open.len() + gt_rel + 1;
        let Some(end_rel) = rest[body_start..].find(&close) else {
            break;
        };
        let body_end = body_start + end_rel;
        blocks.push(&rest[body_start..body_end]);
        rest = &rest[body_end + close.len()..];
    }
    blocks
}

fn extract_tag_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start_idx = block.find(&open)?;
    let after_open = &block[start_idx + open.len()..];
    let gt_rel = after_open.find('>')?;
    let body_start = start_idx + open.len() + gt_rel + 1;
    let end_rel = block[body_start..].find(&close)?;
    let raw = &block[body_start..body_start + end_rel];
    let stripped = strip_cdata_and_tags(raw);
    let decoded = decode_xml_entities(&stripped);
    let trimmed = decoded.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn extract_atom_link(block: &str) -> Option<String> {
    let mut rest = block;
    while let Some(start_idx) = rest.find("<link") {
        let after = &rest[start_idx..];
        let end_idx = after.find('>')?;
        let tag_slice = &after[..end_idx];
        if let Some(href_pos) = tag_slice.find("href=\"") {
            let val_start = href_pos + 6;
            if let Some(val_end) = tag_slice[val_start..].find('"') {
                let href = tag_slice[val_start..val_start + val_end].trim();
                if !href.is_empty() {
                    return Some(decode_xml_entities(href));
                }
            }
        }
        rest = &after[end_idx + 1..];
    }
    None
}

fn strip_cdata_and_tags(raw: &str) -> String {
    let without_cdata = raw
        .trim()
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw);
    let mut out = String::with_capacity(without_cdata.len());
    let mut in_tag = false;
    for ch in without_cdata.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn decode_xml_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        let mut s: String = input.chars().take(max_chars).collect();
        s.push('…');
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::error::{BeastError, Result as CoreResult};
    use bs_core::traits::FetchResponse;
    use bytes::Bytes;

    struct MockFetcher {
        routes: Vec<(
            &'static str,
            std::result::Result<&'static str, &'static str>,
        )>,
    }

    impl MockFetcher {
        fn new(
            routes: Vec<(
                &'static str,
                std::result::Result<&'static str, &'static str>,
            )>,
        ) -> Self {
            Self { routes }
        }
    }

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn fetch(&self, req: FetchRequest) -> CoreResult<FetchResponse> {
            for (needle, body) in &self.routes {
                if req.url.contains(needle) {
                    return match body {
                        Ok(text) => Ok(FetchResponse {
                            url: req.url.clone(),
                            status: 200,
                            headers: Vec::new(),
                            body: Bytes::from_static(text.as_bytes()),
                            content_type: "text/plain".to_string(),
                            charset: Some("utf-8".to_string()),
                            title: None,
                            text: None,
                            elapsed_ms: 1,
                        }),
                        Err(msg) => Err(BeastError::Transport((*msg).to_string())),
                    };
                }
            }
            Err(BeastError::Transport(format!(
                "no mock route for {}",
                req.url
            )))
        }
    }

    #[test]
    fn builds_gdelt_doc_url_with_clamping_and_timespan() {
        let url = build_gdelt_doc_url("red sea shipping", 500, Some("24h"));
        assert!(url.starts_with(GDELT_DOC_API_URL));
        assert!(url.contains("query=red%20sea%20shipping"));
        assert!(url.contains("maxrecords=100"));
        assert!(url.contains("timespan=24h"));
    }

    #[test]
    fn parses_gdelt_json_fixture_and_skips_incomplete_articles() {
        let fixture = r#"{
            "articles": [
                {
                    "title": "Houthi missile disruption in Red Sea",
                    "url": "https://example.com/a?utm_source=feed",
                    "domain": "example.com",
                    "sourcecountry": "UK",
                    "language": "English",
                    "seendate": "20261224T120000Z"
                },
                {
                    "title": "",
                    "url": "https://example.com/missing-title"
                },
                {
                    "title": "Missing URL article"
                }
            ]
        }"#;
        let items = parse_gdelt_doc_json(fixture).expect("valid gdelt fixture");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source, "gdelt");
        assert_eq!(items[0].chokepoints, vec!["bab-el-mandeb"]);
        assert_eq!(items[0].risk, RiskLevel::High);
    }

    #[test]
    fn handles_empty_and_malformed_gdelt_json() {
        assert!(parse_gdelt_doc_json("").expect("empty").is_empty());
        assert!(parse_gdelt_doc_json("{}").expect("no articles").is_empty());
        assert!(parse_gdelt_doc_json("not json").is_err());
    }

    #[test]
    fn parses_rss_and_atom_fixtures() {
        let rss = r#"
        <rss><channel>
          <item>
            <title><![CDATA[Suez Canal delay &amp; tariff warning]]></title>
            <link>https://news.example.org/suez</link>
            <pubDate>Thu, 24 Dec 2026 10:00:00 GMT</pubDate>
            <description><![CDATA[<p>Shipping disruption reported.</p>]]></description>
          </item>
        </channel></rss>"#;
        let rss_items = parse_feed_xml(rss, "bbc-world");
        assert_eq!(rss_items.len(), 1);
        assert_eq!(rss_items[0].title, "Suez Canal delay & tariff warning");
        assert_eq!(
            rss_items[0].summary.as_deref(),
            Some("Shipping disruption reported.")
        );
        assert_eq!(rss_items[0].chokepoints, vec!["suez"]);
        assert_eq!(rss_items[0].risk, RiskLevel::Elevated);

        let atom = r#"
        <feed>
          <entry>
            <title>Taiwan Strait advisory</title>
            <link rel="alternate" href="https://atom.example.org/taiwan?ref=atom"/>
            <updated>2026-12-24T11:00:00Z</updated>
            <summary>Maritime warning issued.</summary>
          </entry>
        </feed>"#;
        let atom_items = parse_feed_xml(atom, "aljazeera");
        assert_eq!(atom_items.len(), 1);
        assert_eq!(
            atom_items[0].url,
            "https://atom.example.org/taiwan?ref=atom"
        );
        assert_eq!(atom_items[0].chokepoints, vec!["taiwan-strait"]);
        assert_eq!(atom_items[0].risk, RiskLevel::Moderate);
    }

    #[test]
    fn deduplicates_by_normalized_url_and_title() {
        let items = vec![
            IntelItem {
                title: "Strait of Hormuz shipping warning!".to_string(),
                url: "https://Example.com/story/?utm_source=x&fbclid=1".to_string(),
                source: "gdelt".to_string(),
                published_at: None,
                domain: None,
                country: None,
                language: None,
                summary: None,
                chokepoints: vec!["hormuz".to_string()],
                risk: RiskLevel::Moderate,
            },
            IntelItem {
                title: "Different headline".to_string(),
                url: "https://example.com/story".to_string(),
                source: "bbc-world".to_string(),
                published_at: None,
                domain: None,
                country: None,
                language: None,
                summary: None,
                chokepoints: Vec::new(),
                risk: RiskLevel::Low,
            },
            IntelItem {
                title: "strait of hormuz shipping warning".to_string(),
                url: "https://other.example.com/copy".to_string(),
                source: "aljazeera".to_string(),
                published_at: None,
                domain: None,
                country: None,
                language: None,
                summary: None,
                chokepoints: vec!["hormuz".to_string()],
                risk: RiskLevel::Moderate,
            },
        ];
        let deduped = dedupe_items(items);
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].source, "gdelt");
    }

    #[test]
    fn aggregates_trends_and_ranks_multi_source_topics() {
        let items = vec![
            IntelItem {
                title: "Suez disruption hits energy flows".to_string(),
                url: "https://a.example/1".to_string(),
                source: "gdelt".to_string(),
                published_at: None,
                domain: None,
                country: None,
                language: None,
                summary: None,
                chokepoints: vec!["suez".to_string()],
                risk: RiskLevel::Elevated,
            },
            IntelItem {
                title: "Suez shipping disruption deepens".to_string(),
                url: "https://b.example/2".to_string(),
                source: "bbc-world".to_string(),
                published_at: None,
                domain: None,
                country: None,
                language: None,
                summary: None,
                chokepoints: vec!["suez".to_string()],
                risk: RiskLevel::High,
            },
        ];
        let trends = aggregate_trends(&items, 5);
        assert!(!trends.is_empty());
        assert!(trends[0].topic == "suez" || trends[0].topic == "disruption");
        assert_eq!(trends[0].source_count, 2);
        assert_eq!(trends[0].max_risk, RiskLevel::High);
    }

    #[test]
    fn source_registry_and_compact_json_omit_empty_fields() {
        assert!(list_sources().len() >= 6);
        assert!(!sources_by_category(IntelCategory::World).is_empty());
        let item = IntelItem {
            title: "Routine update".to_string(),
            url: "https://example.com/ok".to_string(),
            source: "gdelt".to_string(),
            published_at: None,
            domain: None,
            country: None,
            language: None,
            summary: None,
            chokepoints: Vec::new(),
            risk: RiskLevel::Low,
        };
        let json = serde_json::to_string(&item).expect("serialize item");
        assert!(!json.contains("published_at"));
        assert!(!json.contains("chokepoints"));
        assert!(!json.contains("risk"));
    }

    #[tokio::test]
    async fn fetch_intel_brief_merges_dedupes_and_records_diagnostics() {
        let gdelt = r#"{"articles":[{"title":"Suez outage alert","url":"https://example.com/suez?utm_medium=rss","domain":"example.com"}]}"#;
        let rss = r#"<rss><channel><item><title>Suez outage alert</title><link>https://example.com/suez</link><description>Duplicate from RSS</description></item></channel></rss>"#;
        let mock: Arc<dyn Fetcher> = Arc::new(MockFetcher::new(vec![
            ("api.gdeltproject.org", Ok(gdelt)),
            ("feeds.bbci.co.uk/news/world", Ok(rss)),
            ("aljazeera.com", Err("timeout")),
        ]));
        let query = IntelQuery {
            query: "Suez".to_string(),
            category: Some(IntelCategory::World),
            timespan: Some("24h".to_string()),
            limit: 10,
            include_gdelt: true,
            max_feeds: 2,
        };
        let report = fetch_intel_brief(&mock, &query).await.expect("brief");
        assert_eq!(report.count, 1);
        assert_eq!(report.items[0].chokepoints, vec!["suez"]);
        assert_eq!(report.diagnostics.len(), 1);
        assert_eq!(report.diagnostics[0].source, "aljazeera");
    }
}

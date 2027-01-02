#![forbid(unsafe_code)]
//! Ethical public-signal prospect discovery (`--mode b2b|b2c`).
//!
//! # Hard Safety Policy
//! This module discovers strictly **public company and community signals** from
//! zero-key public APIs and registries:
//! - Hacker News Algolia (`hn.algolia.com`)
//! - Reddit public search (`reddit.com/search.json`)
//! - Dev.to public articles (`dev.to/api/articles`)
//! - Stack Exchange public Q&A (`api.stackexchange.com`)
//! - Public ATS job boards (Greenhouse, Lever, Ashby)
//! - OpenStreetMap Overpass business listings (`overpass-api.de`)
//! - SEC EDGAR EFTS public corporate filings (`efts.sec.gov`)
//! - GLEIF Legal Entity Identifier registry (`api.gleif.org`)
//! - Apple App Store public customer review feeds (`itunes.apple.com`)
//!
//! **Strictly forbidden (never implemented, actively filtered):**
//! - ZERO personal email scraping or harvesting (incidental email strings are redacted).
//! - ZERO SMTP probing or mailbox verification.
//! - ZERO LinkedIn or auth-wall scraping.
//! - ZERO CAPTCHA / Turnstile / anti-bot bypasses.

use std::collections::HashMap;
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Instant;

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult};
use crate::util::{
    api_get, canonicalize_url, decode_html_entities, elapsed_ms, encode_param, error_to_diagnostic,
    fetch_json, truncate_chars,
};

/// Overlay name passed to [`bs_core::overlay::load_overlay_dir`].
pub const LEADS_OVERLAY_NAME: &str = "leads";

/// TOML/JSON collection key inside the `"leads"` overlay.
pub const LEADS_OVERLAY_COLLECTION: &str = "leads";

/// Explicit safety policy emitted with every [`ProspectsReport`].
pub const SAFETY_POLICY: &str = "public_company_and_community_signals_only; no_personal_email_scraping; no_smtp_probing; no_linkedin_or_auth_wall_scraping; no_captcha_bypass";

/// Public Hacker News Algolia search endpoint.
pub const HN_ALGOLIA_SEARCH_URL: &str = "https://hn.algolia.com/api/v1/search";

/// Public Reddit search endpoint.
pub const REDDIT_SEARCH_URL: &str = "https://www.reddit.com/search.json";

/// Public Dev.to articles endpoint.
pub const DEVTO_ARTICLES_URL: &str = "https://dev.to/api/articles";

/// Public Stack Exchange search endpoint.
pub const STACKEXCHANGE_SEARCH_URL: &str = "https://api.stackexchange.com/2.3/search/advanced";

/// Public SEC EDGAR Full-Text Search endpoint.
pub const SEC_EDGAR_EFTS_URL: &str = "https://efts.sec.gov/LATEST/search-index";

/// Contactable `User-Agent` required by SEC EDGAR fair-access policy.
pub const SEC_EDGAR_USER_AGENT: &str =
    "BeastSearch/0.2 (https://github.com/priaansh-gupta/beast-search)";

/// Public GLEIF Legal Entity Identifier API endpoint.
pub const GLEIF_API_URL: &str = "https://api.gleif.org/api/v1/lei-records";

/// Public OpenStreetMap Overpass interpreter endpoint.
pub const OSM_OVERPASS_URL: &str = "https://overpass-api.de/api/interpreter";

/// Public Apple iTunes customer reviews RSS/JSON base URL.
pub const ITUNES_REVIEWS_RSS_BASE: &str = "https://itunes.apple.com";

/// Blocked hostnames/substrings representing auth-walls or email harvesting targets.
const BLOCKED_URL_NEEDLES: &[&str] = &[
    "linkedin.com",
    "lnkd.in",
    "smtp://",
    "smtps://",
    "mailto:",
    "apollo.io",
    "zoominfo.com",
    "hunter.io",
    "rocketreach.co",
    "lusha.com",
];

const DEFAULT_PROSPECTS_LIMIT: usize = 25;
const MAX_PROSPECTS_LIMIT: usize = 100;

/// Target audience mode for ethical prospect signal discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProspectMode {
    /// Business-to-business company & technical community signals.
    B2b,
    /// Business-to-consumer public community, review & local business signals.
    B2c,
}

impl ProspectMode {
    /// Canonical lowercase string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::B2b => "b2b",
            Self::B2c => "b2c",
        }
    }
}

impl FromStr for ProspectMode {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "b2b" | "business" | "enterprise" => Ok(Self::B2b),
            "b2c" | "consumer" => Ok(Self::B2c),
            other => Err(SocialError::InvalidInput(format!(
                "unknown prospect mode '{other}' (expected b2b|b2c)"
            ))),
        }
    }
}

/// Public zero-key signal source supported by [`discover_prospects`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProspectSource {
    /// Hacker News public stories & Show/Ask HN discussions.
    HackerNews,
    /// Reddit public discussions & recommendation threads.
    Reddit,
    /// Dev.to public technical articles.
    DevTo,
    /// Stack Exchange public Q&A threads.
    StackExchange,
    /// Public ATS job board postings (Greenhouse, Lever, Ashby).
    AtsJobs,
    /// OpenStreetMap Overpass public business POIs.
    OsmBusiness,
    /// SEC EDGAR EFTS public corporate filings.
    SecEdgar,
    /// GLEIF Legal Entity Identifier public corporate registry.
    Gleif,
    /// Apple App Store public customer review feeds.
    AppStoreReviews,
}

impl ProspectSource {
    /// Returns all supported public signal sources.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::HackerNews,
            Self::Reddit,
            Self::DevTo,
            Self::StackExchange,
            Self::AtsJobs,
            Self::OsmBusiness,
            Self::SecEdgar,
            Self::Gleif,
            Self::AppStoreReviews,
        ]
    }

    /// Returns the default public signal sources for a given [`ProspectMode`].
    #[must_use]
    pub fn for_mode(mode: ProspectMode) -> Vec<Self> {
        match mode {
            ProspectMode::B2b => vec![
                Self::HackerNews,
                Self::Reddit,
                Self::DevTo,
                Self::StackExchange,
                Self::AtsJobs,
                Self::SecEdgar,
                Self::Gleif,
                Self::OsmBusiness,
            ],
            ProspectMode::B2c => vec![
                Self::HackerNews,
                Self::Reddit,
                Self::OsmBusiness,
                Self::AppStoreReviews,
            ],
        }
    }

    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HackerNews => "hacker_news",
            Self::Reddit => "reddit",
            Self::DevTo => "dev_to",
            Self::StackExchange => "stack_exchange",
            Self::AtsJobs => "ats_jobs",
            Self::OsmBusiness => "osm_business",
            Self::SecEdgar => "sec_edgar",
            Self::Gleif => "gleif",
            Self::AppStoreReviews => "app_store_reviews",
        }
    }

    /// Returns `true` for every modeled source: strictly public company or community data.
    #[must_use]
    pub const fn is_public_company_or_community(self) -> bool {
        matches!(
            self,
            Self::HackerNews
                | Self::Reddit
                | Self::DevTo
                | Self::StackExchange
                | Self::AtsJobs
                | Self::OsmBusiness
                | Self::SecEdgar
                | Self::Gleif
                | Self::AppStoreReviews
        )
    }

    /// Scope label distinguishing public company records vs public community discussions.
    #[must_use]
    pub const fn signal_scope(self) -> &'static str {
        match self {
            Self::AtsJobs | Self::OsmBusiness | Self::SecEdgar | Self::Gleif => "public_company",
            Self::HackerNews
            | Self::Reddit
            | Self::DevTo
            | Self::StackExchange
            | Self::AppStoreReviews => "public_community",
        }
    }
}

impl FromStr for ProspectSource {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "hacker_news" | "hn" => Ok(Self::HackerNews),
            "reddit" => Ok(Self::Reddit),
            "dev_to" | "devto" => Ok(Self::DevTo),
            "stack_exchange" | "stackexchange" | "so" => Ok(Self::StackExchange),
            "ats_jobs" | "ats" | "jobs" => Ok(Self::AtsJobs),
            "osm_business" | "osm" => Ok(Self::OsmBusiness),
            "sec_edgar" | "sec" | "edgar" => Ok(Self::SecEdgar),
            "gleif" | "lei" => Ok(Self::Gleif),
            "app_store_reviews" | "appstore" | "reviews" => Ok(Self::AppStoreReviews),
            other => Err(SocialError::InvalidInput(format!(
                "unknown prospect source '{other}'"
            ))),
        }
    }
}

/// Overlay entry schema matching `sources/leads.toml` (`[[leads]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadOverlayEntry {
    /// Stable unique identifier.
    pub id: String,
    /// Human-readable source name.
    pub name: String,
    /// Public HTTP(S) endpoint URL.
    pub url: String,
    /// Applicability mode (`"b2b"`, `"b2c"`, or `"both"`).
    #[serde(default = "default_both")]
    pub mode: String,
    /// Source identifier matching [`ProspectSource::as_str`].
    #[serde(alias = "kind")]
    pub source: String,
    /// Scope classification (`"public_company"` or `"public_community"`).
    #[serde(default = "default_public_company")]
    pub signal_scope: String,
    /// Always `false` for zero-key public lead sources.
    #[serde(default)]
    pub requires_api_key: bool,
    /// Whether this overlay entry is enabled.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Optional notes describing the public signal.
    #[serde(default)]
    pub notes: Option<String>,
}

fn default_both() -> String {
    "both".to_string()
}

fn default_public_company() -> String {
    "public_company".to_string()
}

const fn default_true() -> bool {
    true
}

impl OverlayEntry for LeadOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        vec![self.url.as_str()]
    }
}

/// Normalized public company or community signal returned by [`discover_prospects`].
///
/// Intentionally contains **no** personal email, phone, or private individual contact fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProspectSignal {
    /// Public company, project, app, or community name.
    pub entity_name: String,
    /// Concise title of the public signal (story, job posting, filing, review, POI).
    pub signal_title: String,
    /// Public URL evidencing the signal.
    pub evidence_url: String,
    /// Signal source that produced this record.
    pub source: ProspectSource,
    /// Discovery mode (`b2b` or `b2c`).
    pub mode: ProspectMode,
    /// Sanitized public snippet (any incidental email strings are redacted).
    pub summary: String,
    /// Public organization domain if explicitly listed in the public record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization_domain: Option<String>,
    /// Signal scope label (`"public_company"` or `"public_community"`).
    pub signal_scope: String,
    /// Heuristic confidence score in `[0.0, 1.0]`.
    pub confidence: f32,
    /// ISO-8601 date or timestamp stamped when fetched.
    pub last_checked: String,
}

/// Query parameters for [`discover_prospects`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProspectsQuery {
    /// Keyword, category, industry, or product topic.
    pub query: String,
    /// Target mode (`b2b` or `b2c`).
    pub mode: ProspectMode,
    /// Enabled signal sources (defaults to [`ProspectSource::for_mode`]).
    #[serde(default)]
    pub sources: Vec<ProspectSource>,
    /// Optional public ATS board slugs (e.g. `"stripe"`, `"openai"`).
    #[serde(default)]
    pub ats_slugs: Vec<String>,
    /// Optional Apple App Store numeric app ID for B2C review signals.
    #[serde(default)]
    pub app_id: Option<String>,
    /// Country code for Apple App Store public reviews (defaults to `"us"`).
    #[serde(default = "default_country")]
    pub country: String,
    /// Maximum deduplicated signals returned (clamped 1..=100).
    #[serde(default = "default_prospects_limit")]
    pub limit: usize,
    /// Optional ISO-8601 timestamp stamped into `last_checked`.
    #[serde(default)]
    pub last_checked: String,
}

fn default_country() -> String {
    "us".to_string()
}

const fn default_prospects_limit() -> usize {
    DEFAULT_PROSPECTS_LIMIT
}

impl ProspectsQuery {
    /// Creates a new prospect signal query with default sources for `mode`.
    #[must_use]
    pub fn new(query: impl Into<String>, mode: ProspectMode) -> Self {
        Self {
            query: query.into(),
            mode,
            sources: ProspectSource::for_mode(mode),
            ats_slugs: Vec::new(),
            app_id: None,
            country: default_country(),
            limit: DEFAULT_PROSPECTS_LIMIT,
            last_checked: String::new(),
        }
    }
}

/// Report envelope returned by [`discover_prospects`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProspectsReport {
    /// Normalized query string.
    pub query: String,
    /// Mode used (`b2b` or `b2c`).
    pub mode: ProspectMode,
    /// Explicit safety policy governing this report.
    pub safety_policy: String,
    /// Deduplicated public company and community signals.
    pub signals: Vec<ProspectSignal>,
    /// Non-fatal warnings from partial source failures.
    pub warnings: Vec<PlatformDiagnostic>,
    /// Total elapsed wall-clock milliseconds.
    pub elapsed_ms: u64,
}

/// Built-in default lead overlay entries mirroring `sources/leads.toml`.
#[must_use]
pub fn default_lead_overlay_entries() -> Vec<LeadOverlayEntry> {
    vec![
        LeadOverlayEntry {
            id: "hn_algolia".to_string(),
            name: "Hacker News Algolia Search".to_string(),
            url: HN_ALGOLIA_SEARCH_URL.to_string(),
            mode: "both".to_string(),
            source: "hacker_news".to_string(),
            signal_scope: "public_community".to_string(),
            requires_api_key: false,
            enabled: true,
            notes: Some("Public HN stories and discussions.".to_string()),
        },
        LeadOverlayEntry {
            id: "reddit_public".to_string(),
            name: "Reddit Public JSON Search".to_string(),
            url: REDDIT_SEARCH_URL.to_string(),
            mode: "both".to_string(),
            source: "reddit".to_string(),
            signal_scope: "public_community".to_string(),
            requires_api_key: false,
            enabled: true,
            notes: Some("Public subreddit discussions.".to_string()),
        },
        LeadOverlayEntry {
            id: "devto_articles".to_string(),
            name: "Dev.to Public Articles API".to_string(),
            url: DEVTO_ARTICLES_URL.to_string(),
            mode: "b2b".to_string(),
            source: "dev_to".to_string(),
            signal_scope: "public_community".to_string(),
            requires_api_key: false,
            enabled: true,
            notes: Some("Public technical articles.".to_string()),
        },
        LeadOverlayEntry {
            id: "stackexchange_search".to_string(),
            name: "Stack Exchange Public Search".to_string(),
            url: STACKEXCHANGE_SEARCH_URL.to_string(),
            mode: "b2b".to_string(),
            source: "stack_exchange".to_string(),
            signal_scope: "public_community".to_string(),
            requires_api_key: false,
            enabled: true,
            notes: Some("Public Q&A threads.".to_string()),
        },
        LeadOverlayEntry {
            id: "osm_overpass".to_string(),
            name: "OpenStreetMap Overpass Businesses".to_string(),
            url: OSM_OVERPASS_URL.to_string(),
            mode: "both".to_string(),
            source: "osm_business".to_string(),
            signal_scope: "public_company".to_string(),
            requires_api_key: false,
            enabled: true,
            notes: Some("Public OSM business POIs.".to_string()),
        },
        LeadOverlayEntry {
            id: "sec_edgar_efts".to_string(),
            name: "SEC EDGAR Full-Text Search".to_string(),
            url: SEC_EDGAR_EFTS_URL.to_string(),
            mode: "b2b".to_string(),
            source: "sec_edgar".to_string(),
            signal_scope: "public_company".to_string(),
            requires_api_key: false,
            enabled: true,
            notes: Some("Public corporate filings.".to_string()),
        },
        LeadOverlayEntry {
            id: "gleif_lei".to_string(),
            name: "GLEIF Legal Entity Identifier API".to_string(),
            url: GLEIF_API_URL.to_string(),
            mode: "b2b".to_string(),
            source: "gleif".to_string(),
            signal_scope: "public_company".to_string(),
            requires_api_key: false,
            enabled: true,
            notes: Some("Public LEI entity registry.".to_string()),
        },
        LeadOverlayEntry {
            id: "appstore_reviews".to_string(),
            name: "Apple iTunes Public App Store Reviews".to_string(),
            url: "https://itunes.apple.com/us/rss/customerreviews".to_string(),
            mode: "b2c".to_string(),
            source: "app_store_reviews".to_string(),
            signal_scope: "public_community".to_string(),
            requires_api_key: false,
            enabled: true,
            notes: Some("Public consumer app reviews.".to_string()),
        },
    ]
}

/// Loads the `"leads"` overlay from the default resolved sources directory.
#[must_use]
pub fn load_leads_overlay() -> LoadedOverlay<LeadOverlayEntry> {
    load_leads_overlay_from(resolve_sources_dir().as_deref())
}

/// Loads the `"leads"` overlay from an explicit `sources_dir` (for deterministic tests).
#[must_use]
pub fn load_leads_overlay_from(sources_dir: Option<&Path>) -> LoadedOverlay<LeadOverlayEntry> {
    let dir = sources_dir.unwrap_or_else(|| Path::new(""));
    load_overlay_dir(
        dir,
        LEADS_OVERLAY_NAME,
        LEADS_OVERLAY_COLLECTION,
        default_lead_overlay_entries(),
    )
}

/// Returns `true` if `url` is a public HTTP(S) URL and does not target blocked
/// auth-walls (e.g. LinkedIn), `mailto:`, `smtp:`, or personal-email finder services.
#[must_use]
pub fn is_safe_public_signal_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return false;
    }
    !BLOCKED_URL_NEEDLES
        .iter()
        .any(|needle| lower.contains(needle))
}

/// Strips any incidental email-like tokens (`local@domain.tld`) from public text snippets
/// so prospect results never retain or surface personal email addresses.
#[must_use]
pub fn sanitize_public_text(text: &str) -> String {
    let mut out = Vec::new();
    for token in text.split_whitespace() {
        let stripped = token.trim_matches(|c: char| {
            matches!(
                c,
                ',' | '.' | ';' | ':' | '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\''
            )
        });
        let looks_like_email = stripped.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && !domain.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !local.contains(' ')
                && !domain.contains(' ')
        });
        if looks_like_email {
            out.push("[redacted]");
        } else {
            out.push(token);
        }
    }
    out.join(" ")
}

/// Builds a public Hacker News Algolia search URL.
#[must_use]
pub fn build_hn_signal_url(query: &str, limit: usize) -> String {
    let hits = limit.clamp(1, 50);
    format!(
        "{HN_ALGOLIA_SEARCH_URL}?query={}&tags=story&hitsPerPage={hits}",
        encode_param(query)
    )
}

/// Builds a public Reddit search URL.
#[must_use]
pub fn build_reddit_signal_url(query: &str, limit: usize) -> String {
    let hits = limit.clamp(1, 50);
    format!(
        "{REDDIT_SEARCH_URL}?q={}&sort=relevance&limit={hits}",
        encode_param(query)
    )
}

/// Builds a public Dev.to articles query URL.
#[must_use]
pub fn build_devto_signal_url(query: &str, limit: usize) -> String {
    let hits = limit.clamp(1, 30);
    let clean_tag: String = query
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if clean_tag.is_empty() {
        format!("{DEVTO_ARTICLES_URL}?per_page={hits}")
    } else {
        format!(
            "{DEVTO_ARTICLES_URL}?per_page={hits}&tag={}",
            encode_param(&clean_tag)
        )
    }
}

/// Builds a public Stack Exchange search URL.
#[must_use]
pub fn build_stackexchange_signal_url(query: &str, limit: usize) -> String {
    let hits = limit.clamp(1, 30);
    format!(
        "{STACKEXCHANGE_SEARCH_URL}?order=desc&sort=relevance&site=stackoverflow&pagesize={hits}&q={}",
        encode_param(query)
    )
}

/// Builds a public SEC EDGAR EFTS search URL for corporate filings.
#[must_use]
pub fn build_sec_edgar_signal_url(query: &str) -> String {
    format!(
        "{SEC_EDGAR_EFTS_URL}?q={}&forms=10-K,8-K,D",
        encode_param(query)
    )
}

/// Builds a public GLEIF Legal Entity Identifier search URL.
#[must_use]
pub fn build_gleif_signal_url(query: &str, limit: usize) -> String {
    let hits = limit.clamp(1, 25);
    format!(
        "{GLEIF_API_URL}?filter[fulltext]={}&page[size]={hits}",
        encode_param(query)
    )
}

/// Builds an Overpass QL query for public business POIs matching `query`.
#[must_use]
pub fn build_osm_overpass_ql(query: &str, limit: usize) -> String {
    let escaped = query.trim().replace('\\', "\\\\").replace('"', "\\\"");
    let hits = limit.clamp(1, 50);
    format!(r#"[out:json][timeout:15];node["name"~"{escaped}",i]["amenity"];out {hits};"#)
}

/// Builds a public Apple App Store customer review JSON feed URL.
#[must_use]
pub fn build_appstore_reviews_url(app_id: &str, country: &str) -> String {
    let id = app_id.trim();
    let cc = if country.trim().is_empty() {
        "us"
    } else {
        country.trim()
    };
    format!("{ITUNES_REVIEWS_RSS_BASE}/{cc}/rss/customerreviews/id={id}/sortBy=mostRecent/json")
}

/// Builds public ATS job board API URLs (Greenhouse & Lever) for a company board slug.
#[must_use]
pub fn build_ats_board_urls(slug: &str) -> Vec<(String, String)> {
    let clean = encode_param(slug.trim());
    vec![
        (
            "greenhouse".to_string(),
            format!("https://boards-api.greenhouse.io/v1/boards/{clean}/jobs"),
        ),
        (
            "lever".to_string(),
            format!("https://api.lever.co/v0/postings/{clean}?mode=json"),
        ),
    ]
}

/// Parses public Hacker News Algolia JSON into [`ProspectSignal`] items.
#[must_use]
pub fn parse_hn_signals(
    body: &Value,
    mode: ProspectMode,
    last_checked: &str,
) -> Vec<ProspectSignal> {
    let Some(hits) = body.get("hits").and_then(Value::as_array) else {
        return Vec::new();
    };
    hits.iter()
        .filter_map(|hit| {
            let title = hit.get("title").and_then(Value::as_str)?.trim();
            if title.is_empty() {
                return None;
            }
            let object_id = hit.get("objectID").and_then(Value::as_str).unwrap_or("");
            let url = hit
                .get("url")
                .and_then(Value::as_str)
                .filter(|u| is_safe_public_signal_url(u))
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("https://news.ycombinator.com/item?id={object_id}"));
            let points = hit.get("points").and_then(Value::as_u64).unwrap_or(0);
            let comments = hit.get("num_comments").and_then(Value::as_u64).unwrap_or(0);
            let summary = sanitize_public_text(&format!(
                "Public HN signal ({points} pts, {comments} comments): {title}"
            ));
            Some(ProspectSignal {
                entity_name: truncate_chars(title, 80),
                signal_title: truncate_chars(title, 160),
                evidence_url: url,
                source: ProspectSource::HackerNews,
                mode,
                summary: truncate_chars(&summary, 280),
                organization_domain: None,
                signal_scope: ProspectSource::HackerNews.signal_scope().to_string(),
                confidence: (0.45 + (points as f32 / 200.0)).min(0.95),
                last_checked: last_checked.to_string(),
            })
        })
        .collect()
}

/// Parses public Reddit search JSON into [`ProspectSignal`] items.
#[must_use]
pub fn parse_reddit_signals(
    body: &Value,
    mode: ProspectMode,
    last_checked: &str,
) -> Vec<ProspectSignal> {
    let Some(children) = body
        .get("data")
        .and_then(|d| d.get("children"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    children
        .iter()
        .filter_map(|child| {
            let data = child.get("data")?;
            let title = data.get("title").and_then(Value::as_str)?.trim();
            if title.is_empty() {
                return None;
            }
            let permalink = data.get("permalink").and_then(Value::as_str).unwrap_or("");
            let url = format!("https://www.reddit.com{permalink}");
            if !is_safe_public_signal_url(&url) {
                return None;
            }
            let subreddit = data
                .get("subreddit")
                .and_then(Value::as_str)
                .unwrap_or("reddit");
            let selftext = data.get("selftext").and_then(Value::as_str).unwrap_or("");
            let snippet = sanitize_public_text(if selftext.trim().is_empty() {
                title
            } else {
                selftext
            });
            Some(ProspectSignal {
                entity_name: format!("r/{subreddit}"),
                signal_title: truncate_chars(title, 160),
                evidence_url: url,
                source: ProspectSource::Reddit,
                mode,
                summary: truncate_chars(&snippet, 280),
                organization_domain: None,
                signal_scope: ProspectSource::Reddit.signal_scope().to_string(),
                confidence: 0.6,
                last_checked: last_checked.to_string(),
            })
        })
        .collect()
}

/// Parses public Dev.to articles JSON into [`ProspectSignal`] items.
#[must_use]
pub fn parse_devto_signals(
    body: &Value,
    mode: ProspectMode,
    last_checked: &str,
) -> Vec<ProspectSignal> {
    let Some(items) = body.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let title = item.get("title").and_then(Value::as_str)?.trim();
            let url = item.get("url").and_then(Value::as_str)?.trim();
            if title.is_empty() || !is_safe_public_signal_url(url) {
                return None;
            }
            let desc = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or(title);
            let org = item
                .get("organization")
                .and_then(|o| o.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("dev.to community");
            Some(ProspectSignal {
                entity_name: truncate_chars(org, 80),
                signal_title: truncate_chars(title, 160),
                evidence_url: url.to_string(),
                source: ProspectSource::DevTo,
                mode,
                summary: truncate_chars(&sanitize_public_text(desc), 280),
                organization_domain: None,
                signal_scope: ProspectSource::DevTo.signal_scope().to_string(),
                confidence: 0.55,
                last_checked: last_checked.to_string(),
            })
        })
        .collect()
}

/// Parses public Stack Exchange search JSON into [`ProspectSignal`] items.
#[must_use]
pub fn parse_stackexchange_signals(
    body: &Value,
    mode: ProspectMode,
    last_checked: &str,
) -> Vec<ProspectSignal> {
    let Some(items) = body.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let raw_title = item.get("title").and_then(Value::as_str)?.trim();
            let link = item.get("link").and_then(Value::as_str)?.trim();
            if raw_title.is_empty() || !is_safe_public_signal_url(link) {
                return None;
            }
            let title = decode_html_entities(raw_title);
            let score = item.get("score").and_then(Value::as_i64).unwrap_or(0);
            let answers = item
                .get("answer_count")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            Some(ProspectSignal {
                entity_name: "Stack Exchange".to_string(),
                signal_title: truncate_chars(&sanitize_public_text(&title), 160),
                evidence_url: link.to_string(),
                source: ProspectSource::StackExchange,
                mode,
                summary: sanitize_public_text(&format!(
                    "Public Q&A signal (score {score}, {answers} answers): {title}"
                )),
                organization_domain: None,
                signal_scope: ProspectSource::StackExchange.signal_scope().to_string(),
                confidence: 0.5,
                last_checked: last_checked.to_string(),
            })
        })
        .collect()
}

/// Parses public SEC EDGAR EFTS JSON into [`ProspectSignal`] items.
#[must_use]
pub fn parse_sec_edgar_signals(
    body: &Value,
    mode: ProspectMode,
    last_checked: &str,
) -> Vec<ProspectSignal> {
    let Some(hits) = body
        .get("hits")
        .and_then(|h| h.get("hits"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    hits.iter()
        .filter_map(|hit| {
            let src = hit.get("_source")?;
            let entity = src
                .get("display_names")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .or_else(|| src.get("entity_name").and_then(Value::as_str))
                .unwrap_or("SEC Filer")
                .trim();
            let form = src.get("form").and_then(Value::as_str).unwrap_or("FILING");
            let file_date = src.get("file_date").and_then(Value::as_str).unwrap_or("");
            let id = hit.get("_id").and_then(Value::as_str).unwrap_or("");
            let url = format!(
                "https://www.sec.gov/edgar/search/#/q={}",
                encode_param(entity)
            );
            Some(ProspectSignal {
                entity_name: truncate_chars(&sanitize_public_text(entity), 120),
                signal_title: format!("SEC {form} filing ({file_date})"),
                evidence_url: url,
                source: ProspectSource::SecEdgar,
                mode,
                summary: sanitize_public_text(&format!(
                    "Public corporate filing {form} ({id}) filed {file_date}"
                )),
                organization_domain: None,
                signal_scope: ProspectSource::SecEdgar.signal_scope().to_string(),
                confidence: 0.85,
                last_checked: last_checked.to_string(),
            })
        })
        .collect()
}

/// Parses public GLEIF LEI records JSON into [`ProspectSignal`] items.
#[must_use]
pub fn parse_gleif_signals(
    body: &Value,
    mode: ProspectMode,
    last_checked: &str,
) -> Vec<ProspectSignal> {
    let Some(records) = body.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    records
        .iter()
        .filter_map(|rec| {
            let lei = rec.get("id").and_then(Value::as_str)?.trim();
            let attrs = rec.get("attributes")?;
            let name = attrs
                .get("entity")
                .and_then(|e| e.get("legalName"))
                .and_then(|n| n.get("name"))
                .and_then(Value::as_str)?
                .trim();
            let jurisdiction = attrs
                .get("entity")
                .and_then(|e| e.get("jurisdiction"))
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let status = attrs
                .get("registration")
                .and_then(|r| r.get("status"))
                .and_then(Value::as_str)
                .unwrap_or("UNKNOWN");
            Some(ProspectSignal {
                entity_name: truncate_chars(name, 120),
                signal_title: format!("GLEIF LEI {lei} ({status})"),
                evidence_url: format!("https://search.gleif.org/#/record/{lei}"),
                source: ProspectSource::Gleif,
                mode,
                summary: format!("Registered legal entity in {jurisdiction} with status {status}"),
                organization_domain: None,
                signal_scope: ProspectSource::Gleif.signal_scope().to_string(),
                confidence: 0.9,
                last_checked: last_checked.to_string(),
            })
        })
        .collect()
}

/// Parses public OpenStreetMap Overpass JSON into [`ProspectSignal`] items.
#[must_use]
pub fn parse_osm_signals(
    body: &Value,
    mode: ProspectMode,
    last_checked: &str,
) -> Vec<ProspectSignal> {
    let Some(elements) = body.get("elements").and_then(Value::as_array) else {
        return Vec::new();
    };
    elements
        .iter()
        .filter_map(|el| {
            let id = el.get("id").and_then(Value::as_u64)?;
            let tags = el.get("tags")?;
            let name = tags.get("name").and_then(Value::as_str)?.trim();
            if name.is_empty() {
                return None;
            }
            let amenity = tags
                .get("amenity")
                .and_then(Value::as_str)
                .unwrap_or("business");
            let website = tags
                .get("website")
                .and_then(Value::as_str)
                .filter(|w| is_safe_public_signal_url(w));
            let domain = website.and_then(|w| {
                url::Url::parse(w)
                    .ok()
                    .and_then(|u| u.host_str().map(ToOwned::to_owned))
            });
            Some(ProspectSignal {
                entity_name: truncate_chars(name, 120),
                signal_title: format!("OSM public {amenity}: {name}"),
                evidence_url: website
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| format!("https://www.openstreetmap.org/node/{id}")),
                source: ProspectSource::OsmBusiness,
                mode,
                summary: format!("Public OpenStreetMap business listing ({amenity})"),
                organization_domain: domain,
                signal_scope: ProspectSource::OsmBusiness.signal_scope().to_string(),
                confidence: 0.7,
                last_checked: last_checked.to_string(),
            })
        })
        .collect()
}

/// Parses public Apple App Store customer review JSON feed into [`ProspectSignal`] items.
#[must_use]
pub fn parse_appstore_reviews_signals(
    body: &Value,
    app_id: &str,
    mode: ProspectMode,
    last_checked: &str,
) -> Vec<ProspectSignal> {
    let Some(entries) = body
        .get("feed")
        .and_then(|f| f.get("entry"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let title = entry
                .get("title")
                .and_then(|t| t.get("label"))
                .and_then(Value::as_str)?
                .trim();
            let content = entry
                .get("content")
                .and_then(|c| c.get("label"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let rating = entry
                .get("im:rating")
                .and_then(|r| r.get("label"))
                .and_then(Value::as_str)
                .unwrap_or("?");
            let url = format!("https://apps.apple.com/app/id{app_id}");
            Some(ProspectSignal {
                entity_name: format!("App Store id{app_id}"),
                signal_title: truncate_chars(&sanitize_public_text(title), 160),
                evidence_url: url,
                source: ProspectSource::AppStoreReviews,
                mode,
                summary: truncate_chars(
                    &sanitize_public_text(&format!("Rating {rating}/5: {content}")),
                    280,
                ),
                organization_domain: None,
                signal_scope: ProspectSource::AppStoreReviews.signal_scope().to_string(),
                confidence: 0.65,
                last_checked: last_checked.to_string(),
            })
        })
        .collect()
}

/// Parses public Greenhouse or Lever ATS job board JSON into [`ProspectSignal`] items.
#[must_use]
pub fn parse_ats_jobs_signals(
    body: &Value,
    slug: &str,
    mode: ProspectMode,
    last_checked: &str,
) -> Vec<ProspectSignal> {
    // Greenhouse format: { "jobs": [ { "title": ..., "absolute_url": ... } ] }
    if let Some(jobs) = body.get("jobs").and_then(Value::as_array) {
        return jobs
            .iter()
            .filter_map(|job| {
                let title = job.get("title").and_then(Value::as_str)?.trim();
                let url = job.get("absolute_url").and_then(Value::as_str)?.trim();
                if title.is_empty() || !is_safe_public_signal_url(url) {
                    return None;
                }
                let loc = job
                    .get("location")
                    .and_then(|l| l.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("unspecified");
                Some(ProspectSignal {
                    entity_name: slug.to_string(),
                    signal_title: format!("Hiring: {}", truncate_chars(title, 120)),
                    evidence_url: url.to_string(),
                    source: ProspectSource::AtsJobs,
                    mode,
                    summary: sanitize_public_text(&format!(
                        "Public Greenhouse job posting ({loc})"
                    )),
                    organization_domain: None,
                    signal_scope: ProspectSource::AtsJobs.signal_scope().to_string(),
                    confidence: 0.8,
                    last_checked: last_checked.to_string(),
                })
            })
            .collect();
    }
    // Lever format: [ { "text": ..., "hostedUrl": ... } ]
    if let Some(jobs) = body.as_array() {
        return jobs
            .iter()
            .filter_map(|job| {
                let title = job.get("text").and_then(Value::as_str)?.trim();
                let url = job.get("hostedUrl").and_then(Value::as_str)?.trim();
                if title.is_empty() || !is_safe_public_signal_url(url) {
                    return None;
                }
                Some(ProspectSignal {
                    entity_name: slug.to_string(),
                    signal_title: format!("Hiring: {}", truncate_chars(title, 120)),
                    evidence_url: url.to_string(),
                    source: ProspectSource::AtsJobs,
                    mode,
                    summary: "Public Lever job posting".to_string(),
                    organization_domain: None,
                    signal_scope: ProspectSource::AtsJobs.signal_scope().to_string(),
                    confidence: 0.8,
                    last_checked: last_checked.to_string(),
                })
            })
            .collect();
    }
    Vec::new()
}

/// Deduplicates signals by canonical evidence URL and sorts by confidence descending.
#[must_use]
pub fn dedup_and_rank_signals(signals: Vec<ProspectSignal>, limit: usize) -> Vec<ProspectSignal> {
    let mut best: HashMap<String, ProspectSignal> = HashMap::new();
    for sig in signals {
        if !is_safe_public_signal_url(&sig.evidence_url) {
            continue;
        }
        let key = canonicalize_url(&sig.evidence_url).unwrap_or_else(|| sig.evidence_url.clone());
        match best.get(&key) {
            Some(existing) if existing.confidence >= sig.confidence => {}
            _ => {
                best.insert(key, sig);
            }
        }
    }
    let mut out: Vec<ProspectSignal> = best.into_values().collect();
    out.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.signal_title.cmp(&b.signal_title))
    });
    out.truncate(limit.clamp(1, MAX_PROSPECTS_LIMIT));
    out
}

/// Executes zero-key, strictly public company & community prospect signal discovery.
pub async fn discover_prospects(
    fetcher: Arc<dyn Fetcher>,
    query: ProspectsQuery,
) -> SocialResult<ProspectsReport> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let limit = query.limit.clamp(1, MAX_PROSPECTS_LIMIT);
    let sources = if query.sources.is_empty() {
        ProspectSource::for_mode(query.mode)
    } else {
        query.sources.clone()
    };
    let mode = query.mode;
    let last_checked = query.last_checked.clone();

    let mut set: JoinSet<(Vec<ProspectSignal>, Vec<PlatformDiagnostic>)> = JoinSet::new();

    for source in sources {
        let fetcher = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        let lc = last_checked.clone();
        let ats_slugs = query.ats_slugs.clone();
        let app_id = query.app_id.clone();
        let country = query.country.clone();

        set.spawn(async move {
            let mut hits = Vec::new();
            let mut warnings = Vec::new();
            match source {
                ProspectSource::HackerNews => {
                    let req = api_get(build_hn_signal_url(&q, limit));
                    match fetch_json::<Value>(fetcher.as_ref(), req, "hn_algolia").await {
                        Ok(val) => hits.extend(parse_hn_signals(&val, mode, &lc)),
                        Err(e) => warnings.push(error_to_diagnostic("hn_algolia", e)),
                    }
                }
                ProspectSource::Reddit => {
                    let req = api_get(build_reddit_signal_url(&q, limit));
                    match fetch_json::<Value>(fetcher.as_ref(), req, "reddit").await {
                        Ok(val) => hits.extend(parse_reddit_signals(&val, mode, &lc)),
                        Err(SocialError::AuthRequired { platform, hint }) => {
                            warnings.push(PlatformDiagnostic::AuthRequired {
                                platform,
                                hint: format!(
                                    "{hint}; configure optional Reddit OAuth/cookies or use `bs reddit` zero-key archives"
                                ),
                            });
                        }
                        Err(e) => warnings.push(error_to_diagnostic("reddit", e)),
                    }
                }
                ProspectSource::DevTo => {
                    let req = api_get(build_devto_signal_url(&q, limit));
                    match fetch_json::<Value>(fetcher.as_ref(), req, "dev_to").await {
                        Ok(val) => hits.extend(parse_devto_signals(&val, mode, &lc)),
                        Err(SocialError::Fetch(bs_core::BeastError::HttpStatus(404))) => {
                            let fallback_req =
                                api_get(format!("{DEVTO_ARTICLES_URL}?per_page={}", limit.clamp(1, 30)));
                            match fetch_json::<Value>(fetcher.as_ref(), fallback_req, "dev_to").await {
                                Ok(val) => hits.extend(parse_devto_signals(&val, mode, &lc)),
                                Err(e) => warnings.push(error_to_diagnostic("dev_to", e)),
                            }
                        }
                        Err(e) => warnings.push(error_to_diagnostic("dev_to", e)),
                    }
                }
                ProspectSource::StackExchange => {
                    let req = api_get(build_stackexchange_signal_url(&q, limit));
                    match fetch_json::<Value>(fetcher.as_ref(), req, "stack_exchange").await {
                        Ok(val) => hits.extend(parse_stackexchange_signals(&val, mode, &lc)),
                        Err(e) => warnings.push(error_to_diagnostic("stack_exchange", e)),
                    }
                }
                ProspectSource::SecEdgar => {
                    let mut req = api_get(build_sec_edgar_signal_url(&q));
                    req.headers
                        .retain(|(k, _)| !k.eq_ignore_ascii_case("user-agent"));
                    req.headers
                        .push(("User-Agent".to_string(), SEC_EDGAR_USER_AGENT.to_string()));
                    match fetch_json::<Value>(fetcher.as_ref(), req, "sec_edgar").await {
                        Ok(val) => hits.extend(parse_sec_edgar_signals(&val, mode, &lc)),
                        Err(e) => warnings.push(error_to_diagnostic("sec_edgar", e)),
                    }
                }
                ProspectSource::Gleif => {
                    let req = api_get(build_gleif_signal_url(&q, limit));
                    match fetch_json::<Value>(fetcher.as_ref(), req, "gleif").await {
                        Ok(val) => hits.extend(parse_gleif_signals(&val, mode, &lc)),
                        Err(e) => warnings.push(error_to_diagnostic("gleif", e)),
                    }
                }
                ProspectSource::OsmBusiness => {
                    let ql = build_osm_overpass_ql(&q, limit);
                    let url = format!("{OSM_OVERPASS_URL}?data={}", encode_param(&ql));
                    let req = api_get(url);
                    match fetch_json::<Value>(fetcher.as_ref(), req, "osm_business").await {
                        Ok(val) => hits.extend(parse_osm_signals(&val, mode, &lc)),
                        Err(e) => warnings.push(error_to_diagnostic("osm_business", e)),
                    }
                }
                ProspectSource::AtsJobs => {
                    for slug in ats_slugs {
                        for (board, url) in build_ats_board_urls(&slug) {
                            let req = api_get(url);
                            match fetch_json::<Value>(fetcher.as_ref(), req, &board).await {
                                Ok(val) => {
                                    hits.extend(parse_ats_jobs_signals(&val, &slug, mode, &lc))
                                }
                                Err(e) => warnings.push(error_to_diagnostic(&board, e)),
                            }
                        }
                    }
                }
                ProspectSource::AppStoreReviews => {
                    if let Some(id) = app_id.filter(|s| !s.trim().is_empty()) {
                        let req = api_get(build_appstore_reviews_url(&id, &country));
                        match fetch_json::<Value>(fetcher.as_ref(), req, "app_store_reviews").await
                        {
                            Ok(val) => {
                                hits.extend(parse_appstore_reviews_signals(&val, &id, mode, &lc))
                            }
                            Err(e) => warnings.push(error_to_diagnostic("app_store_reviews", e)),
                        }
                    }
                }
            }
            (hits, warnings)
        });
    }

    let mut all_signals = Vec::new();
    let mut warnings = Vec::new();
    while let Some(res) = set.join_next().await {
        if let Ok((hits, warns)) = res {
            all_signals.extend(hits);
            warnings.extend(warns);
        }
    }

    Ok(ProspectsReport {
        query: trimmed.to_string(),
        mode,
        safety_policy: SAFETY_POLICY.to_string(),
        signals: dedup_and_rank_signals(all_signals, limit),
        warnings,
        elapsed_ms: elapsed_ms(started),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[test]
    fn all_sources_are_strictly_public_company_or_community() {
        for src in ProspectSource::all() {
            assert!(src.is_public_company_or_community());
            assert!(matches!(
                src.signal_scope(),
                "public_company" | "public_community"
            ));
        }
        assert!(ProspectSource::for_mode(ProspectMode::B2b).contains(&ProspectSource::SecEdgar));
        assert!(
            ProspectSource::for_mode(ProspectMode::B2c).contains(&ProspectSource::AppStoreReviews)
        );
    }

    #[test]
    fn blocks_linkedin_auth_walls_and_email_harvesting_urls() {
        assert!(!is_safe_public_signal_url(
            "https://www.linkedin.com/in/someone"
        ));
        assert!(!is_safe_public_signal_url("mailto:ceo@example.com"));
        assert!(!is_safe_public_signal_url("smtp://mail.example.com:25"));
        assert!(!is_safe_public_signal_url("https://hunter.io/search"));
        assert!(is_safe_public_signal_url(
            "https://news.ycombinator.com/item?id=12345"
        ));
        assert!(is_safe_public_signal_url(
            "https://search.gleif.org/#/record/123"
        ));
    }

    #[test]
    fn sanitize_public_text_redacts_incidental_personal_emails() {
        let cleaned = sanitize_public_text(
            "Reach out via jane.doe@example.org or visit https://example.org for details.",
        );
        assert!(!cleaned.contains("jane.doe@example.org"));
        assert!(cleaned.contains("[redacted]"));
        assert!(cleaned.contains("https://example.org"));
    }

    #[test]
    fn leads_toml_loads_cleanly_via_overlay_loader() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root");
        let sources_dir = repo_root.join("sources");
        let loaded = load_leads_overlay_from(Some(&sources_dir));
        assert!(
            loaded.diagnostics.is_empty(),
            "unexpected overlay diagnostics: {:?}",
            loaded.diagnostics
        );
        assert!(loaded.items.iter().all(|e| !e.requires_api_key));
        assert!(
            loaded
                .items
                .iter()
                .all(|e| is_safe_public_signal_url(&e.url))
        );
        assert!(loaded.items.iter().any(|e| e.id == "gleif_lei"));
        assert!(loaded.items.iter().any(|e| e.id == "ats_greenhouse"));
    }

    #[test]
    fn stackexchange_parser_decodes_html_entities() {
        let body: Value = serde_json::json!({
            "items": [{
                "title": "Rust &amp; Go &#x2F; &quot;borrow&quot; &#39;checker&#39;&nbsp;help",
                "link": "https://stackoverflow.com/questions/12345",
                "score": 10,
                "answer_count": 2
            }]
        });
        let sigs = parse_stackexchange_signals(&body, ProspectMode::B2b, "2026-12-26");
        assert_eq!(sigs.len(), 1);
        assert_eq!(
            sigs[0].signal_title,
            "Rust & Go / \"borrow\" 'checker' help"
        );
        assert!(
            sigs[0]
                .summary
                .contains("Rust & Go / \"borrow\" 'checker' help")
        );
    }

    #[tokio::test]
    async fn discover_prospects_b2b_and_b2c_use_no_fallbacks() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "hn.algolia.com",
                    r#"{"hits":[{"objectID":"42","title":"Show HN: Acme Analytics","url":"https://acme.example","points":120,"num_comments":30}]}"#,
                )
                .with_json(
                    "reddit.com",
                    r#"{"data":{"children":[{"data":{"title":"Looking for observability tool","permalink":"/r/devops/comments/1/obs/","subreddit":"devops","selftext":"Ping ops@acme.example"}}]}} "#,
                )
                .with_json(
                    "api.gleif.org",
                    r#"{"data":[{"id":"5493001KJTIIGC8Y1R12","attributes":{"entity":{"legalName":{"name":"Acme Corp"},"jurisdiction":"US-DE"},"registration":{"status":"ISSUED"}}}]}"#,
                )
                .with_json(
                    "itunes.apple.com",
                    r#"{"feed":{"entry":[{"title":{"label":"Need dark mode"},"content":{"label":"Great app!"},"im:rating":{"label":"4"}}]}}"#,
                ),
        );

        let b2b_query = ProspectsQuery {
            sources: vec![
                ProspectSource::HackerNews,
                ProspectSource::Reddit,
                ProspectSource::Gleif,
            ],
            last_checked: "2026-12-23".to_string(),
            ..ProspectsQuery::new("observability", ProspectMode::B2b)
        };
        let b2b = discover_prospects(Arc::clone(&mock) as Arc<dyn Fetcher>, b2b_query)
            .await
            .expect("b2b prospects");
        assert_eq!(b2b.mode, ProspectMode::B2b);
        assert_eq!(b2b.safety_policy, SAFETY_POLICY);
        assert_eq!(b2b.signals.len(), 3);
        assert!(
            b2b.signals
                .iter()
                .all(|s| !s.summary.contains("ops@acme.example"))
        );

        let b2c_query = ProspectsQuery {
            sources: vec![ProspectSource::AppStoreReviews],
            app_id: Some("123456789".to_string()),
            last_checked: "2026-12-23".to_string(),
            ..ProspectsQuery::new("dark mode", ProspectMode::B2c)
        };
        let b2c = discover_prospects(Arc::clone(&mock) as Arc<dyn Fetcher>, b2c_query)
            .await
            .expect("b2c prospects");
        assert_eq!(b2c.mode, ProspectMode::B2c);
        assert_eq!(b2c.signals.len(), 1);
        mock.assert_no_fallbacks();
    }

    #[test]
    fn build_devto_signal_url_strips_non_alphanumeric_tag_chars() {
        let url = build_devto_signal_url("rust-lang / web!", 10);
        assert!(url.contains("tag=rustlangweb"));
        assert!(!url.contains('!'));
        let empty = build_devto_signal_url("!!!", 5);
        assert!(!empty.contains("tag="));
    }

    #[tokio::test]
    async fn sec_edgar_sends_single_compliant_user_agent_header() {
        let captured = Arc::new(std::sync::Mutex::new(Vec::<(String, String)>::new()));
        let captured_clone = Arc::clone(&captured);
        struct CaptureFetcher(Arc<std::sync::Mutex<Vec<(String, String)>>>);
        #[async_trait::async_trait]
        impl Fetcher for CaptureFetcher {
            async fn fetch(
                &self,
                req: bs_core::traits::FetchRequest,
            ) -> bs_core::Result<bs_core::traits::FetchResponse> {
                *self.0.lock().unwrap() = req.headers.clone();
                Ok(bs_core::traits::FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "application/json".to_string(),
                    body: bytes::Bytes::from_static(br#"{"hits":{"hits":[]}}"#),
                    headers: vec![],
                    charset: None,
                    elapsed_ms: 1,
                    title: None,
                    text: None,
                })
            }
        }
        let q = ProspectsQuery {
            sources: vec![ProspectSource::SecEdgar],
            ..ProspectsQuery::new("acme", ProspectMode::B2b)
        };
        let _ = discover_prospects(Arc::new(CaptureFetcher(captured_clone)), q)
            .await
            .expect("sec_edgar");
        let headers = captured.lock().unwrap();
        let uas: Vec<&str> = headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
            .map(|(_, v)| v.as_str())
            .collect();
        assert_eq!(uas, vec![SEC_EDGAR_USER_AGENT]);
    }
}

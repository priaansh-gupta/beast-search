#![forbid(unsafe_code)]
//! Zero-key public-signal sponsor discovery (`bs sponsors`).
//!
//! Public-signal alternative to commercial sponsorship marketplaces
//! (without requiring API keys, logins, or bypassing anti-bot controls):
//! - **OpenCollective GraphQL v2** (`POST https://api.opencollective.com/graphql/v2`
//!   for zero-key `BACKER` donations and `totalDonations`; skips deprecated `/members/*.json`).
//! - **GitHub Sponsors** (public HTML `https://github.com/sponsors/<handle>` parser only;
//!   never calls unauthenticated `api.github.com/graphql`).
//! - **Event / Hackathon / Podcast Schema.org JSON-LD** (`Event.sponsor` / `Event.funder`
//!   plus `/sponsors` and `/partners` link heuristics).
//! - **ProPublica Nonprofit Explorer v2** foundation funder query and parser.
//! - **Press / CFP search query builders** (`"proud sponsor"`, `"sponsored by"`,
//!   `filetype:pdf "sponsorship prospectus"`).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::JoinSet;
use url::Url;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult};
use crate::util::{
    api_get, api_post_json, elapsed_ms, encode_param, error_to_diagnostic, extract_attr,
    fetch_json, public_html_get, strip_html_tags, truncate_chars,
};

/// Zero-key OpenCollective GraphQL v2 endpoint.
pub const OPENCOLLECTIVE_GRAPHQL_V2_URL: &str = "https://api.opencollective.com/graphql/v2";

/// Public GitHub Sponsors base URL (HTML only; never unauthenticated GraphQL).
pub const GITHUB_SPONSORS_BASE_URL: &str = "https://github.com/sponsors";

/// ProPublica Nonprofit Explorer API v2 search endpoint.
pub const PROPUBLICA_NONPROFITS_SEARCH_URL: &str =
    "https://projects.propublica.org/nonprofits/api/v2/search.json";

/// Public signal source for sponsor discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SponsorSignalSource {
    /// OpenCollective GraphQL v2 (`BACKER` donations & `totalDonations`).
    OpenCollective,
    /// Public GitHub Sponsors HTML page (`https://github.com/sponsors/<handle>`).
    GitHubSponsors,
    /// Schema.org JSON-LD (`Event.sponsor` / `Event.funder`) on event/podcast pages.
    EventJsonLd,
    /// ProPublica Nonprofit Explorer v2 (IRS Form 990 foundation funders).
    ProPublica990,
    /// Generated press / CFP search query dorks.
    PressCfp,
}

impl SponsorSignalSource {
    /// Returns all built-in sponsor discovery signal sources.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::OpenCollective,
            Self::GitHubSponsors,
            Self::EventJsonLd,
            Self::ProPublica990,
            Self::PressCfp,
        ]
    }

    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenCollective => "open_collective",
            Self::GitHubSponsors => "github_sponsors",
            Self::EventJsonLd => "event_json_ld",
            Self::ProPublica990 => "propublica_990",
            Self::PressCfp => "press_cfp",
        }
    }
}

impl std::str::FromStr for SponsorSignalSource {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "open_collective" | "opencollective" | "oc" => Ok(Self::OpenCollective),
            "github_sponsors" | "github" | "gh" => Ok(Self::GitHubSponsors),
            "event_json_ld" | "event" | "jsonld" => Ok(Self::EventJsonLd),
            "propublica_990" | "propublica" | "990" => Ok(Self::ProPublica990),
            "press_cfp" | "press" | "cfp" => Ok(Self::PressCfp),
            other => Err(SocialError::InvalidInput(format!(
                "unknown sponsor signal source '{other}' (expected open_collective|github_sponsors|event_json_ld|propublica_990|press_cfp)"
            ))),
        }
    }
}

/// Normalized public sponsor relationship hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SponsorHit {
    /// Name of the sponsoring organization or individual.
    pub sponsor_name: String,
    /// Entity, project, event, or podcast being sponsored.
    pub sponsored_entity: String,
    /// Public URL evidencing the sponsorship signal.
    pub evidence_url: String,
    /// Publicly disclosed sponsorship or donation amount if available.
    pub amount_if_public: Option<String>,
    /// ISO-4217 currency code if a public amount is present.
    pub currency: Option<String>,
    /// Category label (e.g. `"open_source"`, `"event"`, `"foundation"`, `"podcast"`).
    pub category: String,
    /// Heuristic confidence score in `[0.0, 1.0]`.
    pub confidence: f32,
    /// Signal source that produced this hit.
    pub source: SponsorSignalSource,
    /// ISO-8601 date or timestamp when this signal was fetched/checked.
    pub last_checked: String,
}

/// Query parameters for [`discover_sponsors`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SponsorsQuery {
    /// Topic, foundation, or entity keyword.
    pub query: String,
    /// Optional OpenCollective collective slug (e.g. `"webpack"`, `"eslint"`).
    pub opencollective_slug: Option<String>,
    /// Optional GitHub handles to check at `https://github.com/sponsors/<handle>`.
    #[serde(default)]
    pub github_handles: Vec<String>,
    /// Optional public event, hackathon, or podcast URLs to inspect for JSON-LD sponsors.
    #[serde(default)]
    pub event_urls: Vec<String>,
    /// Enabled signal sources (defaults to all).
    #[serde(default)]
    pub sources: Vec<SponsorSignalSource>,
    /// Maximum deduplicated hits returned (clamped 1..=100).
    #[serde(default = "default_sponsors_limit")]
    pub limit: usize,
    /// Reference date/timestamp stamped into `last_checked`.
    #[serde(default)]
    pub last_checked: String,
}

const fn default_sponsors_limit() -> usize {
    25
}

impl SponsorsQuery {
    /// Creates a new sponsor discovery query with default zero-key signal sources.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            opencollective_slug: None,
            github_handles: Vec::new(),
            event_urls: Vec::new(),
            sources: SponsorSignalSource::all(),
            limit: default_sponsors_limit(),
            last_checked: default_last_checked(),
        }
    }
}

/// Aggregated report returned by [`discover_sponsors`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SponsorsReport {
    /// Normalized query string.
    pub query: String,
    /// Deduplicated and ranked sponsor hits.
    pub hits: Vec<SponsorHit>,
    /// Generated press/CFP search query dorks for manual or web-search follow-up.
    pub press_queries: Vec<String>,
    /// Non-fatal warnings from partial source failures or skipped anti-bot gates.
    pub warnings: Vec<PlatformDiagnostic>,
    /// Total elapsed wall-clock milliseconds.
    pub elapsed_ms: u64,
}

/// Discovers public sponsor signals concurrently across configured zero-key sources.
pub async fn discover_sponsors(
    fetcher: Arc<dyn Fetcher>,
    query: SponsorsQuery,
) -> SocialResult<SponsorsReport> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let limit = query.limit.clamp(1, 100);
    let checked = if query.last_checked.trim().is_empty() {
        default_last_checked()
    } else {
        query.last_checked.clone()
    };
    let sources = if query.sources.is_empty() {
        SponsorSignalSource::all()
    } else {
        query.sources.clone()
    };

    let press_queries = if sources.contains(&SponsorSignalSource::PressCfp) {
        build_sponsor_press_queries(trimmed)
    } else {
        Vec::new()
    };

    let mut set: JoinSet<(&'static str, SocialResult<Vec<SponsorHit>>)> = JoinSet::new();

    if sources.contains(&SponsorSignalSource::OpenCollective) {
        let slug = query
            .opencollective_slug
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| normalize_slug_candidate(trimmed));
        if let Some(slug) = slug {
            let f = Arc::clone(&fetcher);
            let lc = checked.clone();
            set.spawn(async move {
                (
                    "open_collective",
                    fetch_opencollective_sponsors(&*f, &slug, limit, &lc).await,
                )
            });
        }
    }

    if sources.contains(&SponsorSignalSource::GitHubSponsors) {
        let mut handles: Vec<String> = query
            .github_handles
            .iter()
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty())
            .collect();
        if handles.is_empty()
            && let Some(auto_handle) = normalize_github_handle_candidate(trimmed)
        {
            handles.push(auto_handle);
        }
        for handle in handles {
            let f = Arc::clone(&fetcher);
            let lc = checked.clone();
            set.spawn(async move {
                (
                    "github_sponsors",
                    fetch_github_sponsors_html(&*f, &handle, &lc).await,
                )
            });
        }
    }

    if sources.contains(&SponsorSignalSource::EventJsonLd) {
        for raw_url in &query.event_urls {
            let trimmed_url = raw_url.trim();
            if trimmed_url.is_empty() {
                continue;
            }
            let f = Arc::clone(&fetcher);
            let u = trimmed_url.to_string();
            let lc = checked.clone();
            set.spawn(async move { ("event_json_ld", fetch_event_sponsors(&*f, &u, &lc).await) });
        }
    }

    if sources.contains(&SponsorSignalSource::ProPublica990) {
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        let lc = checked.clone();
        set.spawn(async move {
            (
                "propublica_990",
                fetch_propublica_sponsors(&*f, &q, limit, &lc).await,
            )
        });
    }

    let mut raw_hits = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_src, Ok(batch))) => raw_hits.extend(batch),
            Ok((src, Err(err))) => warnings.push(error_to_diagnostic(src, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "sponsors".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    let hits = dedup_and_rank_sponsors(raw_hits, limit);
    Ok(SponsorsReport {
        query: trimmed.to_string(),
        hits,
        press_queries,
        warnings,
        elapsed_ms: elapsed_ms(started),
    })
}

// =============================================================================
// 1. OpenCollective GraphQL v2 (zero-key; skips deprecated /members/*.json)
// =============================================================================

/// Builds the zero-key OpenCollective GraphQL v2 payload querying `BACKER` donations.
#[must_use]
pub fn build_opencollective_graphql_payload(slug: &str, limit: usize) -> Value {
    let clamped = limit.clamp(1, 100);
    serde_json::json!({
        "query": "query CollectiveBackers($slug: String!, $limit: Int!) { account(slug: $slug) { name slug members(role: BACKER, limit: $limit) { nodes { account { name slug website } totalDonations { value currency } } } } }",
        "variables": {
            "slug": slug.trim(),
            "limit": clamped
        }
    })
}

/// Fetches public `BACKER` sponsors for an OpenCollective slug via GraphQL v2.
pub async fn fetch_opencollective_sponsors(
    fetcher: &dyn Fetcher,
    slug: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<SponsorHit>> {
    let clean = slug.trim();
    if clean.is_empty() {
        return Err(SocialError::InvalidInput(
            "OpenCollective slug cannot be empty".to_string(),
        ));
    }
    let payload = build_opencollective_graphql_payload(clean, limit);
    let body = serde_json::to_vec(&payload).map_err(|e| SocialError::Parse {
        source_name: "open_collective".to_string(),
        detail: e.to_string(),
    })?;
    let val: Value = fetch_json(
        fetcher,
        api_post_json(OPENCOLLECTIVE_GRAPHQL_V2_URL, body),
        "open_collective",
    )
    .await?;
    Ok(parse_opencollective_graphql(
        &val,
        clean,
        limit,
        last_checked,
    ))
}

/// Parses an OpenCollective GraphQL v2 response into normalized [`SponsorHit`] records.
#[must_use]
pub fn parse_opencollective_graphql(
    val: &Value,
    default_entity: &str,
    limit: usize,
    last_checked: &str,
) -> Vec<SponsorHit> {
    let account = val.get("data").and_then(|d| d.get("account"));
    let Some(account) = account else {
        return Vec::new();
    };
    let entity_name =
        str_field(account, &["name", "slug"]).unwrap_or_else(|| default_entity.to_string());
    let entity_slug = str_field(account, &["slug"]).unwrap_or_else(|| default_entity.to_string());
    let nodes = account
        .get("members")
        .and_then(|m| m.get("nodes"))
        .and_then(Value::as_array);
    let Some(nodes) = nodes else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for node in nodes.iter().take(limit.clamp(1, 100)) {
        let Some(backer) = node.get("account") else {
            continue;
        };
        let Some(sponsor_name) = str_field(backer, &["name", "slug"]) else {
            continue;
        };
        let evidence_url = str_field(backer, &["website"]).unwrap_or_else(|| {
            let backer_slug = str_field(backer, &["slug"]).unwrap_or_default();
            if backer_slug.is_empty() {
                format!("https://opencollective.com/{entity_slug}")
            } else {
                format!("https://opencollective.com/{backer_slug}")
            }
        });
        let (amount_if_public, currency) = match node.get("totalDonations") {
            Some(td) => {
                let amt = td.get("value").and_then(|v| {
                    v.as_f64().map(format_amount).or_else(|| {
                        v.as_str()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                    })
                });
                let cur = str_field(td, &["currency"]);
                (amt, cur)
            }
            None => (None, None),
        };
        let confidence = if amount_if_public.is_some() {
            0.95
        } else {
            0.85
        };
        out.push(SponsorHit {
            sponsor_name,
            sponsored_entity: entity_name.clone(),
            evidence_url,
            amount_if_public,
            currency,
            category: "open_source".to_string(),
            confidence,
            source: SponsorSignalSource::OpenCollective,
            last_checked: last_checked.to_string(),
        });
    }
    out
}

// =============================================================================
// 2. GitHub Sponsors (public HTML parser only; never unauth api.github.com/graphql)
// =============================================================================

/// Builds the public HTML GitHub Sponsors page URL for a validated handle.
#[must_use]
pub fn github_sponsors_url(handle: &str) -> Option<String> {
    let trimmed = handle.trim().trim_start_matches('@');
    if trimmed.is_empty() || trimmed.len() > 39 {
        return None;
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return None;
    }
    Some(format!("{GITHUB_SPONSORS_BASE_URL}/{trimmed}"))
}

/// Fetches and parses public sponsor mentions from `https://github.com/sponsors/<handle>`.
///
/// Stops cleanly on auth walls or anti-bot challenges; never calls `api.github.com/graphql`.
pub async fn fetch_github_sponsors_html(
    fetcher: &dyn Fetcher,
    handle: &str,
    last_checked: &str,
) -> SocialResult<Vec<SponsorHit>> {
    let Some(url) = github_sponsors_url(handle) else {
        return Err(SocialError::InvalidInput(format!(
            "invalid GitHub handle '{handle}'"
        )));
    };
    let resp = fetcher.fetch(public_html_get(&url)).await?;
    let body = String::from_utf8_lossy(&resp.body);
    let lower = body.to_ascii_lowercase();
    if is_challenge_or_auth(resp.status, &lower) {
        return Err(SocialError::AuthRequired {
            platform: "github_sponsors".to_string(),
            hint: format!(
                "Stopped cleanly on HTTP {} / challenge at {url}; inspect manually in browser.",
                resp.status
            ),
        });
    }
    crate::util::check_status(&resp, "github_sponsors")?;
    Ok(parse_github_sponsors_html(
        &body,
        handle.trim().trim_start_matches('@'),
        &url,
        last_checked,
    ))
}

/// Parses sponsor avatars/links from public GitHub Sponsors HTML.
#[must_use]
pub fn parse_github_sponsors_html(
    html: &str,
    sponsored_entity: &str,
    source_url: &str,
    last_checked: &str,
) -> Vec<SponsorHit> {
    let mut hits = Vec::new();
    let mut seen = HashMap::<String, ()>::new();
    let mut rest = html;

    while let Some(idx) = rest.find("<img") {
        let after = &rest[idx..];
        let Some(end) = after.find('>') else {
            break;
        };
        let tag = &after[..end];
        rest = &after[end + 1..];

        let Some(alt) = extract_attr(tag, "alt") else {
            continue;
        };
        let alt_clean = alt.trim();
        let lower_alt = alt_clean.to_ascii_lowercase();
        if !lower_alt.contains("sponsor") && !alt_clean.starts_with('@') {
            continue;
        }
        let name = if let Some(stripped) = alt_clean.strip_prefix('@') {
            stripped.trim().to_string()
        } else {
            alt_clean
                .trim_start_matches("Avatar for ")
                .trim_start_matches("avatar for ")
                .trim_end_matches("'s avatar")
                .trim()
                .to_string()
        };
        if name.is_empty() || name.eq_ignore_ascii_case(sponsored_entity) {
            continue;
        }
        let key = name.to_ascii_lowercase();
        if seen.insert(key, ()).is_some() {
            continue;
        }
        hits.push(SponsorHit {
            sponsor_name: name,
            sponsored_entity: sponsored_entity.to_string(),
            evidence_url: source_url.to_string(),
            amount_if_public: None,
            currency: None,
            category: "open_source".to_string(),
            confidence: 0.72,
            source: SponsorSignalSource::GitHubSponsors,
            last_checked: last_checked.to_string(),
        });
    }

    // Fallback: scan anchor tags carrying `data-hovercard-type="organization"` or `"user"`
    // inside sections mentioning "sponsor".
    let lower_html = html.to_ascii_lowercase();
    if hits.is_empty() && lower_html.contains("sponsors") {
        let mut scan = html;
        while let Some(idx) = scan.find("data-hovercard-type=") {
            let start = scan[..idx].rfind('<').unwrap_or(idx);
            let after = &scan[start..];
            let Some(end) = after.find('>') else {
                break;
            };
            let tag = &after[..end];
            scan = &after[end + 1..];
            let Some(href) = extract_attr(tag, "href") else {
                continue;
            };
            let handle = href.trim().trim_start_matches('/');
            if handle.is_empty()
                || handle.contains('/')
                || handle.eq_ignore_ascii_case(sponsored_entity)
            {
                continue;
            }
            let key = handle.to_ascii_lowercase();
            if seen.insert(key, ()).is_some() {
                continue;
            }
            hits.push(SponsorHit {
                sponsor_name: handle.to_string(),
                sponsored_entity: sponsored_entity.to_string(),
                evidence_url: format!("https://github.com/{handle}"),
                amount_if_public: None,
                currency: None,
                category: "open_source".to_string(),
                confidence: 0.65,
                source: SponsorSignalSource::GitHubSponsors,
                last_checked: last_checked.to_string(),
            });
        }
    }

    hits
}

// =============================================================================
// 3. Event / Hackathon / Podcast Schema.org JSON-LD + /sponsors link heuristics
// =============================================================================

/// Fetches an event, hackathon, or podcast page and extracts Schema.org JSON-LD sponsors.
pub async fn fetch_event_sponsors(
    fetcher: &dyn Fetcher,
    event_url: &str,
    last_checked: &str,
) -> SocialResult<Vec<SponsorHit>> {
    let trimmed = event_url.trim();
    let parsed = Url::parse(trimmed).map_err(|e| SocialError::InvalidInput(e.to_string()))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(SocialError::InvalidInput(format!(
            "event URL must be http(s): {trimmed}"
        )));
    }
    let resp = fetcher.fetch(public_html_get(trimmed)).await?;
    let body = String::from_utf8_lossy(&resp.body);
    let lower = body.to_ascii_lowercase();
    if is_challenge_or_auth(resp.status, &lower) {
        return Err(SocialError::AuthRequired {
            platform: "event_json_ld".to_string(),
            hint: format!(
                "Stopped cleanly on HTTP {} / challenge at {trimmed}.",
                resp.status
            ),
        });
    }
    crate::util::check_status(&resp, "event_json_ld")?;
    Ok(extract_event_json_ld_sponsors(&body, trimmed, last_checked))
}

/// Extracts `Event.sponsor`, `Event.funder`, and podcast sponsor entries from Schema.org JSON-LD.
#[must_use]
pub fn extract_event_json_ld_sponsors(
    html: &str,
    page_url: &str,
    last_checked: &str,
) -> Vec<SponsorHit> {
    let mut hits = Vec::new();
    for block in extract_json_ld_scripts(html) {
        let Ok(val) = serde_json::from_str::<Value>(block) else {
            continue;
        };
        collect_json_ld_sponsors(&val, page_url, last_checked, &mut hits);
    }
    hits
}

fn extract_json_ld_scripts(html: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut offset = 0usize;
    while let Some(rel_start) = lower[offset..].find("<script") {
        let start = offset + rel_start;
        let Some(rel_gt) = lower[start..].find('>') else {
            break;
        };
        let open_end = start + rel_gt;
        let tag = &lower[start..open_end];
        let body_start = open_end + 1;
        let Some(rel_close) = lower[body_start..].find("</script>") else {
            break;
        };
        let body_end = body_start + rel_close;
        if tag.contains("application/ld+json") {
            let inner = html[body_start..body_end].trim();
            if !inner.is_empty() {
                blocks.push(inner);
            }
        }
        offset = body_end + "</script>".len();
    }
    blocks
}

fn collect_json_ld_sponsors(
    node: &Value,
    page_url: &str,
    last_checked: &str,
    out: &mut Vec<SponsorHit>,
) {
    match node {
        Value::Array(arr) => {
            for item in arr {
                collect_json_ld_sponsors(item, page_url, last_checked, out);
            }
        }
        Value::Object(map) => {
            if let Some(graph) = map.get("@graph") {
                collect_json_ld_sponsors(graph, page_url, last_checked, out);
            }
            let type_label = map
                .get("@type")
                .map(json_ld_type_string)
                .unwrap_or_default();
            let type_lower = type_label.to_ascii_lowercase();
            let category = if type_lower.contains("podcast") {
                "podcast"
            } else if type_lower.contains("event") || type_lower.contains("hackathon") {
                "event"
            } else {
                "organization"
            };
            let entity_name =
                str_field(node, &["name", "alternateName"]).unwrap_or_else(|| page_url.to_string());
            let entity_url = str_field(node, &["url"]).unwrap_or_else(|| page_url.to_string());

            for field in ["sponsor", "funder"] {
                if let Some(val) = map.get(field) {
                    let confidence = if field == "sponsor" { 0.92 } else { 0.88 };
                    extract_sponsor_field(
                        val,
                        &entity_name,
                        &entity_url,
                        category,
                        confidence,
                        last_checked,
                        out,
                    );
                }
            }
        }
        _ => {}
    }
}

fn extract_sponsor_field(
    val: &Value,
    entity_name: &str,
    entity_url: &str,
    category: &str,
    confidence: f32,
    last_checked: &str,
    out: &mut Vec<SponsorHit>,
) {
    match val {
        Value::Array(arr) => {
            for entry in arr {
                extract_sponsor_field(
                    entry,
                    entity_name,
                    entity_url,
                    category,
                    confidence,
                    last_checked,
                    out,
                );
            }
        }
        Value::Object(_) => {
            let Some(name) = str_field(val, &["name", "legalName", "alternateName"]) else {
                return;
            };
            let evidence_url =
                str_field(val, &["url", "sameAs"]).unwrap_or_else(|| entity_url.to_string());
            out.push(SponsorHit {
                sponsor_name: name,
                sponsored_entity: entity_name.to_string(),
                evidence_url,
                amount_if_public: None,
                currency: None,
                category: category.to_string(),
                confidence,
                source: SponsorSignalSource::EventJsonLd,
                last_checked: last_checked.to_string(),
            });
        }
        Value::String(s) => {
            let name = s.trim();
            if !name.is_empty() {
                out.push(SponsorHit {
                    sponsor_name: name.to_string(),
                    sponsored_entity: entity_name.to_string(),
                    evidence_url: entity_url.to_string(),
                    amount_if_public: None,
                    currency: None,
                    category: category.to_string(),
                    confidence: (confidence - 0.1).max(0.5),
                    source: SponsorSignalSource::EventJsonLd,
                    last_checked: last_checked.to_string(),
                });
            }
        }
        _ => {}
    }
}

fn json_ld_type_string(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Array(arr) => arr
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(","),
        _ => String::new(),
    }
}

/// Discovers candidate `/sponsors` and `/partners` links on an HTML page.
#[must_use]
pub fn extract_sponsor_page_links(html: &str, base_url: &str) -> Vec<String> {
    const PATH_HINTS: &[&str] = &[
        "/sponsors",
        "/sponsor",
        "/partners",
        "/backers",
        "/supporters",
    ];
    let base = Url::parse(base_url.trim()).ok();
    let mut links = Vec::new();
    let mut seen = HashMap::<String, ()>::new();
    let mut rest = html;

    while let Some(idx) = rest.find("<a") {
        let after = &rest[idx..];
        let Some(end) = after.find('>') else {
            break;
        };
        let tag = &after[..end];
        rest = &after[end + 1..];
        let Some(href) = extract_attr(tag, "href") else {
            continue;
        };
        let trimmed = href.trim();
        let lower = trimmed.to_ascii_lowercase();
        if !PATH_HINTS.iter().any(|hint| lower.contains(hint)) {
            continue;
        }
        let resolved = if let Some(ref b) = base {
            b.join(trimmed).ok().map(|u| u.to_string())
        } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            Some(trimmed.to_string())
        } else {
            None
        };
        if let Some(url) = resolved
            && seen.insert(url.to_ascii_lowercase(), ()).is_none()
        {
            links.push(url);
        }
    }
    links
}

// =============================================================================
// 4. ProPublica Nonprofit Explorer v2 (IRS Form 990 foundation funders)
// =============================================================================

/// Builds a ProPublica Nonprofit Explorer API v2 search URL.
#[must_use]
pub fn build_propublica_nonprofits_url(query: &str) -> String {
    format!(
        "{PROPUBLICA_NONPROFITS_SEARCH_URL}?q={}",
        encode_param(query)
    )
}

/// Fetches foundation/nonprofit funder records from ProPublica Nonprofit Explorer v2.
pub async fn fetch_propublica_sponsors(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<SponsorHit>> {
    let url = build_propublica_nonprofits_url(query);
    let val: Value = fetch_json(fetcher, api_get(url), "propublica_990").await?;
    Ok(parse_propublica_sponsor_hits(
        &val,
        query,
        limit,
        last_checked,
    ))
}

/// Parses ProPublica Nonprofit Explorer v2 JSON into normalized [`SponsorHit`] records.
///
/// Filters out unrelated nonprofits (e.g. housing/estate orgs that share a loose substring)
/// by keeping organizations that either:
/// - carry a grantmaking/philanthropy NTEE code (`T*`),
/// - have strong token similarity to `sponsored_entity`, or
/// - have no NTEE code and carry an explicit grantmaker keyword in their name.
#[must_use]
pub fn parse_propublica_sponsor_hits(
    val: &Value,
    sponsored_entity: &str,
    limit: usize,
    last_checked: &str,
) -> Vec<SponsorHit> {
    let Some(arr) = val.get("organizations").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let name = str_field(item, &["name"])?;
            let ntee_code = str_field(item, &["ntee_code"]);
            if !is_relevant_propublica_org(&name, ntee_code.as_deref(), sponsored_entity) {
                return None;
            }
            let is_grantmaker_ntee = ntee_code
                .as_deref()
                .is_some_and(|c| c.starts_with('T') || c.starts_with('t'));
            let ein = str_field(item, &["strein", "ein"]).unwrap_or_default();
            let clean_ein: String = ein.chars().filter(char::is_ascii_digit).collect();
            let evidence_url = if clean_ein.is_empty() {
                "https://projects.propublica.org/nonprofits/".to_string()
            } else {
                format!("https://projects.propublica.org/nonprofits/organizations/{clean_ein}")
            };
            let amount_if_public = item
                .get("totrevenue")
                .or_else(|| item.get("totassets"))
                .and_then(Value::as_f64)
                .map(format_amount);
            let currency = amount_if_public.as_ref().map(|_| "USD".to_string());
            let confidence = if is_grantmaker_ntee { 0.82 } else { 0.78 };
            Some(SponsorHit {
                sponsor_name: name,
                sponsored_entity: sponsored_entity.to_string(),
                evidence_url,
                amount_if_public,
                currency,
                category: "foundation".to_string(),
                confidence,
                source: SponsorSignalSource::ProPublica990,
                last_checked: last_checked.to_string(),
            })
        })
        .take(limit.clamp(1, 100))
        .collect()
}

fn normalize_slug_candidate(query: &str) -> Option<String> {
    let trimmed = query.trim().trim_start_matches('@');
    if trimmed.is_empty() || trimmed.len() > 64 {
        return None;
    }
    let slug = trimmed
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-");
    if slug
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
    {
        Some(slug)
    } else {
        None
    }
}

fn normalize_github_handle_candidate(query: &str) -> Option<String> {
    let trimmed = query.trim().trim_start_matches('@');
    github_sponsors_url(trimmed).map(|_| trimmed.to_string())
}

fn is_relevant_propublica_org(name: &str, ntee_code: Option<&str>, query: &str) -> bool {
    let is_grantmaker_ntee = ntee_code
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .is_some_and(|c| c.starts_with('T') || c.starts_with('t'));
    if is_grantmaker_ntee {
        return true;
    }

    let name_lower = name.to_ascii_lowercase();
    let query_lower = query.trim().to_ascii_lowercase();
    let query_tokens: Vec<&str> = query_lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() >= 2)
        .collect();
    let name_tokens: Vec<&str> = name_lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() >= 2)
        .collect();

    if !query_tokens.is_empty() {
        let has_exact_token = query_tokens.iter().any(|qt| name_tokens.contains(qt));
        if has_exact_token {
            return true;
        }
        let has_strong_bigram = query_tokens.iter().filter(|qt| qt.len() >= 4).any(|qt| {
            name_tokens
                .iter()
                .filter(|nt| nt.len() >= 4)
                .any(|nt| bigram_dice_similarity(qt, nt) >= 0.65)
        });
        if has_strong_bigram {
            return true;
        }
    }

    if ntee_code.map(str::trim).is_none_or(str::is_empty) {
        const GRANTMAKER_KEYWORDS: &[&str] = &[
            "foundation",
            "grant",
            "endowment",
            "philanthrop",
            "charitable",
            "giving",
            "funder",
        ];
        if GRANTMAKER_KEYWORDS.iter().any(|kw| name_lower.contains(kw)) {
            return true;
        }
    }

    false
}

fn bigram_dice_similarity(a: &str, b: &str) -> f32 {
    if a.len() < 2 || b.len() < 2 {
        return 0.0;
    }
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let mut a_grams = HashMap::<(u8, u8), usize>::new();
    for pair in ab.windows(2) {
        *a_grams.entry((pair[0], pair[1])).or_insert(0) += 1;
    }
    let mut overlap = 0usize;
    for pair in bb.windows(2) {
        if let Some(count) = a_grams.get_mut(&(pair[0], pair[1]))
            && *count > 0
        {
            *count -= 1;
            overlap += 1;
        }
    }
    let total = (ab.len() - 1) + (bb.len() - 1);
    (2.0 * overlap as f32) / (total as f32)
}

// =============================================================================
// 5. Press / CFP search query builders
// =============================================================================

/// Builds targeted search dorks for press announcements and sponsorship prospectuses.
#[must_use]
pub fn build_sponsor_press_queries(entity_or_topic: &str) -> Vec<String> {
    let cleaned = truncate_chars(&strip_html_tags(entity_or_topic), 120);
    let q = cleaned.trim();
    if q.is_empty() {
        return Vec::new();
    }
    vec![
        format!("\"{q}\" \"proud sponsor\""),
        format!("\"{q}\" \"sponsored by\""),
        format!("\"{q}\" filetype:pdf \"sponsorship prospectus\""),
        format!("\"{q}\" \"call for sponsors\" OR \"become a sponsor\""),
    ]
}

// =============================================================================
// Deduplication, ranking & shared helpers
// =============================================================================

/// Deduplicates sponsor hits by `(sponsor_name, sponsored_entity, source)` and ranks by confidence.
#[must_use]
pub fn dedup_and_rank_sponsors(hits: Vec<SponsorHit>, limit: usize) -> Vec<SponsorHit> {
    let mut by_key = HashMap::<(String, String, SponsorSignalSource), usize>::new();
    let mut out: Vec<SponsorHit> = Vec::new();

    for hit in hits {
        let key = (
            hit.sponsor_name.trim().to_ascii_lowercase(),
            hit.sponsored_entity.trim().to_ascii_lowercase(),
            hit.source,
        );
        if key.0.is_empty() {
            continue;
        }
        if let Some(&idx) = by_key.get(&key) {
            let existing = &mut out[idx];
            if hit.confidence > existing.confidence {
                existing.confidence = hit.confidence;
                existing.evidence_url = hit.evidence_url;
            }
            if existing.amount_if_public.is_none() && hit.amount_if_public.is_some() {
                existing.amount_if_public = hit.amount_if_public;
                existing.currency = hit.currency;
            }
        } else {
            let idx = out.len();
            by_key.insert(key, idx);
            out.push(hit);
        }
    }

    out.sort_by(|a, b| {
        b.confidence
            .total_cmp(&a.confidence)
            .then_with(|| {
                b.amount_if_public
                    .is_some()
                    .cmp(&a.amount_if_public.is_some())
            })
            .then_with(|| a.sponsor_name.cmp(&b.sponsor_name))
    });
    if limit > 0 && out.len() > limit {
        out.truncate(limit);
    }
    out
}

fn is_challenge_or_auth(status: u16, lower_body: &str) -> bool {
    if matches!(status, 401 | 403 | 429) {
        return true;
    }
    const MARKERS: &[&str] = &[
        "captcha",
        "recaptcha",
        "hcaptcha",
        "turnstile",
        "cf-chl",
        "verify you are human",
    ];
    MARKERS.iter().any(|m| lower_body.contains(m))
}

fn default_last_checked() -> String {
    "unknown".to_string()
}

fn format_amount(val: f64) -> String {
    if (val - val.trunc()).abs() < f64::EPSILON {
        format!("{val:.0}")
    } else {
        format!("{val:.2}")
    }
}

fn str_field(obj: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(v) = obj.get(*key) {
            if let Some(s) = v.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            } else if let Some(n) = v.as_i64() {
                return Some(n.to_string());
            } else if let Some(u) = v.as_u64() {
                return Some(u.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[test]
    fn opencollective_graphql_payload_and_parser_work_zero_key() {
        let payload = build_opencollective_graphql_payload("rust-foundation", 10);
        assert_eq!(payload["variables"]["slug"], "rust-foundation");
        assert!(payload["query"].as_str().unwrap().contains("BACKER"));
        assert!(!OPENCOLLECTIVE_GRAPHQL_V2_URL.contains("/members/"));

        let resp = serde_json::json!({
            "data": {
                "account": {
                    "name": "Example Collective",
                    "slug": "example",
                    "members": {
                        "nodes": [{
                            "account": {
                                "name": "Acme Corp",
                                "slug": "acme-corp",
                                "website": "https://acme.example"
                            },
                            "totalDonations": { "value": 5000.0, "currency": "USD" }
                        }]
                    }
                }
            }
        });
        let hits = parse_opencollective_graphql(&resp, "example", 10, "2026-12-22");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].sponsor_name, "Acme Corp");
        assert_eq!(hits[0].amount_if_public.as_deref(), Some("5000"));
        assert_eq!(hits[0].currency.as_deref(), Some("USD"));
        assert_eq!(hits[0].source, SponsorSignalSource::OpenCollective);
    }

    #[test]
    fn github_sponsors_url_and_html_parser_avoid_graphql_api() {
        let url = github_sponsors_url("@octocat").expect("valid handle");
        assert_eq!(url, "https://github.com/sponsors/octocat");
        assert!(!url.contains("api.github.com"));
        assert!(github_sponsors_url("bad/handle").is_none());

        let html = r#"
            <div>
              <img alt="@acme-sponsor" src="https://avatars.githubusercontent.com/u/1" />
              <img alt="@octocat" src="https://avatars.githubusercontent.com/u/2" />
            </div>
        "#;
        let hits = parse_github_sponsors_html(html, "octocat", &url, "2026-12-22");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].sponsor_name, "acme-sponsor");
        assert_eq!(hits[0].source, SponsorSignalSource::GitHubSponsors);
    }

    #[test]
    fn event_json_ld_extracts_sponsors_funders_and_links() {
        let html = r#"
            <html><head>
            <script type="application/ld+json">
            {
              "@context": "https://schema.org",
              "@graph": [{
                "@type": "Event",
                "name": "Global Rust Conf",
                "url": "https://rustconf.example",
                "sponsor": [{"@type": "Organization", "name": "CloudCo", "url": "https://cloudco.example"}],
                "funder": {"@type": "Organization", "name": "Open Foundation"}
              }]
            }
            </script>
            </head><body>
              <a href="/sponsors">Sponsors</a>
              <a href="/partners/2026">Partners</a>
              <a href="/about">About</a>
            </body></html>
        "#;
        let hits = extract_event_json_ld_sponsors(html, "https://rustconf.example", "2026-12-22");
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().any(|h| h.sponsor_name == "CloudCo"));
        assert!(hits.iter().any(|h| h.sponsor_name == "Open Foundation"));

        let links = extract_sponsor_page_links(html, "https://rustconf.example");
        assert_eq!(
            links,
            vec![
                "https://rustconf.example/sponsors".to_string(),
                "https://rustconf.example/partners/2026".to_string()
            ]
        );
    }

    #[test]
    fn propublica_and_press_queries_and_dedup_work() {
        let pp_url = build_propublica_nonprofits_url("open source");
        assert!(pp_url.contains("projects.propublica.org/nonprofits/api/v2/search.json"));
        let pp_json = serde_json::json!({
            "organizations": [{
                "name": "Example Science Foundation",
                "strein": "12-3456789",
                "totrevenue": 1250000.0
            }]
        });
        let hits = parse_propublica_sponsor_hits(&pp_json, "rust", 5, "2026-12-22");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].currency.as_deref(), Some("USD"));

        let queries = build_sponsor_press_queries("RustConf");
        assert!(queries.iter().any(|q| q.contains("\"proud sponsor\"")));
        assert!(queries.iter().any(|q| q.contains("\"sponsored by\"")));
        assert!(
            queries
                .iter()
                .any(|q| q.contains("filetype:pdf \"sponsorship prospectus\""))
        );

        let dup = SponsorHit {
            sponsor_name: "Example Science Foundation".to_string(),
            sponsored_entity: "rust".to_string(),
            evidence_url: "https://example.org".to_string(),
            amount_if_public: None,
            currency: None,
            category: "foundation".to_string(),
            confidence: 0.90,
            source: SponsorSignalSource::ProPublica990,
            last_checked: "2026-12-22".to_string(),
        };
        let ranked = dedup_and_rank_sponsors(vec![hits[0].clone(), dup], 10);
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].amount_if_public.as_deref(), Some("1250000"));
        assert!((ranked[0].confidence - 0.90).abs() < 1e-6);
    }

    #[tokio::test]
    async fn discover_sponsors_aggregates_zero_key_sources() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "api.opencollective.com/graphql/v2",
                    r#"{"data":{"account":{"name":"Demo","slug":"demo","members":{"nodes":[{"account":{"name":"SponsorA","slug":"sponsor-a"},"totalDonations":{"value":2500,"currency":"USD"}}]}}}}"#,
                )
                .with_html(
                    "github.com/sponsors/demo",
                    r#"<img alt="@SponsorB" src="x" />"#,
                )
                .with_json(
                    "projects.propublica.org/nonprofits/api/v2",
                    r#"{"organizations":[{"name":"GrantorOrg","ein":123456789}]}"#,
                ),
        );
        let mut q = SponsorsQuery::new("demo");
        q.opencollective_slug = Some("demo".to_string());
        q.github_handles = vec!["demo".to_string()];
        q.last_checked = "2026-12-22".to_string();
        let report = discover_sponsors(mock, q).await.expect("discover sponsors");
        assert!(report.hits.len() >= 3);
        assert!(!report.press_queries.is_empty());
    }

    #[test]
    fn propublica_filters_unrelated_non_grantmakers_and_keeps_ntee_t() {
        let pp_json = serde_json::json!({
            "organizations": [
                { "name": "Webark Estates", "ein": 111111111 },
                { "name": "Random Housing Corp", "ein": 222222222, "ntee_code": "L20" },
                { "name": "Open Web Philanthropy", "ein": 333333333, "ntee_code": "T20" },
                { "name": "Webpack JS Collective", "ein": 444444444, "ntee_code": "U41" }
            ]
        });
        let hits = parse_propublica_sponsor_hits(&pp_json, "webpack", 10, "2026-12-26");
        let names: Vec<&str> = hits.iter().map(|h| h.sponsor_name.as_str()).collect();
        assert!(!names.contains(&"Webark Estates"));
        assert!(!names.contains(&"Random Housing Corp"));
        assert!(names.contains(&"Open Web Philanthropy"));
        assert!(names.contains(&"Webpack JS Collective"));
    }

    #[tokio::test]
    async fn discover_sponsors_auto_probes_oc_and_gh_on_bare_query() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "api.opencollective.com/graphql/v2",
                    r#"{"data":{"account":{"name":"Webpack","slug":"webpack","members":{"nodes":[{"account":{"name":"BackerOne","slug":"backer-one"},"totalDonations":{"value":1000,"currency":"USD"}}]}}}}"#,
                )
                .with_html(
                    "github.com/sponsors/webpack",
                    r#"<img alt="@GhBacker" src="x" />"#,
                )
                .with_json(
                    "projects.propublica.org/nonprofits/api/v2",
                    r#"{"organizations":[{"name":"Webark Estates","ein":111111111}]}"#,
                ),
        );
        let q = SponsorsQuery::new("webpack");
        let report = discover_sponsors(mock, q).await.expect("auto probe");
        assert!(report.hits.iter().any(|h| h.sponsor_name == "BackerOne"));
        assert!(report.hits.iter().any(|h| h.sponsor_name == "GhBacker"));
        assert!(
            !report
                .hits
                .iter()
                .any(|h| h.sponsor_name == "Webark Estates")
        );
    }
}

#![forbid(unsafe_code)]
//! Global startup funding, grants, awarded R&D precedent, launch directories,
//! `[profile]` eligibility scoring, and RFC 5545 `.ics` calendar export.
//!
//! Zero mandatory API keys. Zero CAPTCHA/F6S/WAF bypasses.
//!
//! ## Attribution
//! - Curated launch directories and startup credit references credit
//!   `curated launch directory catalog` and `curated startup credits catalog` under **CC BY 4.0**.
//! - Live government funding & R&D precedent adapters query official public APIs
//!   and RSS feeds directly without scraping gated portals.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    api_get, api_post_json, elapsed_ms, encode_param, error_to_diagnostic, fetch_json, fetch_text,
    parse_feed_entries, strip_html_tags, truncate_chars,
};

/// Mode split for `bs startups --mode <mode>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupMode {
    /// YC directory, Show HN, and Product Hunt launches.
    #[default]
    Launches,
    /// Open grants, SBIR/STTR, public funding calls, and RSS grant feeds.
    Funding,
    /// Historical awarded R&D grants, nonprofit Form 990 filings, and funder precedent.
    Funded,
    /// Curated permissive launch directories and accelerator index.
    Launch,
}

impl StartupMode {
    /// Returns the canonical lowercase CLI/JSON slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Launches => "launches",
            Self::Funding => "funding",
            Self::Funded => "funded",
            Self::Launch => "launch",
        }
    }
}

impl std::str::FromStr for StartupMode {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "launches" => Ok(Self::Launches),
            "funding" | "grants" => Ok(Self::Funding),
            "funded" | "precedent" | "awards" => Ok(Self::Funded),
            "launch" | "directories" | "dirs" => Ok(Self::Launch),
            other => Err(SocialError::InvalidInput(format!(
                "unknown startup mode '{other}' (expected launches|funding|funded|launch)"
            ))),
        }
    }
}

/// Confidence rating for normalized funding data extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfidenceLevel {
    /// Derived from a partial feed, inferred field, or defensive fallback parse.
    Low,
    /// Derived from a structured API with some missing optional fields.
    Medium,
    /// Derived directly from an authoritative official public API response.
    High,
}

impl ConfidenceLevel {
    /// Returns the canonical lowercase slug (`"high"`, `"medium"`, `"low"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}

/// Normalized global funding, grant, R&D precedent, or accelerator opportunity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FundingOpportunity {
    /// Program, solicitation, award, or directory title.
    pub title: String,
    /// Administering agency, foundation, or funder name.
    pub funder: Option<String>,
    /// ISO-3166 alpha-2 country code or country name (e.g. `"US"`, `"EU"`, `"JP"`).
    pub country: Option<String>,
    /// Broader geographic region (e.g. `"North America"`, `"Europe"`, `"APAC"`, `"Global"`).
    pub region: Option<String>,
    /// Normalized program classification (`"grant"`, `"sbir"`, `"r_and_d"`, `"awarded_precedent"`, `"nonprofit_990"`, `"funder"`, `"accelerator"`).
    pub program_type: String,
    /// Target startup stage (e.g. `"pre_seed"`, `"seed"`, `"series_a"`, `"growth"`, `"any"`).
    pub stage: Option<String>,
    /// Eligible applicant entity type (e.g. `"startup"`, `"sme"`, `"nonprofit"`, `"academic"`).
    pub entity_type: Option<String>,
    /// Whether funding is non-dilutive / equity-free (`None` if unknown).
    pub equity_free: Option<bool>,
    /// Sector or technology tags.
    #[serde(default)]
    pub sector: Vec<String>,
    /// Minimum award or check amount when published.
    pub amount_min: Option<f64>,
    /// Maximum award or check amount when published.
    pub amount_max: Option<f64>,
    /// ISO-4217 currency code (e.g. `"USD"`, `"EUR"`, `"JPY"`, `"SEK"`, `"GBP"`).
    pub currency: Option<String>,
    /// Application deadline in ISO-8601 date/datetime format when known.
    pub deadline: Option<String>,
    /// Whether the opportunity appears open for submissions right now.
    pub open_now: bool,
    /// Adapter or source slug (e.g. `"grants_gov"`, `"sbir"`, `"eu_sedia"`, `"jgrants"`).
    pub source: String,
    /// Authoritative source URL.
    pub source_url: String,
    /// Short plain-text summary.
    #[serde(default)]
    pub summary: String,
    /// Date/timestamp when this record was fetched or last verified (RFC-3339 or `YYYY-MM-DD`).
    pub last_checked: String,
    /// Extraction confidence level.
    pub confidence: ConfidenceLevel,
}

/// Tier 1 live zero-key funding adapters (`--mode funding`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FundingSource {
    /// US Grants.gov (`POST api.grants.gov/v1/api/search2`).
    GrantsGov,
    /// US SBIR.gov open solicitations.
    Sbir,
    /// EU Funding & Tenders Portal (`SEDIA` public search API).
    EuSedia,
    /// Japan jGrants public subsidy API (`acceptance=1`, keyword >= 2 chars).
    JGrants,
    /// Sweden Vinnova calls API.
    Vinnova,
    /// France Aides-territoires public aids API.
    AidesTerritoires,
    /// Germany Förderdatenbank RSS feed.
    FoerderdatenbankRss,
    /// Australia GrantConnect RSS feed.
    GrantConnectRss,
    /// Netherlands RVO.nl subsidies RSS feed.
    RvoRss,
}

impl FundingSource {
    /// All built-in Tier 1 live funding sources.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::GrantsGov,
            Self::Sbir,
            Self::EuSedia,
            Self::JGrants,
            Self::Vinnova,
            Self::AidesTerritoires,
            Self::FoerderdatenbankRss,
            Self::GrantConnectRss,
            Self::RvoRss,
        ]
    }

    /// Returns the canonical source slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GrantsGov => "grants_gov",
            Self::Sbir => "sbir",
            Self::EuSedia => "eu_sedia",
            Self::JGrants => "jgrants",
            Self::Vinnova => "vinnova",
            Self::AidesTerritoires => "aides_territoires",
            Self::FoerderdatenbankRss => "foerderdatenbank_rss",
            Self::GrantConnectRss => "grantconnect_rss",
            Self::RvoRss => "rvo_rss",
        }
    }
}

/// Tier 1B awarded R&D / funder precedent adapters (`--mode funded`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FundedSource {
    /// US National Science Foundation awards API.
    Nsf,
    /// US NIH RePORTER v2 projects search API.
    NihReporter,
    /// UK Research and Innovation Gateway to Research (GtR) API.
    UkriGtr,
    /// ProPublica Nonprofit Explorer API v2 (IRS Form 990 vetting).
    ProPublicaNonprofits,
    /// World Bank projects API.
    WorldBank,
    /// OpenAlex funders directory API.
    OpenAlexFunders,
    /// Crossref funders API.
    CrossrefFunders,
}

impl FundedSource {
    /// All built-in Tier 1B awarded R&D / funder precedent sources.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::Nsf,
            Self::NihReporter,
            Self::UkriGtr,
            Self::ProPublicaNonprofits,
            Self::WorldBank,
            Self::OpenAlexFunders,
            Self::CrossrefFunders,
        ]
    }

    /// Returns the canonical source slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nsf => "nsf",
            Self::NihReporter => "nih_reporter",
            Self::UkriGtr => "ukri_gtr",
            Self::ProPublicaNonprofits => "propublica_nonprofits",
            Self::WorldBank => "world_bank",
            Self::OpenAlexFunders => "openalex_funders",
            Self::CrossrefFunders => "crossref_funders",
        }
    }
}

/// Query parameters for live funding / grant searches (`--mode funding`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FundingQuery {
    /// Keyword or sector query.
    pub query: String,
    /// Optional country filter (ISO-2 or name).
    pub country: Option<String>,
    /// Filter to open opportunities only.
    #[serde(default)]
    pub open_only: bool,
    /// Filter to equity-free opportunities only.
    #[serde(default)]
    pub equity_free_only: bool,
    /// Specific Tier 1 sources (defaults to all).
    #[serde(default)]
    pub sources: Vec<FundingSource>,
    /// Maximum items per source (clamped 1..=50).
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Reference date/timestamp stamped into `last_checked` (defaults to current UTC date if empty).
    #[serde(default)]
    pub last_checked: String,
}

const fn default_limit() -> usize {
    15
}

impl FundingQuery {
    /// Creates a new funding query across all Tier 1 sources.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            country: None,
            open_only: false,
            equity_free_only: false,
            sources: FundingSource::all(),
            limit: 15,
            last_checked: default_last_checked(),
        }
    }
}

/// Query parameters for awarded R&D / funder precedent searches (`--mode funded`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FundedQuery {
    /// Topic, agency, or organization keyword.
    pub query: String,
    /// Specific Tier 1B sources (defaults to all).
    #[serde(default)]
    pub sources: Vec<FundedSource>,
    /// Maximum items per source (clamped 1..=50).
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Reference date/timestamp stamped into `last_checked`.
    #[serde(default)]
    pub last_checked: String,
}

impl FundedQuery {
    /// Creates a new awarded R&D / funder precedent query across all Tier 1B sources.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            sources: FundedSource::all(),
            limit: 15,
            last_checked: default_last_checked(),
        }
    }
}

/// Searches Tier 1 live zero-key funding sources concurrently.
pub async fn search_funding(
    fetcher: Arc<dyn Fetcher>,
    query: FundingQuery,
) -> SocialResult<SocialSearchResponse<FundingOpportunity>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let limit = query.limit.clamp(1, 50);
    let checked = if query.last_checked.trim().is_empty() {
        default_last_checked()
    } else {
        query.last_checked.clone()
    };
    let sources = if query.sources.is_empty() {
        FundingSource::all()
    } else {
        query.sources.clone()
    };

    let mut set: JoinSet<(&'static str, SocialResult<Vec<FundingOpportunity>>)> = JoinSet::new();
    for src in sources {
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        let lc = checked.clone();
        let slug = src.as_str();
        match src {
            FundingSource::GrantsGov => {
                set.spawn(async move { (slug, fetch_grants_gov(&*f, &q, limit, &lc).await) });
            }
            FundingSource::Sbir => {
                set.spawn(async move { (slug, fetch_sbir(&*f, &q, limit, &lc).await) });
            }
            FundingSource::EuSedia => {
                set.spawn(async move { (slug, fetch_eu_sedia(&*f, &q, limit, &lc).await) });
            }
            FundingSource::JGrants => {
                set.spawn(async move { (slug, fetch_jgrants(&*f, &q, limit, &lc).await) });
            }
            FundingSource::Vinnova => {
                set.spawn(async move { (slug, fetch_vinnova(&*f, &q, limit, &lc).await) });
            }
            FundingSource::AidesTerritoires => {
                set.spawn(
                    async move { (slug, fetch_aides_territoires(&*f, &q, limit, &lc).await) },
                );
            }
            FundingSource::FoerderdatenbankRss => {
                set.spawn(async move {
                    (
                        slug,
                        fetch_rss_funding(
                            &*f,
                            "https://www.foerderdatenbank.de/SiteGlobals/Functions/RSSFeed/DE/RSSNewsfeed/RSSNewsfeed.xml",
                            slug,
                            "DE",
                            "Europe",
                            "EUR",
                            "Förderdatenbank (BMWK)",
                            &q,
                            limit,
                            &lc,
                        )
                        .await,
                    )
                });
            }
            FundingSource::GrantConnectRss => {
                set.spawn(async move {
                    (
                        slug,
                        fetch_rss_funding(
                            &*f,
                            "https://www.grants.gov.au/RSS/Go",
                            slug,
                            "AU",
                            "APAC",
                            "AUD",
                            "GrantConnect (Australia)",
                            &q,
                            limit,
                            &lc,
                        )
                        .await,
                    )
                });
            }
            FundingSource::RvoRss => {
                set.spawn(async move {
                    (
                        slug,
                        fetch_rss_funding(
                            &*f,
                            "https://www.rvo.nl/onderwerpen/subsidies/rss",
                            slug,
                            "NL",
                            "Europe",
                            "EUR",
                            "RVO.nl (Netherlands)",
                            &q,
                            limit,
                            &lc,
                        )
                        .await,
                    )
                });
            }
        }
    }

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_src, Ok(batch))) => items.extend(batch),
            Ok((src, Err(err))) => warnings.push(error_to_diagnostic(src, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "funding".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    let items = filter_opportunities(
        items,
        query.country.as_deref(),
        query.open_only,
        query.equity_free_only,
    );

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Searches Tier 1B awarded R&D grants, Form 990 nonprofits, and funder precedent concurrently.
pub async fn search_funded_precedents(
    fetcher: Arc<dyn Fetcher>,
    query: FundedQuery,
) -> SocialResult<SocialSearchResponse<FundingOpportunity>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let limit = query.limit.clamp(1, 50);
    let checked = if query.last_checked.trim().is_empty() {
        default_last_checked()
    } else {
        query.last_checked.clone()
    };
    let sources = if query.sources.is_empty() {
        FundedSource::all()
    } else {
        query.sources.clone()
    };

    let mut set: JoinSet<(&'static str, SocialResult<Vec<FundingOpportunity>>)> = JoinSet::new();
    for src in sources {
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        let lc = checked.clone();
        let slug = src.as_str();
        match src {
            FundedSource::Nsf => {
                set.spawn(async move { (slug, fetch_nsf(&*f, &q, limit, &lc).await) });
            }
            FundedSource::NihReporter => {
                set.spawn(async move { (slug, fetch_nih_reporter(&*f, &q, limit, &lc).await) });
            }
            FundedSource::UkriGtr => {
                set.spawn(async move { (slug, fetch_ukri_gtr(&*f, &q, limit, &lc).await) });
            }
            FundedSource::ProPublicaNonprofits => {
                set.spawn(
                    async move { (slug, fetch_propublica_nonprofits(&*f, &q, limit, &lc).await) },
                );
            }
            FundedSource::WorldBank => {
                set.spawn(async move { (slug, fetch_worldbank(&*f, &q, limit, &lc).await) });
            }
            FundedSource::OpenAlexFunders => {
                set.spawn(async move { (slug, fetch_openalex_funders(&*f, &q, limit, &lc).await) });
            }
            FundedSource::CrossrefFunders => {
                set.spawn(async move { (slug, fetch_crossref_funders(&*f, &q, limit, &lc).await) });
            }
        }
    }

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_src, Ok(batch))) => items.extend(batch),
            Ok((src, Err(err))) => warnings.push(error_to_diagnostic(src, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "funded".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Applies common country, open-now, and equity-free filters to funding opportunities.
#[must_use]
pub fn filter_opportunities(
    items: Vec<FundingOpportunity>,
    country: Option<&str>,
    open_only: bool,
    equity_free_only: bool,
) -> Vec<FundingOpportunity> {
    let country_needle = country
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    items
        .into_iter()
        .filter(|item| {
            if open_only && !item.open_now {
                return false;
            }
            if equity_free_only && item.equity_free != Some(true) {
                return false;
            }
            if let Some(ref cn) = country_needle {
                let c_match = item
                    .country
                    .as_deref()
                    .is_some_and(|c| c.to_ascii_lowercase().contains(cn));
                let r_match = item
                    .region
                    .as_deref()
                    .is_some_and(|r| r.to_ascii_lowercase().contains(cn));
                if !c_match && !r_match {
                    return false;
                }
            }
            true
        })
        .collect()
}

// =============================================================================
// Tier 1 live zero-key funding adapters
// =============================================================================

async fn fetch_grants_gov(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let payload = serde_json::json!({
        "rows": limit,
        "keyword": query,
        "oppStatuses": "posted|forecasted"
    });
    let body = serde_json::to_vec(&payload).map_err(|e| SocialError::Parse {
        source_name: "grants_gov".to_string(),
        detail: e.to_string(),
    })?;
    let req = api_post_json("https://api.grants.gov/v1/api/search2", body);
    let val: serde_json::Value = fetch_json(fetcher, req, "grants_gov").await?;
    Ok(parse_grants_gov(&val, limit, last_checked))
}

/// Parses US `Grants.gov` `search2` JSON defensively.
#[must_use]
pub fn parse_grants_gov(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let hits = val
        .get("data")
        .and_then(|d| d.get("oppHits"))
        .or_else(|| val.get("oppHits"))
        .and_then(serde_json::Value::as_array);
    let Some(hits) = hits else {
        return Vec::new();
    };
    hits.iter()
        .take(limit)
        .filter_map(|h| {
            let title = str_field(h, &["title", "oppTitle"])?;
            let id = str_field(h, &["id", "number"]).unwrap_or_default();
            let status = str_field(h, &["oppStatus"])
                .unwrap_or_default()
                .to_ascii_lowercase();
            let open_now =
                status.is_empty() || status.contains("posted") || status.contains("open");
            let source_url = if !id.is_empty() {
                format!("https://www.grants.gov/search-results-detail/{id}")
            } else {
                "https://www.grants.gov/search-grants".to_string()
            };
            Some(FundingOpportunity {
                title,
                funder: str_field(h, &["agencyName", "agencyCode"]),
                country: Some("US".to_string()),
                region: Some("North America".to_string()),
                program_type: "grant".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("nonprofit_or_sme".to_string()),
                equity_free: Some(true),
                sector: Vec::new(),
                amount_min: num_field(h, &["awardFloor"]),
                amount_max: num_field(h, &["awardCeiling"]),
                currency: Some("USD".to_string()),
                deadline: str_field(h, &["closeDate"]),
                open_now,
                source: "grants_gov".to_string(),
                source_url,
                summary: str_field(h, &["synopsis", "description"]).unwrap_or_default(),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_sbir(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let url = format!(
        "https://api.www.sbir.gov/public/api/solicitations?keyword={}&open=1&rows={limit}",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "sbir").await?;
    Ok(parse_sbir_solicitations(&val, limit, last_checked))
}

/// Parses US `SBIR.gov` solicitations JSON.
#[must_use]
pub fn parse_sbir_solicitations(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let arr = val
        .as_array()
        .or_else(|| {
            val.get("solicitations")
                .and_then(serde_json::Value::as_array)
        })
        .or_else(|| val.get("results").and_then(serde_json::Value::as_array));
    let Some(arr) = arr else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let title = str_field(item, &["solicitation_title", "title"])?;
            let status = str_field(item, &["current_status"])
                .unwrap_or_default()
                .to_ascii_lowercase();
            let open_now = status.is_empty() || status.contains("open");
            let source_url = str_field(
                item,
                &["solicitation_agency_url", "sbir_solicitation_link", "url"],
            )
            .unwrap_or_else(|| "https://www.sbir.gov/solicitations".to_string());
            let mut sector = Vec::new();
            if let Some(branch) = str_field(item, &["branch"]) {
                sector.push(branch);
            }
            Some(FundingOpportunity {
                title,
                funder: str_field(item, &["agency", "agency_name"]),
                country: Some("US".to_string()),
                region: Some("North America".to_string()),
                program_type: "sbir".to_string(),
                stage: str_field(item, &["phase"]).or_else(|| Some("seed".to_string())),
                entity_type: Some("startup".to_string()),
                equity_free: Some(true),
                sector,
                amount_min: None,
                amount_max: None,
                currency: Some("USD".to_string()),
                deadline: str_field(item, &["close_date", "application_due_date"]),
                open_now,
                source: "sbir".to_string(),
                source_url,
                summary: truncate_chars(
                    &strip_html_tags(
                        &str_field(item, &["program_description", "summary"]).unwrap_or_default(),
                    ),
                    280,
                ),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_eu_sedia(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    // Public EU Funding & Tenders search portal uses the literal portal ID "SEDIA" (no user API key).
    let url = format!(
        "https://api.tech.ec.europa.eu/search-api/prod/rest/search?apiKey=SEDIA&text={}&pageSize={limit}&pageNumber=1",
        encode_param(query)
    );
    let body = serde_json::to_vec(&serde_json::json!({})).unwrap_or_default();
    let val: serde_json::Value = fetch_json(fetcher, api_post_json(url, body), "eu_sedia").await?;
    Ok(parse_eu_sedia(&val, limit, last_checked))
}

/// Defensively parses EU Funding & Tenders `SEDIA` search responses.
#[must_use]
pub fn parse_eu_sedia(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let Some(results) = val.get("results").and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    results
        .iter()
        .take(limit)
        .filter_map(|item| {
            let meta = item.get("metadata");
            let title = meta
                .and_then(|m| first_array_str(m, "title"))
                .or_else(|| str_field(item, &["title", "summary"]))?;
            let url = str_field(item, &["url"])
                .or_else(|| meta.and_then(|m| first_array_str(m, "url")))
                .unwrap_or_else(|| {
                    "https://ec.europa.eu/info/funding-tenders/opportunities/portal/".to_string()
                });
            let deadline = meta
                .and_then(|m| first_array_str(m, "deadlineDate"))
                .or_else(|| str_field(item, &["deadlineDate"]));
            let status = meta
                .and_then(|m| first_array_str(m, "status"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            let open_now = status.is_empty()
                || status.contains("31094502") // EU portal code: open for submission
                || status.contains("open")
                || status.contains("forthcoming");
            let summary = meta
                .and_then(|m| first_array_str(m, "description"))
                .or_else(|| str_field(item, &["content", "summary"]))
                .map(|s| truncate_chars(&strip_html_tags(&s), 280))
                .unwrap_or_default();
            let funder = meta
                .and_then(|m| first_array_str(m, "frameworkProgramme"))
                .or_else(|| Some("European Commission".to_string()));
            Some(FundingOpportunity {
                title,
                funder,
                country: Some("EU".to_string()),
                region: Some("Europe".to_string()),
                program_type: "grant".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("startup".to_string()),
                equity_free: Some(true),
                sector: Vec::new(),
                amount_min: None,
                amount_max: None,
                currency: Some("EUR".to_string()),
                deadline,
                open_now,
                source: "eu_sedia".to_string(),
                source_url: url,
                summary,
                last_checked: last_checked.to_string(),
                confidence: if meta.is_some() {
                    ConfidenceLevel::Medium
                } else {
                    ConfidenceLevel::Low
                },
            })
        })
        .collect()
}

async fn fetch_jgrants(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    // Japan jGrants API requires keyword length >= 2 characters.
    if query.trim().chars().count() < 2 {
        return Err(SocialError::InvalidInput(
            "jGrants requires keyword length >= 2 characters".to_string(),
        ));
    }
    let url = format!(
        "https://api.jgrants-portal.go.jp/exp/v1/public/subsidies?keyword={}&sort=created_date&order=DESC&acceptance=1",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "jgrants").await?;
    Ok(parse_jgrants(&val, limit, last_checked))
}

/// Parses Japan `jGrants` public subsidy API JSON.
#[must_use]
pub fn parse_jgrants(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let arr = val
        .get("result")
        .and_then(serde_json::Value::as_array)
        .or_else(|| val.as_array());
    let Some(arr) = arr else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let title = str_field(item, &["title", "name"])?;
            let id = str_field(item, &["id"]).unwrap_or_default();
            let source_url = str_field(item, &["front_subsidy_detail_page_url", "url"])
                .unwrap_or_else(|| {
                    if id.is_empty() {
                        "https://www.jgrants-portal.go.jp/".to_string()
                    } else {
                        format!("https://www.jgrants-portal.go.jp/subsidy/{id}")
                    }
                });
            Some(FundingOpportunity {
                title,
                funder: str_field(item, &["target_area_search", "institution"]),
                country: Some("JP".to_string()),
                region: Some("APAC".to_string()),
                program_type: "grant".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("sme".to_string()),
                equity_free: Some(true),
                sector: str_field(item, &["industry"]).into_iter().collect(),
                amount_min: None,
                amount_max: num_field(item, &["subsidy_max_limit"]),
                currency: Some("JPY".to_string()),
                deadline: str_field(item, &["acceptance_end_datetime"]),
                open_now: true,
                source: "jgrants".to_string(),
                source_url,
                summary: truncate_chars(
                    &strip_html_tags(
                        &str_field(item, &["detail", "target_number_of_employees"])
                            .unwrap_or_default(),
                    ),
                    280,
                ),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_vinnova(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let url = format!(
        "https://api.vinnova.se/utlysningar/v1/utlysningar?search={}",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "vinnova").await?;
    Ok(parse_vinnova(&val, limit, last_checked))
}

/// Parses Sweden `Vinnova` calls API JSON.
#[must_use]
pub fn parse_vinnova(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let arr = val
        .as_array()
        .or_else(|| val.get("utlysningar").and_then(serde_json::Value::as_array))
        .or_else(|| val.get("items").and_then(serde_json::Value::as_array));
    let Some(arr) = arr else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let title = str_field(item, &["TitelEng", "Titel", "title"])?;
            let status = str_field(item, &["Status", "status"])
                .unwrap_or_default()
                .to_ascii_lowercase();
            let open_now = status.is_empty()
                || status.contains("öppen")
                || status.contains("open")
                || status.contains("pågående");
            let source_url = str_field(item, &["Lank", "url"])
                .unwrap_or_else(|| "https://www.vinnova.se/en/calls-for-proposals/".to_string());
            Some(FundingOpportunity {
                title,
                funder: Some("Vinnova".to_string()),
                country: Some("SE".to_string()),
                region: Some("Europe".to_string()),
                program_type: "r_and_d".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("startup".to_string()),
                equity_free: Some(true),
                sector: Vec::new(),
                amount_min: None,
                amount_max: num_field(item, &["Budget", "budget"]),
                currency: Some("SEK".to_string()),
                deadline: str_field(item, &["Stangningsdatum", "deadline"]),
                open_now,
                source: "vinnova".to_string(),
                source_url,
                summary: truncate_chars(
                    &strip_html_tags(
                        &str_field(item, &["BeskrivningEng", "Beskrivning", "description"])
                            .unwrap_or_default(),
                    ),
                    280,
                ),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_aides_territoires(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let url = format!(
        "https://aides-territoires.beta.gouv.fr/api/aids/?text={}&targeted_audiences=private_sector&page_size={limit}",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "aides_territoires").await?;
    Ok(parse_aides_territoires(&val, limit, last_checked))
}

/// Parses France `Aides-territoires` API JSON.
#[must_use]
pub fn parse_aides_territoires(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let arr = val
        .get("results")
        .and_then(serde_json::Value::as_array)
        .or_else(|| val.as_array());
    let Some(arr) = arr else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let title = str_field(item, &["name", "title"])?;
            let source_url = str_field(item, &["url", "origin_url"])
                .unwrap_or_else(|| "https://aides-territoires.beta.gouv.fr/".to_string());
            let funder = item
                .get("financers")
                .and_then(serde_json::Value::as_array)
                .and_then(|a| a.first())
                .and_then(serde_json::Value::as_str)
                .map(str::to_string);
            Some(FundingOpportunity {
                title,
                funder,
                country: Some("FR".to_string()),
                region: Some("Europe".to_string()),
                program_type: "grant".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("sme".to_string()),
                equity_free: Some(true),
                sector: Vec::new(),
                amount_min: None,
                amount_max: None,
                currency: Some("EUR".to_string()),
                deadline: str_field(item, &["submission_deadline"]),
                open_now: true,
                source: "aides_territoires".to_string(),
                source_url,
                summary: truncate_chars(
                    &strip_html_tags(
                        &str_field(item, &["description", "short_title"]).unwrap_or_default(),
                    ),
                    280,
                ),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
async fn fetch_rss_funding(
    fetcher: &dyn Fetcher,
    feed_url: &str,
    source: &str,
    country: &str,
    region: &str,
    currency: &str,
    funder: &str,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let xml = fetch_text(fetcher, api_get(feed_url), source).await?;
    Ok(parse_rss_funding(
        &xml,
        source,
        country,
        region,
        currency,
        funder,
        query,
        limit,
        last_checked,
    ))
}

/// Parses RSS/Atom funding feeds (DE Förderdatenbank, AU GrantConnect, NL RVO.nl).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn parse_rss_funding(
    xml: &str,
    source: &str,
    country: &str,
    region: &str,
    currency: &str,
    funder: &str,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let needle = query.trim().to_ascii_lowercase();
    parse_feed_entries(xml, source)
        .into_iter()
        .filter(|e| {
            needle.is_empty()
                || e.title.to_ascii_lowercase().contains(&needle)
                || e.summary.to_ascii_lowercase().contains(&needle)
        })
        .take(limit)
        .map(|e| FundingOpportunity {
            title: e.title,
            funder: Some(funder.to_string()),
            country: Some(country.to_string()),
            region: Some(region.to_string()),
            program_type: "grant".to_string(),
            stage: Some("any".to_string()),
            entity_type: Some("sme".to_string()),
            equity_free: Some(true),
            sector: Vec::new(),
            amount_min: None,
            amount_max: None,
            currency: Some(currency.to_string()),
            deadline: e.published,
            open_now: true,
            source: source.to_string(),
            source_url: e.url,
            summary: e.summary,
            last_checked: last_checked.to_string(),
            confidence: ConfidenceLevel::Medium,
        })
        .collect()
}

// =============================================================================
// Tier 1B awarded R&D / funder precedent adapters (`--mode funded`)
// =============================================================================

async fn fetch_nsf(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let url = format!(
        "https://api.nsf.gov/services/v1/awards.json?keyword={}&rpp={limit}",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "nsf").await?;
    Ok(parse_nsf_awards(&val, limit, last_checked))
}

/// Parses US NSF Awards API JSON.
#[must_use]
pub fn parse_nsf_awards(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let arr = val
        .get("response")
        .and_then(|r| r.get("award"))
        .and_then(serde_json::Value::as_array);
    let Some(arr) = arr else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let title = str_field(item, &["title"])?;
            let id = str_field(item, &["id"]).unwrap_or_default();
            let amt = num_field(item, &["fundsObligatedAmt", "estimatedTotalAmt"]);
            let url = if id.is_empty() {
                "https://www.nsf.gov/awardsearch/".to_string()
            } else {
                format!("https://www.nsf.gov/awardsearch/showAward?AWD_ID={id}")
            };
            Some(FundingOpportunity {
                title,
                funder: str_field(item, &["agency"]).or_else(|| Some("NSF".to_string())),
                country: Some("US".to_string()),
                region: Some("North America".to_string()),
                program_type: "awarded_precedent".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("academic".to_string()),
                equity_free: Some(true),
                sector: str_field(item, &["fundProgramName"]).into_iter().collect(),
                amount_min: amt,
                amount_max: amt,
                currency: Some("USD".to_string()),
                deadline: str_field(item, &["expDate"]),
                open_now: false,
                source: "nsf".to_string(),
                source_url: url,
                summary: truncate_chars(
                    &str_field(item, &["abstractText", "awardeeName"]).unwrap_or_default(),
                    280,
                ),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_nih_reporter(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let payload = serde_json::json!({
        "criteria": {
            "advanced_text_search": {
                "operator": "and",
                "search_field": "all",
                "search_text": query
            }
        },
        "offset": 0,
        "limit": limit
    });
    let body = serde_json::to_vec(&payload).map_err(|e| SocialError::Parse {
        source_name: "nih_reporter".to_string(),
        detail: e.to_string(),
    })?;
    let val: serde_json::Value = fetch_json(
        fetcher,
        api_post_json("https://api.reporter.nih.gov/v2/projects/search", body),
        "nih_reporter",
    )
    .await?;
    Ok(parse_nih_reporter(&val, limit, last_checked))
}

/// Parses US NIH RePORTER v2 JSON.
#[must_use]
pub fn parse_nih_reporter(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let Some(arr) = val.get("results").and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let title = str_field(item, &["project_title"])?;
            let amt = num_field(item, &["award_amount"]);
            let url = str_field(item, &["project_detail_url"])
                .unwrap_or_else(|| "https://reporter.nih.gov/".to_string());
            let funder = item
                .get("agency_ic_admin")
                .and_then(|a| str_field(a, &["abbreviation", "name"]))
                .or_else(|| Some("NIH".to_string()));
            Some(FundingOpportunity {
                title,
                funder,
                country: Some("US".to_string()),
                region: Some("North America".to_string()),
                program_type: "awarded_precedent".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("academic_or_sme".to_string()),
                equity_free: Some(true),
                sector: vec!["biotech".to_string()],
                amount_min: amt,
                amount_max: amt,
                currency: Some("USD".to_string()),
                deadline: str_field(item, &["project_end_date"]),
                open_now: false,
                source: "nih_reporter".to_string(),
                source_url: url,
                summary: truncate_chars(
                    &str_field(item, &["abstract_text", "phr_text"]).unwrap_or_default(),
                    280,
                ),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_ukri_gtr(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let url = format!(
        "https://gtr.ukri.org/gtr/api/projects?q={}&s={limit}",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "ukri_gtr").await?;
    Ok(parse_ukri_gtr(&val, limit, last_checked))
}

/// Parses UKRI Gateway to Research (GtR) v3 JSON.
#[must_use]
pub fn parse_ukri_gtr(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let arr = val
        .get("project")
        .and_then(serde_json::Value::as_array)
        .or_else(|| val.get("projects").and_then(serde_json::Value::as_array));
    let Some(arr) = arr else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let title = str_field(item, &["title"])?;
            let id = str_field(item, &["id"]).unwrap_or_default();
            let url = if id.is_empty() {
                "https://gtr.ukri.org/".to_string()
            } else {
                format!("https://gtr.ukri.org/projects?ref={id}")
            };
            Some(FundingOpportunity {
                title,
                funder: Some("UKRI".to_string()),
                country: Some("GB".to_string()),
                region: Some("Europe".to_string()),
                program_type: "awarded_precedent".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("academic_or_sme".to_string()),
                equity_free: Some(true),
                sector: str_field(item, &["grantCategory"]).into_iter().collect(),
                amount_min: None,
                amount_max: None,
                currency: Some("GBP".to_string()),
                deadline: None,
                open_now: false,
                source: "ukri_gtr".to_string(),
                source_url: url,
                summary: truncate_chars(
                    &str_field(item, &["abstractText"]).unwrap_or_default(),
                    280,
                ),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_propublica_nonprofits(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let url = format!(
        "https://projects.propublica.org/nonprofits/api/v2/search.json?q={}",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "propublica_nonprofits").await?;
    Ok(parse_propublica_nonprofits(&val, limit, last_checked))
}

/// Parses ProPublica Nonprofit Explorer API v2 (IRS Form 990 vetting).
#[must_use]
pub fn parse_propublica_nonprofits(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let Some(arr) = val
        .get("organizations")
        .and_then(serde_json::Value::as_array)
    else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let name = str_field(item, &["name"])?;
            let ein = str_field(item, &["strein", "ein"]).unwrap_or_default();
            let clean_ein: String = ein.chars().filter(char::is_ascii_digit).collect();
            let url = if clean_ein.is_empty() {
                "https://projects.propublica.org/nonprofits/".to_string()
            } else {
                format!("https://projects.propublica.org/nonprofits/organizations/{clean_ein}")
            };
            let city = str_field(item, &["city"]).unwrap_or_default();
            let state = str_field(item, &["state"]).unwrap_or_default();
            let ntee = str_field(item, &["ntee_code"]);
            Some(FundingOpportunity {
                title: name.clone(),
                funder: Some(name),
                country: Some("US".to_string()),
                region: Some("North America".to_string()),
                program_type: "nonprofit_990".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("nonprofit".to_string()),
                equity_free: Some(true),
                sector: ntee.into_iter().collect(),
                amount_min: None,
                amount_max: num_field(item, &["totrevenue", "totassets"]),
                currency: Some("USD".to_string()),
                deadline: None,
                open_now: false,
                source: "propublica_nonprofits".to_string(),
                source_url: url,
                summary: format!(
                    "IRS Form 990 record (EIN: {}) — {}, {}",
                    if ein.is_empty() { "unknown" } else { &ein },
                    city,
                    state
                ),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_worldbank(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let url = format!(
        "https://search.worldbank.org/api/v2/projects?format=json&qterm={}&rows={limit}",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "world_bank").await?;
    Ok(parse_worldbank_projects(&val, limit, last_checked))
}

/// Parses World Bank projects API JSON.
#[must_use]
pub fn parse_worldbank_projects(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let Some(obj) = val.get("projects").and_then(serde_json::Value::as_object) else {
        return Vec::new();
    };
    obj.values()
        .take(limit)
        .filter_map(|item| {
            let title = str_field(item, &["project_name"])?;
            let url = str_field(item, &["url"])
                .unwrap_or_else(|| "https://projects.worldbank.org/".to_string());
            let amt = num_field(item, &["totalamt", "curr_total_commitment"]);
            Some(FundingOpportunity {
                title,
                funder: Some("World Bank".to_string()),
                country: str_field(item, &["countryshortname", "countryname"]),
                region: str_field(item, &["regionname"]),
                program_type: "awarded_precedent".to_string(),
                stage: Some("growth".to_string()),
                entity_type: Some("public_or_sme".to_string()),
                equity_free: Some(true),
                sector: str_field(item, &["sector1"]).into_iter().collect(),
                amount_min: amt,
                amount_max: amt,
                currency: Some("USD".to_string()),
                deadline: str_field(item, &["closingdate"]),
                open_now: str_field(item, &["status"])
                    .is_some_and(|s| s.eq_ignore_ascii_case("active")),
                source: "world_bank".to_string(),
                source_url: url,
                summary: truncate_chars(
                    &str_field(item, &["project_abstract", "supplementprojectflg"])
                        .unwrap_or_default(),
                    280,
                ),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_openalex_funders(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let url = format!(
        "https://api.openalex.org/funders?search={}&per-page={limit}",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "openalex_funders").await?;
    Ok(parse_openalex_funders(&val, limit, last_checked))
}

/// Parses OpenAlex Funders API JSON.
#[must_use]
pub fn parse_openalex_funders(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let Some(arr) = val.get("results").and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let title = str_field(item, &["display_name"])?;
            let url = str_field(item, &["homepage_url", "id"])
                .unwrap_or_else(|| "https://openalex.org/funders".to_string());
            let grants_count = item
                .get("grants_count")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            Some(FundingOpportunity {
                title: title.clone(),
                funder: Some(title),
                country: str_field(item, &["country_code"]),
                region: None,
                program_type: "funder".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("academic_or_nonprofit".to_string()),
                equity_free: Some(true),
                sector: Vec::new(),
                amount_min: None,
                amount_max: None,
                currency: None,
                deadline: None,
                open_now: false,
                source: "openalex_funders".to_string(),
                source_url: url,
                summary: format!("OpenAlex funder profile ({grants_count} indexed grants)"),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

async fn fetch_crossref_funders(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<FundingOpportunity>> {
    let url = format!(
        "https://api.crossref.org/funders?query={}&rows={limit}",
        encode_param(query)
    );
    let val: serde_json::Value = fetch_json(fetcher, api_get(url), "crossref_funders").await?;
    Ok(parse_crossref_funders(&val, limit, last_checked))
}

/// Parses Crossref Funders API JSON.
#[must_use]
pub fn parse_crossref_funders(
    val: &serde_json::Value,
    limit: usize,
    last_checked: &str,
) -> Vec<FundingOpportunity> {
    let arr = val
        .get("message")
        .and_then(|m| m.get("items"))
        .and_then(serde_json::Value::as_array);
    let Some(arr) = arr else {
        return Vec::new();
    };
    arr.iter()
        .take(limit)
        .filter_map(|item| {
            let name = str_field(item, &["name"])?;
            let uri = str_field(item, &["uri"])
                .unwrap_or_else(|| "https://api.crossref.org/funders".to_string());
            Some(FundingOpportunity {
                title: name.clone(),
                funder: Some(name),
                country: str_field(item, &["location"]),
                region: None,
                program_type: "funder".to_string(),
                stage: Some("any".to_string()),
                entity_type: Some("academic_or_nonprofit".to_string()),
                equity_free: Some(true),
                sector: Vec::new(),
                amount_min: None,
                amount_max: None,
                currency: None,
                deadline: None,
                open_now: false,
                source: "crossref_funders".to_string(),
                source_url: uri,
                summary: "Crossref Funder Registry entry".to_string(),
                last_checked: last_checked.to_string(),
                confidence: ConfidenceLevel::High,
            })
        })
        .collect()
}

// =============================================================================
// Tier 3 curated permissive launch directories & accelerator index schema
// =============================================================================

/// Attribution notice for permissive curated launch directories & credit datasets.
pub const CC_BY_4_ATTRIBUTION: &str =
    "Credits: curated launch directory catalog & curated startup credits catalog — CC BY 4.0";

/// Curated launch directory entry (`--mode launch`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchDirectoryEntry {
    /// Directory name.
    pub name: String,
    /// Submission or directory URL.
    pub url: String,
    /// Category slug (e.g. `"tech"`, `"saas"`, `"ai"`, `"devtools"`, `"indie"`).
    pub category: String,
    /// Pricing tier (`"free"`, `"freemium"`, `"paid"`).
    pub pricing: String,
    /// Approximate domain authority when known.
    pub domain_authority: Option<u8>,
    /// Concise submission notes.
    pub submission_notes: String,
    /// Source attribution string.
    pub attribution: String,
}

/// Curated accelerator or incubator index entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceleratorEntry {
    /// Program name.
    pub name: String,
    /// Official website URL.
    pub url: String,
    /// Country code or label.
    pub country: String,
    /// Geographic region.
    pub region: String,
    /// Target stage (e.g. `"pre_seed"`, `"seed"`).
    pub stage: String,
    /// Whether the program is equity-free.
    pub equity_free: bool,
    /// Standard check size / grant amount summary.
    pub check_size: String,
    /// Focus sectors.
    pub sector: Vec<String>,
    /// Source attribution string.
    pub attribution: String,
}

/// Searches curated permissive launch directories (`--mode launch`).
#[must_use]
pub fn search_launch_directories(query: &str, category: Option<&str>) -> Vec<LaunchDirectoryEntry> {
    let needle = query.trim().to_ascii_lowercase();
    let cat = category
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    curated_launch_directories()
        .into_iter()
        .filter(|d| {
            if let Some(ref c) = cat
                && !d.category.eq_ignore_ascii_case(c)
            {
                return false;
            }
            needle.is_empty()
                || d.name.to_ascii_lowercase().contains(&needle)
                || d.category.to_ascii_lowercase().contains(&needle)
                || d.submission_notes.to_ascii_lowercase().contains(&needle)
        })
        .collect()
}

/// Searches curated accelerator/incubator programs.
#[must_use]
pub fn search_accelerators(
    query: &str,
    country: Option<&str>,
    equity_free_only: bool,
) -> Vec<AcceleratorEntry> {
    let needle = query.trim().to_ascii_lowercase();
    let cn = country
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    curated_accelerators()
        .into_iter()
        .filter(|a| {
            if equity_free_only && !a.equity_free {
                return false;
            }
            if let Some(ref c) = cn
                && !a.country.to_ascii_lowercase().contains(c)
                && !a.region.to_ascii_lowercase().contains(c)
            {
                return false;
            }
            needle.is_empty()
                || a.name.to_ascii_lowercase().contains(&needle)
                || a.sector
                    .iter()
                    .any(|s| s.to_ascii_lowercase().contains(&needle))
                || a.stage.to_ascii_lowercase().contains(&needle)
        })
        .collect()
}

/// Built-in permissive launch directory seed catalog.
#[must_use]
pub fn curated_launch_directories() -> Vec<LaunchDirectoryEntry> {
    let attr = CC_BY_4_ATTRIBUTION.to_string();
    vec![
        LaunchDirectoryEntry {
            name: "Hacker News (Show HN)".into(),
            url: "https://news.ycombinator.com/show".into(),
            category: "devtools".into(),
            pricing: "free".into(),
            domain_authority: Some(92),
            submission_notes: "Title prefixed with 'Show HN: '; live working demo expected.".into(),
            attribution: attr.clone(),
        },
        LaunchDirectoryEntry {
            name: "Product Hunt".into(),
            url: "https://www.producthunt.com/".into(),
            category: "tech".into(),
            pricing: "free".into(),
            domain_authority: Some(90),
            submission_notes:
                "Daily leaderboard launch; prepare tagline, gallery, and maker comment.".into(),
            attribution: attr.clone(),
        },
        LaunchDirectoryEntry {
            name: "DevHunt".into(),
            url: "https://devhunt.org/".into(),
            category: "devtools".into(),
            pricing: "free".into(),
            domain_authority: Some(58),
            submission_notes: "Open-source developer tool launchpad inspired by MarsX-dev/devhunt."
                .into(),
            attribution: attr.clone(),
        },
        LaunchDirectoryEntry {
            name: "BetaList".into(),
            url: "https://betalist.com/".into(),
            category: "saas".into(),
            pricing: "freemium".into(),
            domain_authority: Some(74),
            submission_notes: "Pre-launch startups; free queue takes longer than expedited review."
                .into(),
            attribution: attr.clone(),
        },
        LaunchDirectoryEntry {
            name: "There's An AI For That".into(),
            url: "https://theresanaiforthat.com/".into(),
            category: "ai".into(),
            pricing: "paid".into(),
            domain_authority: Some(76),
            submission_notes:
                "High-intent AI directory; verify current listing fee before submitting.".into(),
            attribution: attr.clone(),
        },
        LaunchDirectoryEntry {
            name: "AlternativeTo".into(),
            url: "https://alternativeto.net/".into(),
            category: "saas".into(),
            pricing: "free".into(),
            domain_authority: Some(86),
            submission_notes:
                "Submit as an alternative to established tools with accurate license tags.".into(),
            attribution: attr.clone(),
        },
        LaunchDirectoryEntry {
            name: "SaaSHub".into(),
            url: "https://www.saashub.com/".into(),
            category: "saas".into(),
            pricing: "free".into(),
            domain_authority: Some(73),
            submission_notes: "Software alternative discovery and comparison directory.".into(),
            attribution: attr.clone(),
        },
        LaunchDirectoryEntry {
            name: "Startup Credits".into(),
            url: "https://startupcredits.fyi/".into(),
            category: "perks".into(),
            pricing: "free".into(),
            domain_authority: Some(45),
            submission_notes: "Directory of $0 self-serve and partner cloud/SaaS startup credits."
                .into(),
            attribution: attr,
        },
    ]
}

/// Built-in curated accelerator and non-dilutive fellowship seed index.
#[must_use]
pub fn curated_accelerators() -> Vec<AcceleratorEntry> {
    let attr = "Source: Curated public accelerator index (CC BY 4.0)".to_string();
    vec![
        AcceleratorEntry {
            name: "Y Combinator".into(),
            url: "https://www.ycombinator.com/apply".into(),
            country: "US".into(),
            region: "North America".into(),
            stage: "pre_seed".into(),
            equity_free: false,
            check_size: "$500K standard deal".into(),
            sector: vec![
                "ai".into(),
                "saas".into(),
                "devtools".into(),
                "biotech".into(),
            ],
            attribution: attr.clone(),
        },
        AcceleratorEntry {
            name: "Techstars".into(),
            url: "https://www.techstars.com/accelerators".into(),
            country: "US".into(),
            region: "Global".into(),
            stage: "pre_seed".into(),
            equity_free: false,
            check_size: "$120K standard terms".into(),
            sector: vec!["saas".into(), "fintech".into(), "climate".into()],
            attribution: attr.clone(),
        },
        AcceleratorEntry {
            name: "MassChallenge".into(),
            url: "https://masschallenge.org/".into(),
            country: "US".into(),
            region: "Global".into(),
            stage: "pre_seed".into(),
            equity_free: true,
            check_size: "Zero-equity accelerator + cash prizes".into(),
            sector: vec![
                "health".into(),
                "climate".into(),
                "fintech".into(),
                "general".into(),
            ],
            attribution: attr.clone(),
        },
        AcceleratorEntry {
            name: "EIC Accelerator".into(),
            url: "https://eic.ec.europa.eu/eic-funding-opportunities/eic-accelerator_en".into(),
            country: "EU".into(),
            region: "Europe".into(),
            stage: "seed".into(),
            equity_free: true,
            check_size: "Up to EUR 2.5M grant (+ optional equity)".into(),
            sector: vec![
                "deeptech".into(),
                "climate".into(),
                "ai".into(),
                "biotech".into(),
            ],
            attribution: attr.clone(),
        },
        AcceleratorEntry {
            name: "Station F".into(),
            url: "https://stationf.co/programs".into(),
            country: "FR".into(),
            region: "Europe".into(),
            stage: "pre_seed".into(),
            equity_free: true,
            check_size: "Zero-equity campus & partner programs".into(),
            sector: vec!["ai".into(), "saas".into(), "general".into()],
            attribution: attr,
        },
    ]
}

// =============================================================================
// Local `[profile]` 0-100 eligibility scorer
// =============================================================================

/// Local startup profile used to score funding eligibility (`[profile]` config section).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StartupProfile {
    /// Home country code or name (e.g. `"US"`, `"DE"`, `"JP"`).
    pub country: Option<String>,
    /// Broader region (e.g. `"North America"`, `"Europe"`, `"APAC"`).
    pub region: Option<String>,
    /// Company stage (`"pre_seed"`, `"seed"`, `"series_a"`, `"growth"`).
    pub stage: Option<String>,
    /// Legal entity type (`"startup"`, `"sme"`, `"nonprofit"`, `"academic"`).
    pub entity_type: Option<String>,
    /// Sector/domain keywords (e.g. `["ai", "rust", "climate"]`).
    #[serde(default)]
    pub sectors: Vec<String>,
    /// Whether non-dilutive / equity-free funding is preferred.
    #[serde(default)]
    pub prefer_equity_free: bool,
    /// Minimum desired award size.
    pub min_amount: Option<f64>,
    /// Maximum desired award size.
    pub max_amount: Option<f64>,
}

/// Result of scoring a [`FundingOpportunity`] against a [`StartupProfile`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EligibilityScore {
    /// Normalized fit score in `0..=100`.
    pub score: u8,
    /// Criteria that matched the profile.
    pub matched: Vec<String>,
    /// Criteria that conflicted with the profile.
    pub mismatches: Vec<String>,
    /// Fields absent from the opportunity or profile that lowered certainty.
    pub missing_info: Vec<String>,
}

/// Scores a [`FundingOpportunity`] from `0..=100` against a local [`StartupProfile`].
#[must_use]
pub fn score_eligibility(profile: &StartupProfile, opp: &FundingOpportunity) -> EligibilityScore {
    let mut score: i32 = 0;
    let mut matched = Vec::new();
    let mut mismatches = Vec::new();
    let mut missing_info = Vec::new();

    // 1. Country / Region (25 pts)
    match (profile.country.as_deref(), opp.country.as_deref()) {
        (Some(pc), Some(oc)) if pc.eq_ignore_ascii_case(oc) => {
            score += 25;
            matched.push(format!("country:{oc}"));
        }
        (Some(pc), Some(oc)) if oc.eq_ignore_ascii_case("global") => {
            score += 22;
            matched.push(format!("country:global (matches {pc})"));
        }
        (Some(pc), Some(oc)) => {
            let region_ok = match (profile.region.as_deref(), opp.region.as_deref()) {
                (Some(pr), Some(or)) => {
                    pr.eq_ignore_ascii_case(or) || or.eq_ignore_ascii_case("global")
                }
                _ => false,
            };
            if region_ok {
                score += 15;
                matched.push("region_match".to_string());
            } else {
                mismatches.push(format!("country:{pc}!={oc}"));
            }
        }
        _ => {
            score += 10;
            missing_info.push("country".to_string());
        }
    }

    // 2. Entity type (20 pts)
    match (profile.entity_type.as_deref(), opp.entity_type.as_deref()) {
        (Some(pe), Some(oe)) => {
            let pe_l = pe.to_ascii_lowercase();
            let oe_l = oe.to_ascii_lowercase();
            if oe_l == "any" || oe_l.contains(&pe_l) || pe_l.contains(&oe_l) {
                score += 20;
                matched.push(format!("entity_type:{oe}"));
            } else {
                mismatches.push(format!("entity_type:{pe}!={oe}"));
            }
        }
        _ => {
            score += 10;
            missing_info.push("entity_type".to_string());
        }
    }

    // 3. Stage (15 pts)
    match (profile.stage.as_deref(), opp.stage.as_deref()) {
        (Some(ps), Some(os)) => {
            let os_l = os.to_ascii_lowercase();
            if os_l == "any" || os_l.contains(&ps.to_ascii_lowercase()) {
                score += 15;
                matched.push(format!("stage:{os}"));
            } else {
                mismatches.push(format!("stage:{ps}!={os}"));
            }
        }
        _ => {
            score += 8;
            missing_info.push("stage".to_string());
        }
    }

    // 4. Sector overlap (20 pts)
    if profile.sectors.is_empty() {
        score += 10;
        missing_info.push("profile.sectors".to_string());
    } else {
        let hay =
            format!("{} {} {}", opp.title, opp.summary, opp.sector.join(" ")).to_ascii_lowercase();
        let hits: Vec<&String> = profile
            .sectors
            .iter()
            .filter(|s| {
                let s_l = s.trim().to_ascii_lowercase();
                !s_l.is_empty() && hay.contains(&s_l)
            })
            .collect();
        if !hits.is_empty() {
            score += 20;
            matched.push(format!(
                "sector:{}",
                hits.iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        } else if opp.sector.is_empty() {
            score += 8;
            missing_info.push("sector".to_string());
        } else {
            mismatches.push("sector_no_overlap".to_string());
        }
    }

    // 5. Equity-free preference (10 pts)
    if profile.prefer_equity_free {
        match opp.equity_free {
            Some(true) => {
                score += 10;
                matched.push("equity_free:true".to_string());
            }
            Some(false) => {
                mismatches.push("equity_free:false".to_string());
            }
            None => {
                score += 4;
                missing_info.push("equity_free".to_string());
            }
        }
    } else {
        score += 10;
    }

    // 6. Open status (10 pts)
    if opp.open_now {
        score += 10;
        matched.push("open_now:true".to_string());
    } else {
        mismatches.push("open_now:false".to_string());
    }

    // Mild adjustment if profile min_amount exceeds published max_amount.
    if let (Some(p_min), Some(o_max)) = (profile.min_amount, opp.amount_max)
        && o_max < p_min
    {
        score = (score - 10).max(0);
        mismatches.push("amount_below_min".to_string());
    }

    EligibilityScore {
        score: u8::try_from(score.clamp(0, 100)).unwrap_or(100),
        matched,
        mismatches,
        missing_info,
    }
}

// =============================================================================
// RFC 5545 `.ics` calendar export
// =============================================================================

/// Exports funding opportunities with parseable deadlines as an RFC 5545 `.ics` calendar.
#[must_use]
pub fn export_opportunities_ics(
    opportunities: &[FundingOpportunity],
    calendar_name: &str,
) -> String {
    let mut out = String::new();
    let cal_name = if calendar_name.trim().is_empty() {
        "Beast Search Funding Deadlines"
    } else {
        calendar_name.trim()
    };
    push_ics_line(&mut out, "BEGIN:VCALENDAR");
    push_ics_line(&mut out, "VERSION:2.0");
    push_ics_line(&mut out, "PRODID:-//Beast Search//Funding Calendar//EN");
    push_ics_line(&mut out, "CALSCALE:GREGORIAN");
    push_ics_line(
        &mut out,
        &format!("X-WR-CALNAME:{}", escape_ics_text(cal_name)),
    );

    for (idx, opp) in opportunities.iter().enumerate() {
        let Some(ref dl) = opp.deadline else {
            continue;
        };
        let Some(dt_date) = normalize_ics_date(dl) else {
            continue;
        };
        let dtstamp = normalize_ics_date(&opp.last_checked)
            .map(|d| format!("{d}T000000Z"))
            .unwrap_or_else(|| "20260101T000000Z".to_string());
        let uid = format!("beast-search-{}-{idx}@beast-search.local", opp.source);
        let mut desc_parts = Vec::new();
        if let Some(ref funder) = opp.funder {
            desc_parts.push(format!("Funder: {funder}"));
        }
        if let Some(ref country) = opp.country {
            desc_parts.push(format!("Country: {country}"));
        }
        if let Some(max) = opp.amount_max {
            let cur = opp.currency.as_deref().unwrap_or("");
            desc_parts.push(format!("Max amount: {cur} {max:.0}").trim().to_string());
        }
        if !opp.summary.is_empty() {
            desc_parts.push(opp.summary.clone());
        }
        let description = desc_parts.join("\n");

        push_ics_line(&mut out, "BEGIN:VEVENT");
        push_ics_line(&mut out, &format!("UID:{}", escape_ics_text(&uid)));
        push_ics_line(&mut out, &format!("DTSTAMP:{dtstamp}"));
        push_ics_line(&mut out, &format!("DTSTART;VALUE=DATE:{dt_date}"));
        push_ics_line(
            &mut out,
            &format!("SUMMARY:{}", escape_ics_text(&opp.title)),
        );
        if !description.is_empty() {
            push_ics_line(
                &mut out,
                &format!("DESCRIPTION:{}", escape_ics_text(&description)),
            );
        }
        if !opp.source_url.is_empty() {
            push_ics_line(&mut out, &format!("URL:{}", opp.source_url.trim()));
        }
        push_ics_line(&mut out, "END:VEVENT");
    }

    push_ics_line(&mut out, "END:VCALENDAR");
    out
}

fn push_ics_line(out: &mut String, line: &str) {
    out.push_str(line);
    out.push_str("\r\n");
}

fn escape_ics_text(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// Normalizes common date strings (`YYYY-MM-DD`, `YYYY-MM-DDTHH:...`, `YYYYMMDD`, `MM/DD/YYYY`)
/// into RFC 5545 `YYYYMMDD`.
fn normalize_ics_date(raw: &str) -> Option<String> {
    let s = raw.trim();
    let bytes = s.as_bytes();
    if bytes.get(4) == Some(&b'-')
        && bytes.get(7) == Some(&b'-')
        && let (Some(y), Some(m), Some(d)) = (bytes.get(0..4), bytes.get(5..7), bytes.get(8..10))
        && y.iter().all(u8::is_ascii_digit)
        && m.iter().all(u8::is_ascii_digit)
        && d.iter().all(u8::is_ascii_digit)
    {
        return Some(format!(
            "{}{}{}",
            std::str::from_utf8(y).ok()?,
            std::str::from_utf8(m).ok()?,
            std::str::from_utf8(d).ok()?
        ));
    }
    if let Some(ymd) = bytes.get(0..8)
        && ymd.iter().all(u8::is_ascii_digit)
    {
        return Some(std::str::from_utf8(ymd).ok()?.to_string());
    }
    if bytes.get(2) == Some(&b'/')
        && bytes.get(5) == Some(&b'/')
        && let (Some(m), Some(d), Some(y)) = (bytes.get(0..2), bytes.get(3..5), bytes.get(6..10))
        && y.iter().all(u8::is_ascii_digit)
        && m.iter().all(u8::is_ascii_digit)
        && d.iter().all(u8::is_ascii_digit)
    {
        return Some(format!(
            "{}{}{}",
            std::str::from_utf8(y).ok()?,
            std::str::from_utf8(m).ok()?,
            std::str::from_utf8(d).ok()?
        ));
    }
    None
}

// =============================================================================
// JSON field helpers
// =============================================================================

fn default_last_checked() -> String {
    "unknown".to_string()
}

fn str_field(obj: &serde_json::Value, keys: &[&str]) -> Option<String> {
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

fn num_field(obj: &serde_json::Value, keys: &[&str]) -> Option<f64> {
    for key in keys {
        if let Some(v) = obj.get(*key) {
            if let Some(f) = v.as_f64() {
                return Some(f);
            }
            if let Some(s) = v.as_str() {
                let cleaned: String = s
                    .chars()
                    .filter(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if let Ok(f) = cleaned.parse::<f64>() {
                    return Some(f);
                }
            }
        }
    }
    None
}

fn first_array_str(obj: &serde_json::Value, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(serde_json::Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[test]
    fn startup_mode_round_trips() {
        assert_eq!(StartupMode::Launches.as_str(), "launches");
        assert_eq!(
            "funding".parse::<StartupMode>().unwrap(),
            StartupMode::Funding
        );
        assert_eq!(
            "funded".parse::<StartupMode>().unwrap(),
            StartupMode::Funded
        );
        assert_eq!(
            "launch".parse::<StartupMode>().unwrap(),
            StartupMode::Launch
        );
        assert!("bogus".parse::<StartupMode>().is_err());
    }

    #[test]
    fn parses_grants_gov_and_sbir() {
        let gg = serde_json::json!({
            "data": {
                "oppHits": [{
                    "id": "350001",
                    "title": "AI Safety Research Grant",
                    "agencyName": "NSF",
                    "oppStatus": "posted",
                    "awardFloor": 50000,
                    "awardCeiling": 250000,
                    "closeDate": "2027-03-15"
                }]
            }
        });
        let items = parse_grants_gov(&gg, 10, "2026-12-22");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].country.as_deref(), Some("US"));
        assert_eq!(items[0].equity_free, Some(true));
        assert_eq!(items[0].amount_max, Some(250000.0));
        assert_eq!(items[0].confidence, ConfidenceLevel::High);

        let sbir = serde_json::json!([{
            "solicitation_title": "SBIR Phase I Autonomous Systems",
            "agency": "DoD",
            "current_status": "Open",
            "close_date": "2027-01-31",
            "phase": "Phase I"
        }]);
        let sbir_items = parse_sbir_solicitations(&sbir, 10, "2026-12-22");
        assert_eq!(sbir_items.len(), 1);
        assert_eq!(sbir_items[0].program_type, "sbir");
        assert!(sbir_items[0].open_now);
    }

    #[test]
    fn parses_eu_sedia_jgrants_vinnova_aides_and_rss() {
        let sedia = serde_json::json!({
            "results": [{
                "url": "https://ec.europa.eu/info/funding-tenders/123",
                "metadata": {
                    "title": ["Horizon Europe Climate Call"],
                    "deadlineDate": ["2027-06-01"],
                    "status": ["31094502"],
                    "frameworkProgramme": ["HORIZON"]
                }
            }]
        });
        let eu = parse_eu_sedia(&sedia, 5, "2026-12-22");
        assert_eq!(eu.len(), 1);
        assert_eq!(eu[0].currency.as_deref(), Some("EUR"));
        assert_eq!(eu[0].confidence, ConfidenceLevel::Medium);

        // Defensive empty/malformed object
        assert!(
            parse_eu_sedia(&serde_json::json!({"unexpected": true}), 5, "2026-12-22").is_empty()
        );

        let jg = serde_json::json!({
            "result": [{
                "id": "jp-1",
                "title": "IT導入補助金",
                "subsidy_max_limit": 4500000,
                "acceptance_end_datetime": "2027-04-30"
            }]
        });
        let jp = parse_jgrants(&jg, 5, "2026-12-22");
        assert_eq!(jp.len(), 1);
        assert_eq!(jp[0].currency.as_deref(), Some("JPY"));

        let vin = serde_json::json!([{
            "TitelEng": "DeepTech Innovation Grant",
            "Status": "Open",
            "Budget": 5000000,
            "Stangningsdatum": "2027-05-15"
        }]);
        let se = parse_vinnova(&vin, 5, "2026-12-22");
        assert_eq!(se.len(), 1);
        assert_eq!(se[0].country.as_deref(), Some("SE"));

        let fr = serde_json::json!({
            "results": [{
                "name": "Aide transition numerique",
                "financers": ["Bpifrance"],
                "submission_deadline": "2027-02-20"
            }]
        });
        let fr_items = parse_aides_territoires(&fr, 5, "2026-12-22");
        assert_eq!(fr_items.len(), 1);
        assert_eq!(fr_items[0].funder.as_deref(), Some("Bpifrance"));

        let rss = r#"<rss><channel><item><title>Digital AI Grant DE</title><link>https://www.foerderdatenbank.de/1</link><description>AI funding for SMEs</description><pubDate>2027-03-01</pubDate></item></channel></rss>"#;
        let de = parse_rss_funding(
            rss,
            "foerderdatenbank_rss",
            "DE",
            "Europe",
            "EUR",
            "Förderdatenbank",
            "ai",
            5,
            "2026-12-22",
        );
        assert_eq!(de.len(), 1);
        assert_eq!(de[0].country.as_deref(), Some("DE"));
    }

    #[test]
    fn parses_tier1b_funded_precedents() {
        let nsf = serde_json::json!({"response":{"award":[{"id":"12345","title":"Rust Verification","fundsObligatedAmt":"300000"}]}});
        assert_eq!(parse_nsf_awards(&nsf, 5, "2026-12-22").len(), 1);

        let nih = serde_json::json!({"results":[{"project_title":"Genomic ML","award_amount":450000,"agency_ic_admin":{"abbreviation":"NIGMS"}}]});
        assert_eq!(parse_nih_reporter(&nih, 5, "2026-12-22").len(), 1);

        let ukri = serde_json::json!({"project":[{"id":"UK1","title":"Clean Energy","abstractText":"Grid"}]});
        assert_eq!(parse_ukri_gtr(&ukri, 5, "2026-12-22").len(), 1);

        let pp = serde_json::json!({"organizations":[{"name":"Open Research Foundation","ein":"123456789","city":"Boston","state":"MA"}]});
        let pp_items = parse_propublica_nonprofits(&pp, 5, "2026-12-22");
        assert_eq!(pp_items[0].program_type, "nonprofit_990");

        let wb = serde_json::json!({"projects":{"P1":{"project_name":"Rural Fiber","countryshortname":"Kenya","totalamt":"10000000","status":"Active"}}});
        assert_eq!(parse_worldbank_projects(&wb, 5, "2026-12-22").len(), 1);

        let oa = serde_json::json!({"results":[{"display_name":"Wellcome Trust","country_code":"GB","grants_count":900}]});
        assert_eq!(parse_openalex_funders(&oa, 5, "2026-12-22").len(), 1);

        let cr = serde_json::json!({"message":{"items":[{"name":"Bill & Melinda Gates Foundation","uri":"https://doi.org/10.13039/100000865","location":"United States"}]}});
        assert_eq!(parse_crossref_funders(&cr, 5, "2026-12-22").len(), 1);
    }

    #[tokio::test]
    async fn jgrants_rejects_short_keyword_and_search_funding_runs_cleanly() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "api.grants.gov",
                    r#"{"data":{"oppHits":[{"id":"1","title":"AI Grant","oppStatus":"posted","closeDate":"2027-06-01"}]}}"#,
                )
                .with_json(
                    "api.www.sbir.gov",
                    r#"[{"solicitation_title":"SBIR AI","current_status":"Open"}]"#,
                ),
        );
        let mut q = FundingQuery::new("a");
        q.sources = vec![FundingSource::JGrants];
        let res = search_funding(mock.clone(), q).await.expect("funding");
        assert!(res.items.is_empty());
        assert_eq!(res.warnings.len(), 1);
        assert!(mock.recorded_requests().is_empty());

        let mut q2 = FundingQuery::new("ai");
        q2.sources = vec![FundingSource::GrantsGov, FundingSource::Sbir];
        q2.open_only = true;
        q2.equity_free_only = true;
        let res2 = search_funding(mock.clone(), q2).await.expect("funding");
        mock.assert_no_fallbacks();
        assert_eq!(res2.items.len(), 2);
    }

    #[test]
    fn scores_eligibility_and_exports_valid_ics() {
        let profile = StartupProfile {
            country: Some("US".into()),
            region: Some("North America".into()),
            stage: Some("seed".into()),
            entity_type: Some("startup".into()),
            sectors: vec!["ai".into(), "rust".into()],
            prefer_equity_free: true,
            min_amount: Some(50_000.0),
            max_amount: Some(500_000.0),
        };
        let opp = FundingOpportunity {
            title: "US AI Seed Grant, Round 2".into(),
            funder: Some("NSF".into()),
            country: Some("US".into()),
            region: Some("North America".into()),
            program_type: "sbir".into(),
            stage: Some("seed".into()),
            entity_type: Some("startup".into()),
            equity_free: Some(true),
            sector: vec!["AI".into()],
            amount_min: Some(100_000.0),
            amount_max: Some(300_000.0),
            currency: Some("USD".into()),
            deadline: Some("2027-03-15".into()),
            open_now: true,
            source: "sbir".into(),
            source_url: "https://www.sbir.gov/solicitations/123".into(),
            summary: "Non-dilutive AI R&D grant".into(),
            last_checked: "2026-12-22".into(),
            confidence: ConfidenceLevel::High,
        };
        let s = score_eligibility(&profile, &opp);
        assert_eq!(s.score, 100);
        assert!(s.mismatches.is_empty());

        let ics = export_opportunities_ics(&[opp], "My Grants; 2027");
        assert!(ics.contains("BEGIN:VCALENDAR\r\n"));
        assert!(ics.contains("VERSION:2.0\r\n"));
        assert!(ics.contains("X-WR-CALNAME:My Grants\\; 2027\r\n"));
        assert!(ics.contains("DTSTART;VALUE=DATE:20270315\r\n"));
        assert!(ics.contains("SUMMARY:US AI Seed Grant\\, Round 2\r\n"));
        assert!(ics.contains("END:VEVENT\r\n"));
        assert!(ics.contains("END:VCALENDAR\r\n"));
    }

    #[test]
    fn filters_launch_directories_and_accelerators() {
        let dev = search_launch_directories("", Some("devtools"));
        assert!(dev.len() >= 2);
        assert!(dev[0].attribution.contains("CC BY 4.0"));

        let eq_free = search_accelerators("", None, true);
        assert!(eq_free.iter().all(|a| a.equity_free));
        assert!(eq_free.len() >= 3);
    }

    #[test]
    fn normalize_ics_date_handles_multibyte_and_valid_inputs() {
        assert_eq!(normalize_ics_date("1234-56-8é"), None);
        assert_eq!(normalize_ics_date("1234567é"), None);
        assert_eq!(normalize_ics_date("01/02/202é"), None);
        assert_eq!(normalize_ics_date("2026-12-27"), Some("20261227".into()));
        assert_eq!(normalize_ics_date("20261227"), Some("20261227".into()));
        assert_eq!(normalize_ics_date("12/27/2026"), Some("20261227".into()));
        assert_eq!(normalize_ics_date(""), None);
    }
}

#![forbid(unsafe_code)]
//! Higher-education search, scholarships, entrance exams, and calendar export (`bs academia`).
//!
//! Zero mandatory API keys. Zero QS/THE scraping. Never calls the dead
//! `universities.hipolabs.com` host (uses cached raw GitHub JSON with ETag
//! conditional revalidation instead).
//!
//! Providers:
//! - **Universities**: OpenAlex `/institutions` (aggressively cached for keyless daily pool,
//!   optional `OPENALEX_API_KEY`), ROR API v2 (`types:education`), Urban Institute Education
//!   Data Portal (US IPEDS / College Scorecard net-price-by-income & acceptance rate), and
//!   cached Hipolabs raw GitHub JSON fallback.
//! - **Scholarships**: 12 official portals in [`crate::academia_data::SCHOLARSHIP_PORTALS`]
//!   with eligibility filtering, deterministic 0–100 profile scoring, and RFC 5545 `.ics` export.
//! - **Entrance Tests**: 22 verified timeless specs in [`crate::academia_data::ENTRANCE_TESTS`]
//!   with an optional `--live-dates` official-page fetcher that stops cleanly on CAPTCHA/WAF.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bs_core::cache::ConditionalMeta;
use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::academia_data::{
    ENTRANCE_TESTS, ERASMUS_EUROPA_SEARCH_API_URL, EXCHANGE_PROGRAMS, EntranceTestRecord,
    ExchangeProgramRecord, HIPOLABS_RAW_GITHUB_URL, OPENALEX_INSTITUTIONS_URL,
    REGIONAL_UNIVERSITY_REGISTRIES, ROR_ORGANIZATIONS_URL, RegionalRegistryRecord,
    SCHOLARSHIP_PORTALS, STUDENT_VISA_PORTALS, ScholarshipRecord, StudentVisaPortal,
    UK_STUDENT_VISA_GOV_API_URL, URBAN_EDUCATION_API_BASE, WIKIDATA_SPARQL_ENDPOINT,
};
use crate::cache::FileCache;
use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    api_get, elapsed_ms, encode_param, error_to_diagnostic, fetch_json, public_html_get,
    strip_html_tags, truncate_chars,
};

/// Aggressive TTL for OpenAlex, ROR, and Urban Institute IPEDS responses (24 hours).
pub const ACADEMIA_CACHE_TTL: Duration = Duration::from_secs(86_400);

/// Cache TTL for the Hipolabs raw GitHub JSON dataset (7 days, ETag-revalidated).
pub const HIPOLABS_CACHE_TTL: Duration = Duration::from_secs(7 * 86_400);

/// Environment variable name for optional OpenAlex API key.
pub const OPENALEX_API_KEY_ENV: &str = "OPENALEX_API_KEY";

/// Cache namespace used by default for `bs academia`.
pub const ACADEMIA_CACHE_NAMESPACE: &str = "academia";

/// Zero-key Directory of Open Access Journals (DOAJ) articles search API base URL.
pub const DOAJ_SEARCH_API_URL: &str = "https://doaj.org/api/search/articles";

/// Zero-key OpenAIRE Graph publications search API base URL.
pub const OPENAIRE_PUBLICATIONS_API_URL: &str = "https://api.openaire.eu/search/publications";

/// Lightweight normalized open-access scholarly work parsed from DOAJ or OpenAIRE JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAccessWork {
    /// Source identifier (`"doaj"` or `"openaire"`).
    pub source: String,
    /// Provider-local identifier.
    pub id: String,
    /// Publication title.
    pub title: String,
    /// Listed author names.
    pub authors: Vec<String>,
    /// Publication year if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u16>,
    /// DOI if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    /// Journal or venue name if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journal: Option<String>,
    /// Landing page or full-text URL if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Truncated plain-text abstract snippet.
    pub abstract_text: String,
}

/// Builds a zero-key DOAJ article search API URL.
#[must_use]
pub fn build_doaj_search_url(query: &str, page_size: usize) -> String {
    let clamped = page_size.clamp(1, 100);
    format!(
        "{DOAJ_SEARCH_API_URL}/{}?pageSize={clamped}",
        encode_param(query.trim())
    )
}

/// Parses a DOAJ `/api/search/articles` JSON response into [`OpenAccessWork`] items.
#[must_use]
pub fn parse_doaj_search_json(json: &Value, limit: usize) -> Vec<OpenAccessWork> {
    let Some(results) = json.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    results
        .iter()
        .take(limit.max(1))
        .filter_map(|row| {
            let bib = row.get("bibjson")?;
            let title = bib
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())?
                .to_string();
            let id = row
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let authors = bib
                .get("author")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a.get("name").and_then(Value::as_str))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let year = bib.get("year").and_then(|v| {
                v.as_str()
                    .and_then(|s| s.get(..4).and_then(|y| y.parse::<u16>().ok()))
                    .or_else(|| v.as_u64().and_then(|y| u16::try_from(y).ok()))
            });
            let doi = bib
                .get("identifier")
                .and_then(Value::as_array)
                .and_then(|arr| {
                    arr.iter().find_map(|ident| {
                        let kind = ident.get("type").and_then(Value::as_str)?;
                        if kind.eq_ignore_ascii_case("doi") {
                            ident
                                .get("id")
                                .and_then(Value::as_str)
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                        } else {
                            None
                        }
                    })
                });
            let journal = bib
                .pointer("/journal/title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let url = bib
                .get("link")
                .and_then(Value::as_array)
                .and_then(|arr| {
                    arr.iter()
                        .filter_map(|l| l.get("url").and_then(Value::as_str))
                        .map(str::trim)
                        .find(|s| !s.is_empty())
                })
                .map(str::to_string)
                .or_else(|| doi.as_deref().map(|d| format!("https://doi.org/{d}")));
            let abstract_text = bib
                .get("abstract")
                .and_then(Value::as_str)
                .map(|s| truncate_chars(&strip_html_tags(s), 400))
                .unwrap_or_default();
            Some(OpenAccessWork {
                source: "doaj".to_string(),
                id,
                title,
                authors,
                year,
                doi,
                journal,
                url,
                abstract_text,
            })
        })
        .collect()
}

/// Builds a zero-key OpenAIRE publications search API URL (`format=json`).
#[must_use]
pub fn build_openaire_search_url(query: &str, size: usize) -> String {
    let clamped = size.clamp(1, 100);
    format!(
        "{OPENAIRE_PUBLICATIONS_API_URL}?keywords={}&size={clamped}&format=json",
        encode_param(query.trim())
    )
}

fn openaire_dollar_str(val: Option<&Value>) -> Option<String> {
    let v = val?;
    if let Some(s) = v.as_str() {
        let t = s.trim();
        return (!t.is_empty()).then(|| t.to_string());
    }
    if let Some(s) = v.get("$").and_then(Value::as_str) {
        let t = s.trim();
        return (!t.is_empty()).then(|| t.to_string());
    }
    if let Some(arr) = v.as_array() {
        return arr.iter().find_map(|item| openaire_dollar_str(Some(item)));
    }
    None
}

/// Parses an OpenAIRE `/search/publications?format=json` response into [`OpenAccessWork`] items.
#[must_use]
pub fn parse_openaire_search_json(json: &Value, limit: usize) -> Vec<OpenAccessWork> {
    let Some(results) = json
        .pointer("/response/results/result")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    results
        .iter()
        .take(limit.max(1))
        .filter_map(|row| {
            let entity = row
                .pointer("/metadata/oaf:entity/oaf:result")
                .or_else(|| row.pointer("/metadata/oaf:result"))?;
            let title = openaire_dollar_str(entity.get("title"))?;
            let id = row
                .pointer("/header/dri:objIdentifier/$")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_default();
            let authors = match entity.get("creator") {
                Some(Value::Array(arr)) => arr
                    .iter()
                    .filter_map(|c| openaire_dollar_str(Some(c)))
                    .collect(),
                Some(single) => openaire_dollar_str(Some(single)).into_iter().collect(),
                None => Vec::new(),
            };
            let year = openaire_dollar_str(entity.get("dateofacceptance"))
                .and_then(|s| s.get(..4).and_then(|y| y.parse::<u16>().ok()));
            let doi = entity.get("pid").and_then(Value::as_array).and_then(|arr| {
                arr.iter().find_map(|p| {
                    let scheme = p
                        .get("@classid")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if scheme.eq_ignore_ascii_case("doi") {
                        openaire_dollar_str(Some(p))
                    } else {
                        None
                    }
                })
            });
            let journal = openaire_dollar_str(entity.get("journal"));
            let url = entity
                .pointer("/children/instance")
                .and_then(Value::as_array)
                .and_then(|arr| {
                    arr.iter()
                        .find_map(|inst| openaire_dollar_str(inst.pointer("/webresource/url")))
                })
                .or_else(|| doi.as_deref().map(|d| format!("https://doi.org/{d}")));
            let abstract_text = openaire_dollar_str(entity.get("description"))
                .map(|s| truncate_chars(&strip_html_tags(&s), 400))
                .unwrap_or_default();
            Some(OpenAccessWork {
                source: "openaire".to_string(),
                id,
                title,
                authors,
                year,
                doi,
                journal,
                url,
                abstract_text,
            })
        })
        .collect()
}

/// Per-source timeout for concurrent university metadata requests.
const ACADEMIA_SOURCE_TIMEOUT: Duration = Duration::from_secs(7);

/// Tighter timeout cap for Urban Institute IPEDS requests.
const URBAN_IPEDS_TIMEOUT: Duration = Duration::from_millis(3_500);

/// Short TTL for caching empty or timed-out Urban Institute IPEDS responses.
const URBAN_IPEDS_EMPTY_CACHE_TTL: Duration = Duration::from_secs(300);

/// Maximum US IPEDS directory rows enriched with admissions/finance detail requests.
const MAX_IPEDS_ENRICH_ROWS: usize = 5;

/// Concurrency cap for parallel IPEDS enrichment requests.
const IPEDS_ENRICH_CONCURRENCY: usize = 6;

/// Higher-education data source identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversitySource {
    /// OpenAlex `/institutions` REST API.
    OpenAlex,
    /// Research Organization Registry (ROR) API v2.
    Ror,
    /// Urban Institute Education Data Portal (US IPEDS / College Scorecard).
    UrbanIpeds,
    /// Cached Hipolabs raw GitHub JSON mirror.
    HipolabsGithub,
}

impl UniversitySource {
    /// Default concurrent zero-key university sources.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::OpenAlex,
            Self::Ror,
            Self::UrbanIpeds,
            Self::HipolabsGithub,
        ]
    }

    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenAlex => "openalex",
            Self::Ror => "ror",
            Self::UrbanIpeds => "urban_ipeds",
            Self::HipolabsGithub => "hipolabs_github",
        }
    }
}

/// Net price by family income bracket (US IPEDS / College Scorecard).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NetPriceBracket {
    /// Income bracket label (e.g. `"$0–$30,000"`).
    pub bracket: String,
    /// Average annual net price in USD.
    pub avg_net_price_usd: f64,
}

/// Normalized university record aggregated across OpenAlex, ROR, IPEDS, and Hipolabs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UniversityItem {
    /// Source-local or canonical institution ID.
    pub id: String,
    /// Institution display name.
    pub name: String,
    /// Country name if available.
    pub country: Option<String>,
    /// ISO-3166 alpha-2 country code if available.
    pub country_code: Option<String>,
    /// City/state location string if available.
    pub city: Option<String>,
    /// ROR identifier URL if known.
    pub ror_id: Option<String>,
    /// OpenAlex institution identifier if known.
    pub openalex_id: Option<String>,
    /// US IPEDS UnitID if known.
    pub unitid: Option<u64>,
    /// Official institution homepage URL if known.
    pub homepage: Option<String>,
    /// Known academic domains (e.g. `["mit.edu"]`).
    pub domains: Vec<String>,
    /// Total research works count (OpenAlex).
    pub works_count: Option<u64>,
    /// Total citation count (OpenAlex).
    pub cited_by_count: Option<u64>,
    /// Undergraduate acceptance rate in `[0.0, 1.0]` (IPEDS admissions).
    pub acceptance_rate: Option<f64>,
    /// Headline average annual net price in USD (IPEDS finance).
    pub avg_net_price_usd: Option<f64>,
    /// Net price breakdown by family income bracket (IPEDS finance).
    pub net_price_by_income: Vec<NetPriceBracket>,
    /// Published in-state tuition in USD if available.
    pub tuition_in_state_usd: Option<f64>,
    /// Published out-of-state tuition in USD if available.
    pub tuition_out_of_state_usd: Option<f64>,
    /// Originating source identifier.
    pub source: String,
    /// Ranking/deduplication score.
    pub score: f64,
}

/// Query parameters for [`search_universities`].
#[derive(Debug, Clone)]
pub struct UniversityQuery {
    /// Institution name or keyword query.
    pub query: String,
    /// Optional ISO-2 country code filter (e.g. `"US"`, `"DE"`, `"IN"`).
    pub country: Option<String>,
    /// Maximum deduplicated results to return.
    pub limit: usize,
    /// Sources to query concurrently.
    pub sources: Vec<UniversitySource>,
    /// Optional explicit OpenAlex API key (otherwise reads `OPENALEX_API_KEY` env var).
    pub openalex_api_key: Option<String>,
    /// Optional IPEDS academic year (defaults to `2022`).
    pub ipeds_year: u32,
    /// Bounded on-disk cache for OpenAlex, ROR, IPEDS, and Hipolabs JSON.
    pub cache: Option<FileCache>,
}

impl UniversityQuery {
    /// Creates a new university search query with default zero-key sources and file cache.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            country: None,
            limit: 15,
            sources: UniversitySource::defaults(),
            openalex_api_key: std::env::var(OPENALEX_API_KEY_ENV)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty()),
            ipeds_year: 2022,
            cache: Some(FileCache::new(ACADEMIA_CACHE_NAMESPACE)),
        }
    }
}

/// Side-by-side comparison payload for `--compare`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UniversityComparison {
    /// Compared institutions in requested order.
    pub universities: Vec<UniversityItem>,
    /// Metric column names present across the comparison table.
    pub fields: Vec<String>,
    /// Non-fatal warnings emitted while fetching institutions.
    pub warnings: Vec<PlatformDiagnostic>,
}

/// Searches universities across OpenAlex, ROR v2, Urban Institute IPEDS, and cached Hipolabs GitHub JSON.
pub async fn search_universities(
    fetcher: Arc<dyn Fetcher>,
    query: UniversityQuery,
) -> SocialResult<SocialSearchResponse<UniversityItem>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    if query.limit == 0 {
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        });
    }
    let started = Instant::now();
    let per_source = query.limit.clamp(5, 30);
    let sources = if query.sources.is_empty() {
        UniversitySource::defaults()
    } else {
        query.sources.clone()
    };

    let has_urban_ipeds = sources.contains(&UniversitySource::UrbanIpeds);
    let other_sources_ran = sources.iter().any(|s| *s != UniversitySource::UrbanIpeds);

    let mut set: JoinSet<(&'static str, f64, SocialResult<Vec<UniversityItem>>)> = JoinSet::new();
    for src in &sources {
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        let country = query.country.clone();
        let cache = query.cache.clone();
        let oa_key = query.openalex_api_key.clone();
        match src {
            UniversitySource::OpenAlex => {
                set.spawn(async move {
                    (
                        "openalex",
                        1.2,
                        with_academia_timeout(
                            "openalex",
                            fetch_openalex_institutions(
                                &*f,
                                &q,
                                country.as_deref(),
                                per_source,
                                oa_key.as_deref(),
                                cache.as_ref(),
                            ),
                        )
                        .await,
                    )
                });
            }
            UniversitySource::Ror => {
                set.spawn(async move {
                    (
                        "ror",
                        1.15,
                        with_academia_timeout(
                            "ror",
                            fetch_ror_organizations(
                                &*f,
                                &q,
                                country.as_deref(),
                                per_source,
                                cache.as_ref(),
                            ),
                        )
                        .await,
                    )
                });
            }
            UniversitySource::UrbanIpeds => {
                // Deferred post-match until primary sources finish.
            }
            UniversitySource::HipolabsGithub => {
                set.spawn(async move {
                    (
                        "hipolabs_github",
                        0.85,
                        with_academia_timeout(
                            "hipolabs_github",
                            fetch_hipolabs_github(
                                &*f,
                                &q,
                                country.as_deref(),
                                per_source,
                                cache.as_ref(),
                            ),
                        )
                        .await,
                    )
                });
            }
        }
    }

    let mut batches = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_name, weight, Ok(items))) => batches.push((weight, items)),
            Ok((name, _weight, Err(err))) => warnings.push(error_to_diagnostic(name, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "universities".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    let country_allows_ipeds = query
        .country
        .as_deref()
        .is_none_or(|c| c.eq_ignore_ascii_case("US") || c.eq_ignore_ascii_case("USA"));
    let matched_us = batches
        .iter()
        .flat_map(|(_, items)| items.iter())
        .any(|item| {
            item.country_code
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case("US") || c.eq_ignore_ascii_case("USA"))
                || item.country.as_deref().is_some_and(|c| {
                    c.eq_ignore_ascii_case("United States")
                        || c.eq_ignore_ascii_case("United States of America")
                        || c.eq_ignore_ascii_case("USA")
                        || c.eq_ignore_ascii_case("US")
                })
        });
    if has_urban_ipeds && country_allows_ipeds && (!other_sources_ran || matched_us) {
        match fetch_urban_ipeds(
            Arc::clone(&fetcher),
            trimmed,
            query.ipeds_year,
            per_source,
            query.cache.as_ref(),
        )
        .await
        {
            Ok(items) => batches.push((1.1, items)),
            Err(err) => warnings.push(error_to_diagnostic("urban_ipeds", err)),
        }
    }

    let items = dedup_and_merge_universities(batches, query.limit);
    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

async fn with_academia_timeout<F>(source: &str, fut: F) -> SocialResult<Vec<UniversityItem>>
where
    F: std::future::Future<Output = SocialResult<Vec<UniversityItem>>>,
{
    match tokio::time::timeout(ACADEMIA_SOURCE_TIMEOUT, fut).await {
        Ok(res) => res,
        Err(_) => {
            let _ = source;
            Err(SocialError::Fetch(bs_core::BeastError::Timeout))
        }
    }
}

/// Fetches top matches for multiple university names and builds a side-by-side comparison.
pub async fn compare_universities(
    fetcher: Arc<dyn Fetcher>,
    names: &[String],
    country: Option<&str>,
    cache: Option<FileCache>,
) -> SocialResult<UniversityComparison> {
    if names.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let effective_cache = cache.or_else(|| Some(FileCache::new(ACADEMIA_CACHE_NAMESPACE)));
    let mut universities = Vec::new();
    let mut warnings = Vec::new();

    for name in names {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut q = UniversityQuery::new(trimmed);
        q.country = country.map(str::to_string);
        q.limit = 5;
        q.cache = effective_cache.clone();
        match search_universities(Arc::clone(&fetcher), q).await {
            Ok(resp) => {
                warnings.extend(resp.warnings);
                if let Some(best) = resp.items.into_iter().next() {
                    universities.push(best);
                }
            }
            Err(err) => warnings.push(error_to_diagnostic("compare", err)),
        }
    }

    Ok(UniversityComparison {
        universities,
        fields: vec![
            "name".to_string(),
            "country_code".to_string(),
            "city".to_string(),
            "acceptance_rate".to_string(),
            "avg_net_price_usd".to_string(),
            "net_price_by_income".to_string(),
            "works_count".to_string(),
            "cited_by_count".to_string(),
            "homepage".to_string(),
        ],
        warnings,
    })
}

/// Deduplicates and merges university metadata across sources using RRF scoring.
#[must_use]
pub fn dedup_and_merge_universities(
    batches: Vec<(f64, Vec<UniversityItem>)>,
    limit: usize,
) -> Vec<UniversityItem> {
    let k = 60.0_f64;
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut items: Vec<UniversityItem> = Vec::new();

    for (weight, batch) in batches {
        for (idx, mut item) in batch.into_iter().enumerate() {
            let key = university_dedup_key(&item);
            let contrib = weight / (k + (idx + 1) as f64);
            if let Some(&slot) = by_key.get(&key) {
                let existing = &mut items[slot];
                existing.score += contrib;
                if existing.country.is_none() {
                    existing.country = item.country;
                }
                if existing.country_code.is_none() {
                    existing.country_code = item.country_code;
                }
                if existing.city.is_none() {
                    existing.city = item.city;
                }
                if existing.ror_id.is_none() {
                    existing.ror_id = item.ror_id;
                }
                if existing.openalex_id.is_none() {
                    existing.openalex_id = item.openalex_id;
                }
                if existing.unitid.is_none() {
                    existing.unitid = item.unitid;
                }
                if existing.homepage.is_none() {
                    existing.homepage = item.homepage;
                }
                if existing.works_count.is_none() {
                    existing.works_count = item.works_count;
                }
                if existing.cited_by_count.is_none() {
                    existing.cited_by_count = item.cited_by_count;
                }
                if existing.acceptance_rate.is_none() {
                    existing.acceptance_rate = item.acceptance_rate;
                }
                if existing.avg_net_price_usd.is_none() {
                    existing.avg_net_price_usd = item.avg_net_price_usd;
                }
                if existing.net_price_by_income.is_empty() && !item.net_price_by_income.is_empty() {
                    existing.net_price_by_income = item.net_price_by_income;
                }
                if existing.tuition_in_state_usd.is_none() {
                    existing.tuition_in_state_usd = item.tuition_in_state_usd;
                }
                if existing.tuition_out_of_state_usd.is_none() {
                    existing.tuition_out_of_state_usd = item.tuition_out_of_state_usd;
                }
                for dom in item.domains {
                    if !existing
                        .domains
                        .iter()
                        .any(|d| d.eq_ignore_ascii_case(&dom))
                    {
                        existing.domains.push(dom);
                    }
                }
            } else {
                let slot = items.len();
                item.score = contrib;
                by_key.insert(key, slot);
                items.push(item);
            }
        }
    }

    items.sort_by(|a, b| b.score.total_cmp(&a.score));
    if limit > 0 && items.len() > limit {
        items.truncate(limit);
    }
    items
}

fn university_dedup_key(item: &UniversityItem) -> String {
    if let Some(ref ror) = item.ror_id {
        let norm = ror.trim().to_ascii_lowercase();
        if !norm.is_empty() {
            return format!("ror:{norm}");
        }
    }
    if let Some(unitid) = item.unitid {
        return format!("ipeds:{unitid}");
    }
    let norm_name: String = item
        .name
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let cc = item
        .country_code
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();
    if !norm_name.is_empty() {
        return format!("name:{norm_name}|{cc}");
    }
    format!("id:{}", item.id.to_ascii_lowercase())
}

async fn fetch_openalex_institutions(
    fetcher: &dyn Fetcher,
    query: &str,
    country: Option<&str>,
    limit: usize,
    api_key: Option<&str>,
    cache: Option<&FileCache>,
) -> SocialResult<Vec<UniversityItem>> {
    let mut url = format!(
        "{OPENALEX_INSTITUTIONS_URL}?search={}&per-page={}",
        encode_param(query),
        limit.clamp(1, 50)
    );
    if let Some(cc) = country.map(str::trim).filter(|c| c.len() == 2) {
        url.push_str(&format!("&filter=country_code:{}", cc.to_ascii_uppercase()));
    }
    let cache_key = format!("openalex:inst:{url}");
    if let Some(c) = cache
        && let Some(hit) = c.get::<Vec<UniversityItem>>(&cache_key)
    {
        return Ok(hit);
    }

    // Never include API key in cache key so cached responses are reusable across configs.
    let request_url = match api_key.map(str::trim).filter(|k| !k.is_empty()) {
        Some(key) => format!("{url}&api_key={}", encode_param(key)),
        None => url,
    };
    let json: Value = fetch_json(fetcher, api_get(request_url), "openalex").await?;
    let parsed = parse_openalex_institutions(&json);
    if let Some(c) = cache
        && !parsed.is_empty()
    {
        c.set(&cache_key, &parsed, ACADEMIA_CACHE_TTL);
    }
    Ok(parsed)
}

/// Parses an OpenAlex `/institutions` JSON payload into normalized [`UniversityItem`]s.
#[must_use]
pub fn parse_openalex_institutions(json: &Value) -> Vec<UniversityItem> {
    let Some(results) = json.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(results.len());
    for row in results {
        let Some(name) = row.get("display_name").and_then(Value::as_str) else {
            continue;
        };
        let oa_id = row.get("id").and_then(Value::as_str).map(str::to_string);
        let ror_id = row.get("ror").and_then(Value::as_str).map(str::to_string);
        let country_code = row
            .get("country_code")
            .and_then(Value::as_str)
            .map(str::to_ascii_uppercase);
        let city = row
            .get("geo")
            .and_then(|g| g.get("city"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let country = row
            .get("geo")
            .and_then(|g| g.get("country"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let homepage = row
            .get("homepage_url")
            .and_then(Value::as_str)
            .map(str::to_string);
        let works_count = row.get("works_count").and_then(Value::as_u64);
        let cited_by_count = row.get("cited_by_count").and_then(Value::as_u64);
        out.push(UniversityItem {
            id: oa_id.clone().unwrap_or_else(|| name.to_string()),
            name: name.to_string(),
            country,
            country_code,
            city,
            ror_id,
            openalex_id: oa_id,
            unitid: None,
            homepage,
            domains: Vec::new(),
            works_count,
            cited_by_count,
            acceptance_rate: None,
            avg_net_price_usd: None,
            net_price_by_income: Vec::new(),
            tuition_in_state_usd: None,
            tuition_out_of_state_usd: None,
            source: "openalex".to_string(),
            score: 0.0,
        });
    }
    out
}

async fn fetch_ror_organizations(
    fetcher: &dyn Fetcher,
    query: &str,
    country: Option<&str>,
    limit: usize,
    cache: Option<&FileCache>,
) -> SocialResult<Vec<UniversityItem>> {
    let mut filter = "types:education".to_string();
    if let Some(cc) = country.map(str::trim).filter(|c| c.len() == 2) {
        filter.push_str(&format!(
            ",country.country_code:{}",
            cc.to_ascii_uppercase()
        ));
    }
    let url = format!(
        "{ROR_ORGANIZATIONS_URL}?query={}&filter={}",
        encode_param(query),
        encode_param(&filter)
    );
    let cache_key = format!("ror:org:{url}");
    if let Some(c) = cache
        && let Some(hit) = c.get::<Vec<UniversityItem>>(&cache_key)
    {
        return Ok(hit.into_iter().take(limit).collect());
    }
    let json: Value = fetch_json(fetcher, api_get(url), "ror").await?;
    let parsed = parse_ror_organizations(&json);
    if let Some(c) = cache
        && !parsed.is_empty()
    {
        c.set(&cache_key, &parsed, ACADEMIA_CACHE_TTL);
    }
    Ok(parsed.into_iter().take(limit).collect())
}

/// Parses a ROR API v2 `/organizations` JSON payload into normalized [`UniversityItem`]s.
#[must_use]
pub fn parse_ror_organizations(json: &Value) -> Vec<UniversityItem> {
    let Some(items) = json.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for row in items {
        let ror_id = row.get("id").and_then(Value::as_str).map(str::to_string);
        let name = row
            .get("names")
            .and_then(Value::as_array)
            .and_then(|names| {
                names
                    .iter()
                    .find(|n| {
                        n.get("types")
                            .and_then(Value::as_array)
                            .is_some_and(|t| t.iter().any(|v| v.as_str() == Some("ror_display")))
                    })
                    .or_else(|| names.first())
                    .and_then(|n| n.get("value"))
                    .and_then(Value::as_str)
            })
            .or_else(|| row.get("name").and_then(Value::as_str));
        let Some(name) = name else {
            continue;
        };

        let first_loc = row
            .get("locations")
            .and_then(Value::as_array)
            .and_then(|l| l.first())
            .and_then(|l| l.get("geonames_details"));
        let country_code = first_loc
            .and_then(|g| g.get("country_code"))
            .and_then(Value::as_str)
            .map(str::to_ascii_uppercase);
        let country = first_loc
            .and_then(|g| g.get("country_name"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let city = first_loc
            .and_then(|g| g.get("name"))
            .and_then(Value::as_str)
            .map(str::to_string);

        let homepage = row
            .get("links")
            .and_then(Value::as_array)
            .and_then(|links| {
                links
                    .iter()
                    .find(|l| l.get("type").and_then(Value::as_str) == Some("website"))
                    .or_else(|| links.first())
                    .and_then(|l| l.get("value"))
                    .and_then(Value::as_str)
            })
            .map(str::to_string);

        let domains: Vec<String> = row
            .get("domains")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        out.push(UniversityItem {
            id: ror_id.clone().unwrap_or_else(|| name.to_string()),
            name: name.to_string(),
            country,
            country_code,
            city,
            ror_id,
            openalex_id: None,
            unitid: None,
            homepage,
            domains,
            works_count: None,
            cited_by_count: None,
            acceptance_rate: None,
            avg_net_price_usd: None,
            net_price_by_income: Vec::new(),
            tuition_in_state_usd: None,
            tuition_out_of_state_usd: None,
            source: "ror".to_string(),
            score: 0.0,
        });
    }
    out
}

async fn fetch_urban_ipeds(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    year: u32,
    limit: usize,
    cache: Option<&FileCache>,
) -> SocialResult<Vec<UniversityItem>> {
    let fetch_limit = limit.clamp(1, 50);
    let dir_url = format!(
        "{URBAN_EDUCATION_API_BASE}/college-university/ipeds/directory/{year}/?inst_name={}&limit={fetch_limit}",
        encode_param(query)
    );
    let cache_key = format!("urban:ipeds:{year}:{}", query.to_ascii_lowercase());
    if let Some(c) = cache
        && let Some(hit) = c.get::<Vec<UniversityItem>>(&cache_key)
    {
        return Ok(hit.into_iter().take(limit).collect());
    }

    let started = Instant::now();
    let mut dir_req = api_get(dir_url);
    dir_req.max_bytes = 16 * 1024 * 1024;
    let dir_json: Value = match tokio::time::timeout(
        URBAN_IPEDS_TIMEOUT,
        fetch_json(fetcher.as_ref(), dir_req, "urban_ipeds"),
    )
    .await
    {
        Ok(Ok(json)) => json,
        Ok(Err(err)) => {
            if matches!(err, SocialError::Fetch(bs_core::BeastError::Timeout))
                && let Some(c) = cache
            {
                let empty: Vec<UniversityItem> = Vec::new();
                c.set(&cache_key, &empty, URBAN_IPEDS_EMPTY_CACHE_TTL);
            }
            return Err(err);
        }
        Err(_) => {
            if let Some(c) = cache {
                let empty: Vec<UniversityItem> = Vec::new();
                c.set(&cache_key, &empty, URBAN_IPEDS_EMPTY_CACHE_TTL);
            }
            return Err(SocialError::Fetch(bs_core::BeastError::Timeout));
        }
    };
    let mut items = parse_urban_ipeds_directory(&dir_json);
    items.truncate(limit);

    if items.is_empty() {
        if let Some(c) = cache {
            c.set(&cache_key, &items, URBAN_IPEDS_EMPTY_CACHE_TTL);
        }
        return Ok(items);
    }

    // Parallelize admissions + finance enrichment for the top N matched institutions.
    let enrich_count = items.len().min(MAX_IPEDS_ENRICH_ROWS);
    let enrich_budget = URBAN_IPEDS_TIMEOUT.saturating_sub(started.elapsed());
    if !enrich_budget.is_zero() {
        let sem = Arc::new(tokio::sync::Semaphore::new(IPEDS_ENRICH_CONCURRENCY));
        let mut join_set = JoinSet::new();
        for (idx, item) in items.iter().take(enrich_count).enumerate() {
            let Some(unitid) = item.unitid else { continue };
            let f = Arc::clone(&fetcher);
            let sem = Arc::clone(&sem);
            join_set.spawn(async move {
                let Ok(_permit) = sem.acquire_owned().await else {
                    return (idx, unitid, None, None);
                };
                let adm_url = format!(
                    "{URBAN_EDUCATION_API_BASE}/college-university/ipeds/admissions-enrollment/{year}/?unitid={unitid}"
                );
                let fin_url = format!(
                    "{URBAN_EDUCATION_API_BASE}/college-university/scorecard/student-characteristics/aid-application/{year}/?unitid={unitid}"
                );
                let (adm_res, fin_res) = tokio::join!(
                    tokio::time::timeout(
                        enrich_budget,
                        fetch_json::<Value>(f.as_ref(), api_get(adm_url), "urban_ipeds"),
                    ),
                    tokio::time::timeout(
                        enrich_budget,
                        fetch_json::<Value>(f.as_ref(), api_get(fin_url), "urban_ipeds"),
                    ),
                );
                let adm_json = adm_res.ok().and_then(Result::ok);
                let fin_json = fin_res.ok().and_then(Result::ok);
                (idx, unitid, adm_json, fin_json)
            });
        }

        while let Some(joined) = join_set.join_next().await {
            let Ok((idx, unitid, adm_json, fin_json)) = joined else {
                continue;
            };
            let Some(item) = items.get_mut(idx) else {
                continue;
            };
            if let Some(adm_json) = adm_json {
                let adm_map = parse_urban_ipeds_admissions(&adm_json);
                if let Some(rate) = adm_map.get(&unitid) {
                    item.acceptance_rate = Some(*rate);
                }
            }
            if let Some(fin_json) = fin_json {
                let fin_map = parse_urban_ipeds_finance(&fin_json);
                if let Some(brackets) = fin_map.get(&unitid) {
                    if item.avg_net_price_usd.is_none() {
                        item.avg_net_price_usd = brackets.first().map(|b| b.avg_net_price_usd);
                    }
                    item.net_price_by_income = brackets.clone();
                }
            }
        }
    }

    if let Some(c) = cache {
        c.set(&cache_key, &items, ACADEMIA_CACHE_TTL);
    }
    Ok(items)
}

/// Parses Urban Institute IPEDS directory JSON rows into normalized [`UniversityItem`]s.
#[must_use]
pub fn parse_urban_ipeds_directory(json: &Value) -> Vec<UniversityItem> {
    let Some(results) = json.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(results.len());
    for row in results {
        let Some(name) = row.get("inst_name").and_then(Value::as_str) else {
            continue;
        };
        let unitid = row.get("unitid").and_then(Value::as_u64);
        let city = match (
            row.get("city").and_then(Value::as_str),
            row.get("state_abbr").and_then(Value::as_str),
        ) {
            (Some(c), Some(s)) if !c.is_empty() && !s.is_empty() => Some(format!("{c}, {s}")),
            (Some(c), _) if !c.is_empty() => Some(c.to_string()),
            _ => None,
        };
        let homepage = row.get("url_school").and_then(Value::as_str).map(|u| {
            if u.starts_with("http://") || u.starts_with("https://") {
                u.to_string()
            } else {
                format!("https://{u}")
            }
        });
        let avg_net_price_usd = row
            .get("avg_net_price")
            .or_else(|| row.get("net_price"))
            .and_then(Value::as_f64);
        let acceptance_rate = row
            .get("admission_rate")
            .and_then(Value::as_f64)
            .filter(|r| (0.0..=1.0).contains(r));
        let tuition_in_state_usd = row.get("tuition_in_state").and_then(Value::as_f64);
        let tuition_out_of_state_usd = row.get("tuition_out_of_state").and_then(Value::as_f64);

        out.push(UniversityItem {
            id: unitid
                .map(|u| format!("ipeds:{u}"))
                .unwrap_or_else(|| name.to_string()),
            name: name.to_string(),
            country: Some("United States".to_string()),
            country_code: Some("US".to_string()),
            city,
            ror_id: None,
            openalex_id: None,
            unitid,
            homepage,
            domains: Vec::new(),
            works_count: None,
            cited_by_count: None,
            acceptance_rate,
            avg_net_price_usd,
            net_price_by_income: Vec::new(),
            tuition_in_state_usd,
            tuition_out_of_state_usd,
            source: "urban_ipeds".to_string(),
            score: 0.0,
        });
    }
    out
}

/// Parses Urban Institute IPEDS admissions JSON into `unitid -> acceptance_rate`.
#[must_use]
pub fn parse_urban_ipeds_admissions(json: &Value) -> HashMap<u64, f64> {
    let mut map = HashMap::new();
    let Some(results) = json.get("results").and_then(Value::as_array) else {
        return map;
    };
    for row in results {
        let Some(unitid) = row.get("unitid").and_then(Value::as_u64) else {
            continue;
        };
        if let Some(rate) = row
            .get("admission_rate")
            .and_then(Value::as_f64)
            .filter(|r| (0.0..=1.0).contains(r))
        {
            map.insert(unitid, rate);
            continue;
        }
        let applied = row.get("number_applied").and_then(Value::as_f64);
        let admitted = row.get("number_admitted").and_then(Value::as_f64);
        if let (Some(app), Some(adm)) = (applied, admitted)
            && app > 0.0
            && adm >= 0.0
            && adm <= app
        {
            map.insert(unitid, (adm / app).clamp(0.0, 1.0));
        }
    }
    map
}

/// Parses Urban Institute IPEDS / Scorecard net-price-by-income rows into `unitid -> Vec<NetPriceBracket>`.
#[must_use]
pub fn parse_urban_ipeds_finance(json: &Value) -> HashMap<u64, Vec<NetPriceBracket>> {
    const FIELDS: &[(&str, &str)] = &[
        ("net_price_0_30000", "$0–$30,000"),
        ("net_price_30001_48000", "$30,001–$48,000"),
        ("net_price_48001_75000", "$48,001–$75,000"),
        ("net_price_75001_110000", "$75,001–$110,000"),
        ("net_price_110001_plus", "$110,001+"),
        ("avg_net_price_public", "Average (Public)"),
        ("avg_net_price_private", "Average (Private)"),
    ];
    let mut map = HashMap::new();
    let Some(results) = json.get("results").and_then(Value::as_array) else {
        return map;
    };
    for row in results {
        let Some(unitid) = row.get("unitid").and_then(Value::as_u64) else {
            continue;
        };
        let mut brackets = Vec::new();
        for &(key, label) in FIELDS {
            if let Some(val) = row.get(key).and_then(Value::as_f64)
                && val.is_finite()
                && val >= 0.0
            {
                brackets.push(NetPriceBracket {
                    bracket: label.to_string(),
                    avg_net_price_usd: val,
                });
            }
        }
        if !brackets.is_empty() {
            map.insert(unitid, brackets);
        }
    }
    map
}

async fn fetch_hipolabs_github(
    fetcher: &dyn Fetcher,
    query: &str,
    country: Option<&str>,
    limit: usize,
    cache: Option<&FileCache>,
) -> SocialResult<Vec<UniversityItem>> {
    let cache_key = "hipolabs:raw_github:world_universities_and_domains";

    if let Some(c) = cache
        && let Some(raw_json) = c.get::<Value>(cache_key)
    {
        return Ok(parse_hipolabs_github_json(&raw_json, query, country, limit));
    }

    let mut req = api_get(HIPOLABS_RAW_GITHUB_URL);
    req.max_bytes = 8 * 1024 * 1024;
    if let Some(c) = cache
        && let Some(meta) = c.get_conditional_meta(cache_key)
    {
        for (name, value) in meta.request_headers() {
            req.headers.push((name.to_string(), value));
        }
    }

    let resp = fetcher.fetch(req).await?;
    if resp.status == 304
        && let Some(c) = cache
        && let Some(raw_json) = c.get::<Value>(cache_key)
    {
        return Ok(parse_hipolabs_github_json(&raw_json, query, country, limit));
    }
    crate::util::check_status(&resp, "hipolabs_github")?;

    let json: Value = serde_json::from_slice(&resp.body).map_err(|e| SocialError::Parse {
        source_name: "hipolabs_github".to_string(),
        detail: e.to_string(),
    })?;

    if let Some(c) = cache {
        c.set(cache_key, &json, HIPOLABS_CACHE_TTL);
        if let Some(meta) = ConditionalMeta::from_headers(&resp.headers) {
            c.set_conditional_meta(cache_key, &meta, HIPOLABS_CACHE_TTL);
        }
    }

    Ok(parse_hipolabs_github_json(&json, query, country, limit))
}

/// Filters and parses the cached Hipolabs raw GitHub JSON array.
#[must_use]
pub fn parse_hipolabs_github_json(
    json: &Value,
    query: &str,
    country: Option<&str>,
    limit: usize,
) -> Vec<UniversityItem> {
    let Some(rows) = json.as_array() else {
        return Vec::new();
    };
    let q_lower = query.trim().to_ascii_lowercase();
    let country_lower = country.map(|c| c.trim().to_ascii_lowercase());
    let mut out = Vec::new();

    for row in rows {
        let Some(name) = row.get("name").and_then(Value::as_str) else {
            continue;
        };
        let cc = row
            .get("alpha_two_code")
            .and_then(Value::as_str)
            .map(str::to_ascii_uppercase);
        let country_name = row
            .get("country")
            .and_then(Value::as_str)
            .map(str::to_string);

        if let Some(ref filter) = country_lower
            && !filter.is_empty()
        {
            let matches_cc = cc
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(filter));
            let matches_name = country_name
                .as_deref()
                .is_some_and(|c| c.to_ascii_lowercase().contains(filter));
            if !matches_cc && !matches_name {
                continue;
            }
        }

        let domains: Vec<String> = row
            .get("domains")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        let matches_query = q_lower.is_empty()
            || name.to_ascii_lowercase().contains(&q_lower)
            || domains
                .iter()
                .any(|d| d.to_ascii_lowercase().contains(&q_lower));
        if !matches_query {
            continue;
        }

        let homepage = row
            .get("web_pages")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .map(str::to_string);

        out.push(UniversityItem {
            id: format!("hipolabs:{name}"),
            name: name.to_string(),
            country: country_name,
            country_code: cc,
            city: row
                .get("state-province")
                .and_then(Value::as_str)
                .map(str::to_string),
            ror_id: None,
            openalex_id: None,
            unitid: None,
            homepage,
            domains,
            works_count: None,
            cited_by_count: None,
            acceptance_rate: None,
            avg_net_price_usd: None,
            net_price_by_income: Vec::new(),
            tuition_in_state_usd: None,
            tuition_out_of_state_usd: None,
            source: "hipolabs_github".to_string(),
            score: 0.0,
        });
        if limit > 0 && out.len() >= limit {
            break;
        }
    }
    out
}

/// Optional applicant profile used for local 0–100 scholarship eligibility scoring.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScholarshipProfile {
    /// Applicant citizenship/origin country code or name (e.g. `"IN"`, `"NG"`, `"US"`).
    pub origin_country: Option<String>,
    /// Target study level (`ug`, `masters`, `phd`, `postdoc`, `non_degree`).
    pub target_level: Option<String>,
    /// Preferred host countries (e.g. `["UK", "DE", "US"]`).
    #[serde(default)]
    pub preferred_countries: Vec<String>,
    /// Applicant field(s) of study (e.g. `["computer science", "ai"]`).
    #[serde(default)]
    pub fields: Vec<String>,
    /// Standardized tests already taken or planned (e.g. `["IELTS", "GRE"]`).
    #[serde(default)]
    pub tests_taken: Vec<String>,
    /// Whether full funding is required.
    #[serde(default)]
    pub needs_full_funding: bool,
}

/// Query parameters for [`search_scholarships`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScholarshipQuery {
    /// Free-text keyword filter (name, provider, host country, field).
    pub query: Option<String>,
    /// Filter by host country code/name.
    pub host_country: Option<String>,
    /// Filter by origin country code/name.
    pub origin_country: Option<String>,
    /// Filter by degree level (`ug|masters|phd|postdoc|non_degree`).
    pub level: Option<String>,
    /// Filter by academic field.
    pub field: Option<String>,
    /// Filter by funding type (`full`, `partial`).
    pub funding_type: Option<String>,
    /// Optional local eligibility profile for 0–100 scoring.
    pub profile: Option<ScholarshipProfile>,
    /// Maximum scholarships returned (0 = all matching).
    pub limit: usize,
}

/// Scholarship record paired with a deterministic 0–100 local eligibility score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoredScholarship {
    /// Normalized scholarship record.
    pub scholarship: ScholarshipRecord,
    /// Deterministic local fit/eligibility score in `0..=100`.
    pub eligibility_score: u8,
    /// Criteria matched against the query/profile.
    pub matched_criteria: Vec<String>,
    /// Criteria missing or unverified for the profile.
    pub missing_criteria: Vec<String>,
}

/// Computes a deterministic 0–100 eligibility fit score for a scholarship against a local profile.
#[must_use]
pub fn score_scholarship(
    record: &ScholarshipRecord,
    profile: &ScholarshipProfile,
) -> ScoredScholarship {
    let mut score: u32 = 0;
    let mut matched = Vec::new();
    let mut missing = Vec::new();

    // 1. Origin eligibility (25 points)
    match profile.origin_country.as_deref().map(str::trim) {
        Some(origin) if !origin.is_empty() => {
            let origin_upper = origin.to_ascii_uppercase();
            let open_any = record
                .origin_country
                .iter()
                .any(|c| c.eq_ignore_ascii_case("ANY"));
            let exact = record
                .origin_country
                .iter()
                .any(|c| c.eq_ignore_ascii_case(&origin_upper));
            let non_uk = record
                .origin_country
                .iter()
                .any(|c| c.eq_ignore_ascii_case("NON_UK"))
                && origin_upper != "UK"
                && origin_upper != "GB";
            if open_any || exact || non_uk {
                score += 25;
                matched.push(format!("origin_country:{origin_upper}"));
            } else {
                // Regional lists (e.g. COMMONWEALTH, INDO_PACIFIC) require manual confirmation.
                score += 10;
                missing.push(format!(
                    "verify_origin_eligibility:{origin_upper} in {:?}",
                    record.origin_country
                ));
            }
        }
        _ => {
            score += 15;
        }
    }

    // 2. Target study level (25 points)
    match profile.target_level.as_deref().map(str::trim) {
        Some(lvl) if !lvl.is_empty() => {
            let lvl_lower = lvl.to_ascii_lowercase();
            if record
                .level
                .iter()
                .any(|l| l.eq_ignore_ascii_case(&lvl_lower))
            {
                score += 25;
                matched.push(format!("level:{lvl_lower}"));
            } else {
                missing.push(format!("level_mismatch:{lvl_lower}"));
            }
        }
        _ => {
            score += 15;
        }
    }

    // 3. Host country preference (20 points)
    if profile.preferred_countries.is_empty() {
        score += 15;
    } else if profile
        .preferred_countries
        .iter()
        .any(|c| c.eq_ignore_ascii_case(&record.host_country))
    {
        score += 20;
        matched.push(format!("host_country:{}", record.host_country));
    } else {
        missing.push(format!(
            "host_country_not_preferred:{}",
            record.host_country
        ));
    }

    // 4. Field match (15 points)
    let allows_all_fields = record.field.iter().any(|f| f.eq_ignore_ascii_case("all"));
    let specific_match = !profile.fields.is_empty()
        && profile.fields.iter().any(|pf| {
            let p = pf.to_ascii_lowercase();
            record.field.iter().any(|rf| {
                let r = rf.to_ascii_lowercase();
                r != "all" && (r.contains(&p) || p.contains(&r))
            })
        });
    if profile.fields.is_empty() {
        score += 15;
        if allows_all_fields {
            matched.push("field:all".to_string());
        }
    } else if specific_match {
        score += 15;
        matched.push("field:matched".to_string());
    } else if allows_all_fields {
        score += 10;
        matched.push("field:all".to_string());
    } else {
        missing.push("field_mismatch".to_string());
    }

    // 5. Test readiness (10 points)
    if record.test_requirements.is_empty() {
        score += 10;
    } else if profile.tests_taken.is_empty() {
        missing.push(format!(
            "tests_needed:{}",
            record.test_requirements.join(", ")
        ));
    } else {
        let have: HashSet<String> = profile
            .tests_taken
            .iter()
            .map(|t| t.to_ascii_lowercase())
            .collect();
        let any_match = record.test_requirements.iter().any(|req| {
            let r = req.to_ascii_lowercase();
            have.iter().any(|h| r.contains(h) || h.contains(&r))
        });
        if any_match {
            score += 10;
            matched.push("tests:compatible".to_string());
        } else {
            missing.push(format!(
                "tests_needed:{}",
                record.test_requirements.join(", ")
            ));
        }
    }

    // 6. Funding requirement (5 points)
    if !profile.needs_full_funding || record.funding_type.eq_ignore_ascii_case("full") {
        score += 5;
        if record.funding_type.eq_ignore_ascii_case("full") {
            matched.push("funding:full".to_string());
        }
    } else {
        missing.push(format!("funding_type:{}", record.funding_type));
    }

    ScoredScholarship {
        scholarship: record.clone(),
        eligibility_score: score.min(100) as u8,
        matched_criteria: matched,
        missing_criteria: missing,
    }
}

/// Filters and scores the 12 official scholarship portals locally (zero network required).
pub fn search_scholarships(
    query: ScholarshipQuery,
) -> SocialResult<SocialSearchResponse<ScoredScholarship>> {
    let started = Instant::now();
    let q_lower = query
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let profile = query.profile.clone().unwrap_or_else(|| ScholarshipProfile {
        origin_country: query.origin_country.clone(),
        target_level: query.level.clone(),
        preferred_countries: query.host_country.clone().into_iter().collect(),
        fields: query.field.clone().into_iter().collect(),
        tests_taken: Vec::new(),
        needs_full_funding: query
            .funding_type
            .as_deref()
            .is_some_and(|f| f.eq_ignore_ascii_case("full")),
    });

    let mut items: Vec<ScoredScholarship> = SCHOLARSHIP_PORTALS
        .iter()
        .map(ScholarshipRecord::from)
        .filter(|rec| {
            if let Some(ref q) = q_lower
                && q != "all"
            {
                let hay = format!(
                    "{} {} {} {} {} {} {} {} {}",
                    rec.id,
                    rec.name,
                    rec.provider,
                    rec.host_country,
                    rec.origin_country.join(" "),
                    rec.level.join(" "),
                    rec.field.join(" "),
                    rec.funding_type,
                    rec.test_requirements.join(" ")
                )
                .to_ascii_lowercase();
                if !hay.contains(q) {
                    return false;
                }
            }
            if let Some(ref host) = query.host_country {
                let h = host.trim();
                if !h.is_empty()
                    && !h.eq_ignore_ascii_case("all")
                    && !rec.host_country.eq_ignore_ascii_case(h)
                {
                    return false;
                }
            }
            if let Some(ref origin) = query.origin_country {
                let o = origin.trim();
                if !o.is_empty() && !o.eq_ignore_ascii_case("all") {
                    let ok = rec.origin_country.iter().any(|c| {
                        c.eq_ignore_ascii_case("ANY")
                            || c.eq_ignore_ascii_case("ALL")
                            || c.eq_ignore_ascii_case(o)
                            || (c.eq_ignore_ascii_case("NON_UK")
                                && !o.eq_ignore_ascii_case("UK")
                                && !o.eq_ignore_ascii_case("GB"))
                    });
                    if !ok {
                        return false;
                    }
                }
            }
            if let Some(ref lvl) = query.level {
                let l = lvl.trim();
                if !l.is_empty()
                    && !l.eq_ignore_ascii_case("all")
                    && !rec.level.iter().any(|rl| rl.eq_ignore_ascii_case(l))
                {
                    return false;
                }
            }
            if let Some(ref funding) = query.funding_type {
                let f = funding.trim();
                if !f.is_empty()
                    && !f.eq_ignore_ascii_case("all")
                    && !rec.funding_type.eq_ignore_ascii_case(f)
                {
                    return false;
                }
            }
            if let Some(ref fld) = query.field {
                let fl = fld.trim().to_ascii_lowercase();
                if !fl.is_empty() && fl != "all" {
                    let aliases: &[&str] = match fl.as_str() {
                        "cs" | "computer science" | "comp sci" | "computing" => &[
                            "cs",
                            "computer science",
                            "computing",
                            "stem",
                            "engineering",
                            "technology",
                        ],
                        "engineering" | "eng" => &["engineering", "stem", "technology"],
                        "stem" => &[
                            "stem",
                            "science",
                            "technology",
                            "engineering",
                            "math",
                            "computer science",
                        ],
                        "science" | "sciences" => &["science", "sciences", "stem"],
                        _ => &[],
                    };
                    let ok = rec.field.iter().any(|f| {
                        let f_low = f.to_ascii_lowercase();
                        if f_low == "all" || f_low.contains(&fl) {
                            return true;
                        }
                        aliases.iter().any(|a| f_low.contains(a))
                    }) || (!aliases.is_empty()
                        && aliases
                            .iter()
                            .any(|a| rec.name.to_ascii_lowercase().contains(a)));
                    if !ok {
                        return false;
                    }
                }
            }
            true
        })
        .map(|rec| score_scholarship(&rec, &profile))
        .collect();

    items.sort_by(|a, b| {
        b.eligibility_score
            .cmp(&a.eligibility_score)
            .then_with(|| a.scholarship.name.cmp(&b.scholarship.name))
    });
    if query.limit > 0 && items.len() > query.limit {
        items.truncate(query.limit);
    }

    let requested_field = query
        .field
        .as_deref()
        .map(|f| f.trim().to_ascii_lowercase())
        .filter(|f| !f.is_empty() && f != "all");
    let mut warnings = Vec::new();
    if let Some(ref fl) = requested_field
        && !items.is_empty()
    {
        let has_specific_match = items.iter().any(|s| {
            s.scholarship
                .field
                .iter()
                .any(|f| !f.eq_ignore_ascii_case("all") && f.to_ascii_lowercase().contains(fl))
        });
        if !has_specific_match {
            warnings.push(PlatformDiagnostic::SourceError {
                platform: "scholarships".to_string(),
                detail: format!(
                    "field '{fl}' matched zero field-specific portals; showing general ('all') scholarships only"
                ),
            });
        }
    }
    if items.is_empty()
        && let Some(ref q) = q_lower
        && q != "all"
    {
        warnings.push(PlatformDiagnostic::SourceError {
            platform: "scholarships".to_string(),
            detail: format!(
                "query '{q}' matched 0 portals in the static scholarship catalog ({} portals); try a broader keyword or omit the query",
                SCHOLARSHIP_PORTALS.len()
            ),
        });
    }

    Ok(SocialSearchResponse {
        query: q_lower.unwrap_or_else(|| "all".to_string()),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Event record for RFC 5545 `.ics` academic calendar export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcademicCalendarEvent {
    /// Stable unique identifier (without spaces).
    pub uid: String,
    /// Event title (`SUMMARY`).
    pub summary: String,
    /// Detailed event description (`DESCRIPTION`).
    pub description: String,
    /// Official reference URL (`URL`).
    pub url: String,
    /// All-day date formatted as `YYYYMMDD`.
    pub dtstart: String,
    /// Optional location (`LOCATION`).
    pub location: Option<String>,
}

/// Converts scholarship records into draft calendar reminders using a caller-supplied `year`.
#[must_use]
pub fn scholarships_to_calendar_events(
    records: &[ScholarshipRecord],
    year: u32,
) -> Vec<AcademicCalendarEvent> {
    records
        .iter()
        .enumerate()
        .map(|(idx, rec)| AcademicCalendarEvent {
            uid: format!("{}@beast-search.local", rec.id),
            summary: format!("Scholarship Check: {}", rec.name),
            description: format!(
                "{} — {}. Verify exact cycle deadline on official portal.",
                rec.provider,
                rec.deadline
                    .as_deref()
                    .unwrap_or("Annual cycle; verify official portal")
            ),
            url: rec.source_url.clone(),
            dtstart: format!("{year:04}09{:02}", (idx % 28) + 1),
            location: Some(rec.host_country.clone()),
        })
        .collect()
}

/// Exports academic deadlines/reminders as an RFC 5545 compliant iCalendar (`.ics`) string.
#[must_use]
pub fn export_academic_ics(events: &[AcademicCalendarEvent], calendar_name: &str) -> String {
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//Beast Search//Academia//EN".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        "METHOD:PUBLISH".to_string(),
        format!("X-WR-CALNAME:{}", escape_ics_text(calendar_name)),
    ];

    for ev in events {
        lines.push("BEGIN:VEVENT".to_string());
        lines.push(format!("UID:{}", escape_ics_text(&ev.uid)));
        lines.push(format!(
            "DTSTART;VALUE=DATE:{}",
            sanitize_ics_date(&ev.dtstart)
        ));
        lines.push(format!("SUMMARY:{}", escape_ics_text(&ev.summary)));
        if !ev.description.trim().is_empty() {
            lines.push(format!("DESCRIPTION:{}", escape_ics_text(&ev.description)));
        }
        if !ev.url.trim().is_empty() {
            lines.push(format!("URL:{}", ev.url.trim()));
        }
        if let Some(ref loc) = ev.location
            && !loc.trim().is_empty()
        {
            lines.push(format!("LOCATION:{}", escape_ics_text(loc)));
        }
        lines.push("END:VEVENT".to_string());
    }
    lines.push("END:VCALENDAR".to_string());

    let mut out = String::new();
    for line in lines {
        out.push_str(&fold_ics_line(&line));
        out.push_str("\r\n");
    }
    out
}

fn escape_ics_text(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace(['\n', '\r'], "\\n")
}

fn sanitize_ics_date(raw: &str) -> String {
    let digits: String = raw.chars().filter(char::is_ascii_digit).take(8).collect();
    if digits.len() == 8 {
        digits
    } else {
        "20260901".to_string()
    }
}

fn fold_ics_line(line: &str) -> String {
    const MAX_OCTETS: usize = 75;
    if line.len() <= MAX_OCTETS {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len() + 8);
    let mut line_bytes = 0usize;
    for ch in line.chars() {
        let len = ch.len_utf8();
        if line_bytes + len > MAX_OCTETS && line_bytes > 0 {
            out.push_str("\r\n ");
            line_bytes = 1;
        }
        out.push(ch);
        line_bytes += len;
    }
    out
}

/// Query parameters for [`search_entrance_tests`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntranceTestQuery {
    /// Keyword, exam name, ID, or alias (empty returns all matching exams).
    pub query: Option<String>,
    /// Filter by country code (e.g. `"US"`, `"IN"`, `"UK"`).
    pub country: Option<String>,
    /// Filter by target level (`ug`, `masters`, `phd`, `professional`, `civil_service`, `language`).
    pub target_level: Option<String>,
    /// When `true` and a `Fetcher` is supplied, fetch official URLs for live date notices
    /// (stopping cleanly on CAPTCHA/WAF).
    #[serde(default)]
    pub live_dates: bool,
    /// Maximum number of exams returned (0 = all matching).
    pub limit: usize,
}

/// Status result for an optional `--live-dates` official page check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveDateResult {
    /// Exam ID checked.
    pub exam_id: String,
    /// `"ok"`, `"captcha_blocked"`, `"unavailable"`, or `"skipped"`.
    pub status: String,
    /// Official URL fetched.
    pub source_url: String,
    /// Short date/deadline snippets extracted from the official page.
    pub snippets: Vec<String>,
    /// Human-readable diagnostic note.
    pub note: Option<String>,
}

/// Search item returned by [`search_entrance_tests`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntranceTestSearchItem {
    /// Timeless entrance exam specification.
    pub spec: EntranceTestRecord,
    /// Optional live-date check result (only populated when `live_dates = true`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_dates: Option<LiveDateResult>,
}

/// Searches the 22 verified timeless entrance exam specs, with optional `--live-dates` checks.
pub async fn search_entrance_tests(
    fetcher: Option<Arc<dyn Fetcher>>,
    query: EntranceTestQuery,
) -> SocialResult<SocialSearchResponse<EntranceTestSearchItem>> {
    let started = Instant::now();
    let q_lower = query
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let country_upper = query
        .country
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);
    let level_lower = query
        .target_level
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let mut matched: Vec<EntranceTestRecord> = ENTRANCE_TESTS
        .iter()
        .map(EntranceTestRecord::from)
        .filter(|rec| {
            if let Some(ref q) = q_lower {
                let hay = format!(
                    "{} {} {} {} {}",
                    rec.id,
                    rec.name,
                    rec.aliases.join(" "),
                    rec.exam_body,
                    rec.countries.join(" ")
                )
                .to_ascii_lowercase();
                if !hay.contains(q) {
                    return false;
                }
            }
            if let Some(ref cc) = country_upper {
                let ok = rec
                    .countries
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(cc) || c.eq_ignore_ascii_case("GLOBAL"));
                if !ok {
                    return false;
                }
            }
            if let Some(ref lvl) = level_lower
                && !rec.target_level.iter().any(|l| l.eq_ignore_ascii_case(lvl))
            {
                return false;
            }
            true
        })
        .collect();

    if query.limit > 0 && matched.len() > query.limit {
        matched.truncate(query.limit);
    }

    let mut items = Vec::with_capacity(matched.len());
    let mut warnings = Vec::new();
    for spec in matched {
        let live_dates = if query.live_dates {
            match fetcher {
                Some(ref f) => {
                    let res = fetch_live_exam_dates(&**f, &spec).await;
                    if res.status == "captcha_blocked" {
                        warnings.push(PlatformDiagnostic::AuthRequired {
                            platform: format!("exam:{}", spec.id),
                            hint: res.note.clone().unwrap_or_else(|| {
                                "Official portal gated by CAPTCHA/WAF; open in browser.".to_string()
                            }),
                        });
                    }
                    Some(res)
                }
                None => Some(LiveDateResult {
                    exam_id: spec.id.clone(),
                    status: "skipped".to_string(),
                    source_url: spec.official_url.clone(),
                    snippets: Vec::new(),
                    note: Some("No HTTP fetcher supplied for --live-dates.".to_string()),
                }),
            }
        } else {
            None
        };
        items.push(EntranceTestSearchItem { spec, live_dates });
    }

    Ok(SocialSearchResponse {
        query: q_lower.unwrap_or_else(|| "all".to_string()),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Fetches an exam's official page to surface date/registration snippets.
///
/// Stops cleanly if the page is gated by a CAPTCHA, Cloudflare challenge, or WAF block.
pub async fn fetch_live_exam_dates(
    fetcher: &dyn Fetcher,
    spec: &EntranceTestRecord,
) -> LiveDateResult {
    let req = public_html_get(&spec.official_url);
    let resp = match fetcher.fetch(req).await {
        Ok(r) => r,
        Err(err) => {
            return LiveDateResult {
                exam_id: spec.id.clone(),
                status: "unavailable".to_string(),
                source_url: spec.official_url.clone(),
                snippets: Vec::new(),
                note: Some(err.to_string()),
            };
        }
    };

    let body = String::from_utf8_lossy(&resp.body);
    let lower = body.to_ascii_lowercase();
    if is_captcha_or_waf(resp.status, &lower) {
        return LiveDateResult {
            exam_id: spec.id.clone(),
            status: "captcha_blocked".to_string(),
            source_url: spec.official_url.clone(),
            snippets: Vec::new(),
            note: Some(format!(
                "Stopped cleanly on HTTP {} / anti-bot challenge; check official portal directly: {}",
                resp.status, spec.official_url
            )),
        };
    }

    if resp.status >= 400 {
        return LiveDateResult {
            exam_id: spec.id.clone(),
            status: "unavailable".to_string(),
            source_url: spec.official_url.clone(),
            snippets: Vec::new(),
            note: Some(format!("HTTP {} from official portal.", resp.status)),
        };
    }

    let text = strip_html_tags(&body);
    let snippets: Vec<String> = text
        .split(['.', ';', '\n'])
        .map(str::trim)
        .filter(|s| {
            let l = s.to_ascii_lowercase();
            s.len() >= 18
                && (l.contains("test date")
                    || l.contains("registration")
                    || l.contains("deadline")
                    || l.contains("schedule")
                    || l.contains("exam date"))
        })
        .take(3)
        .map(|s| truncate_chars(s, 180))
        .collect();

    LiveDateResult {
        exam_id: spec.id.clone(),
        status: "ok".to_string(),
        source_url: spec.official_url.clone(),
        snippets,
        note: None,
    }
}

fn is_captcha_or_waf(status: u16, lower_body: &str) -> bool {
    const MARKERS: &[&str] = &[
        "captcha",
        "recaptcha",
        "hcaptcha",
        "cf-chl",
        "turnstile",
        "verify you are human",
        "attention required! | cloudflare",
        "access denied",
    ];
    if matches!(status, 403 | 429 | 503) && MARKERS.iter().any(|m| lower_body.contains(m)) {
        return true;
    }
    MARKERS.iter().any(|m| lower_body.contains(m))
}

// =============================================================================
// Public vs. Private institution control classification (IPEDS + Wikidata SPARQL)
// =============================================================================

/// Higher-education institution control classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstitutionControl {
    /// Publicly controlled institution (`IPEDS 1` or Wikidata `wd:Q875538`).
    Public,
    /// Private nonprofit institution (`IPEDS 2`).
    PrivateNonprofit,
    /// Private for-profit institution (`IPEDS 3`).
    PrivateForProfit,
    /// Private institution where nonprofit/for-profit status is unspecified (Wikidata `wd:Q902103`).
    Private,
    /// Control classification unavailable.
    Unknown,
}

impl InstitutionControl {
    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::PrivateNonprofit => "private_nonprofit",
            Self::PrivateForProfit => "private_for_profit",
            Self::Private => "private",
            Self::Unknown => "unknown",
        }
    }
}

/// Maps a US IPEDS `inst_control` numeric code (`1`/`2`/`3`) to [`InstitutionControl`].
#[must_use]
pub const fn classify_ipeds_control(control_code: Option<i64>) -> InstitutionControl {
    match control_code {
        Some(1) => InstitutionControl::Public,
        Some(2) => InstitutionControl::PrivateNonprofit,
        Some(3) => InstitutionControl::PrivateForProfit,
        _ => InstitutionControl::Unknown,
    }
}

/// Builds a Wikidata SPARQL query classifying an institution as public (`wd:Q875538`)
/// or private (`wd:Q902103`) via `wdt:P31`.
#[must_use]
pub fn build_wikidata_institution_control_sparql(institution_name: &str) -> String {
    let escaped = institution_name
        .trim()
        .replace('\\', "")
        .replace('"', "\\\"");
    format!(
        "SELECT ?item ?itemLabel ?control WHERE {{ \
           ?item wdt:P31 ?control ; rdfs:label ?label . \
           FILTER(LANG(?label) = \"en\") \
           FILTER(CONTAINS(LCASE(STR(?label)), LCASE(\"{escaped}\"))) \
           VALUES ?control {{ wd:Q875538 wd:Q902103 }} \
           SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en\". }} \
         }} LIMIT 10"
    )
}

/// Parses a Wikidata SPARQL JSON result set into `(institution_label, InstitutionControl)` pairs.
#[must_use]
pub fn parse_wikidata_control_results(json: &Value) -> Vec<(String, InstitutionControl)> {
    let Some(bindings) = json
        .get("results")
        .and_then(|r| r.get("bindings"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in bindings {
        let Some(label) = row
            .get("itemLabel")
            .and_then(|v| v.get("value"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let control_uri = row
            .get("control")
            .and_then(|v| v.get("value"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let control = if control_uri.ends_with("Q875538") {
            InstitutionControl::Public
        } else if control_uri.ends_with("Q902103") {
            InstitutionControl::Private
        } else {
            InstitutionControl::Unknown
        };
        out.push((label.to_string(), control));
    }
    out
}

/// Queries Wikidata SPARQL for public (`wd:Q875538`) vs. private (`wd:Q902103`) classification.
pub async fn fetch_wikidata_institution_control(
    fetcher: &dyn Fetcher,
    institution_name: &str,
) -> SocialResult<Vec<(String, InstitutionControl)>> {
    let trimmed = institution_name.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let sparql = build_wikidata_institution_control_sparql(trimmed);
    let url = format!(
        "{WIKIDATA_SPARQL_ENDPOINT}?format=json&query={}",
        encode_param(&sparql)
    );
    let json: Value = fetch_json(fetcher, api_get(url), "wikidata_sparql").await?;
    Ok(parse_wikidata_control_results(&json))
}

// =============================================================================
// Regional registries & exchange programs (global coverage + Erasmus+ hub API)
// =============================================================================

/// Lists zero-key regional higher-education registries, optionally filtered by region or country.
#[must_use]
pub fn list_regional_registries(region_or_country: Option<&str>) -> Vec<RegionalRegistryRecord> {
    let needle = region_or_country
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    REGIONAL_UNIVERSITY_REGISTRIES
        .iter()
        .filter(|spec| {
            let Some(ref n) = needle else {
                return true;
            };
            spec.region.to_ascii_lowercase().contains(n)
                || spec.id.to_ascii_lowercase().contains(n)
                || spec.name.to_ascii_lowercase().contains(n)
                || spec
                    .countries
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(n) || c.to_ascii_lowercase().contains(n))
        })
        .map(RegionalRegistryRecord::from)
        .collect()
}

/// Filters built-in exchange programs and fellowships across UG / Masters / PhD.
#[must_use]
pub fn search_exchange_programs(
    query: Option<&str>,
    region: Option<&str>,
    level: Option<&str>,
) -> Vec<ExchangeProgramRecord> {
    let q_lower = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let r_lower = region.map(str::trim).filter(|s| !s.is_empty()).map(|s| {
        match s.to_ascii_lowercase().as_str() {
            "europe" => "eu".to_string(),
            other => other.to_string(),
        }
    });
    let l_lower = level.map(str::trim).filter(|s| !s.is_empty()).map(|s| {
        match s.to_ascii_lowercase().as_str() {
            "undergraduate" => "ug".to_string(),
            "master" => "masters".to_string(),
            other => other.to_string(),
        }
    });

    EXCHANGE_PROGRAMS
        .iter()
        .filter(|spec| {
            if let Some(ref q) = q_lower {
                let hay = format!(
                    "{} {} {} {} {}",
                    spec.id, spec.name, spec.provider, spec.region, spec.summary
                )
                .to_ascii_lowercase();
                if !hay.contains(q) {
                    return false;
                }
            }
            if let Some(ref r) = r_lower
                && !spec.region.to_ascii_lowercase().contains(r)
            {
                return false;
            }
            if let Some(ref l) = l_lower
                && !spec.level.iter().any(|lvl| lvl.eq_ignore_ascii_case(l))
            {
                return false;
            }
            true
        })
        .map(ExchangeProgramRecord::from)
        .collect()
}

/// Builds a zero-key `data.europa.eu` hub search API URL for Erasmus+ datasets.
#[must_use]
pub fn build_erasmus_europa_search_url(query: &str, limit: usize) -> String {
    let q = if query.trim().is_empty() {
        "erasmus+"
    } else {
        query.trim()
    };
    format!(
        "{ERASMUS_EUROPA_SEARCH_API_URL}?q={}&filter=dataset&limit={}",
        encode_param(q),
        limit.clamp(1, 50)
    )
}

/// Parses `data.europa.eu/api/hub/search/` dataset metadata into [`ExchangeProgramRecord`]s.
#[must_use]
pub fn parse_erasmus_europa_datasets(json: &Value, limit: usize) -> Vec<ExchangeProgramRecord> {
    let Some(results) = json
        .get("result")
        .and_then(|r| r.get("results"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    results
        .iter()
        .take(limit.clamp(1, 50))
        .filter_map(|item| {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("erasmus_dataset")
                .to_string();
            let title = extract_localized_text(item.get("title"))?;
            let description = extract_localized_text(item.get("description")).unwrap_or_default();
            let official_url = item
                .get("landing_page")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("https://data.europa.eu/data/datasets/{id}"));
            Some(ExchangeProgramRecord {
                id,
                name: title,
                provider: "European Commission (data.europa.eu)".to_string(),
                region: "EU".to_string(),
                level: vec!["ug".to_string(), "masters".to_string(), "phd".to_string()],
                official_url,
                summary: truncate_chars(&strip_html_tags(&description), 240),
            })
        })
        .collect()
}

fn extract_localized_text(val: Option<&Value>) -> Option<String> {
    let v = val?;
    if let Some(s) = v.as_str() {
        let t = s.trim();
        return (!t.is_empty()).then(|| t.to_string());
    }
    if let Some(map) = v.as_object() {
        return map
            .get("en")
            .and_then(Value::as_str)
            .or_else(|| map.values().find_map(Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    }
    None
}

// =============================================================================
// Country-by-country Student Visa Registry + GOV.UK live JSON summary
// =============================================================================

/// Live fetch summary wrapper for an official government [`StudentVisaPortal`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudentVisaSummary {
    /// Static official government portal record.
    pub portal: StudentVisaPortal,
    /// Live fetch status (`"ok"`, `"unavailable"`, `"captcha_blocked"`).
    pub live_status: String,
    /// Page title returned by the official API when available.
    pub page_title: Option<String>,
    /// Concise official summary description when available.
    pub summary: Option<String>,
    /// Last updated timestamp published by the government API.
    pub public_updated_at: Option<String>,
    /// ISO-8601 date/timestamp when this summary was checked.
    pub last_checked: String,
}

/// Lists all official country-by-country student visa portal entries.
#[must_use]
pub fn list_student_visa_portals() -> Vec<StudentVisaPortal> {
    STUDENT_VISA_PORTALS
        .iter()
        .map(StudentVisaPortal::from)
        .collect()
}

/// Looks up an official student visa portal by ISO-2 code, country name, or common alias.
#[must_use]
pub fn lookup_student_visa(country_or_code: &str) -> Option<StudentVisaPortal> {
    let q = country_or_code.trim().to_ascii_lowercase();
    if q.is_empty() {
        return None;
    }
    let normalized = match q.as_str() {
        "uk" | "gb" | "britain" | "united kingdom" | "england" => "gb",
        "usa" | "us" | "united states" | "united states of america" => "us",
        "canada" | "ca" => "ca",
        "australia" | "au" | "aus" => "au",
        "germany" | "de" | "deu" => "de",
        "france" | "fr" | "fra" => "fr",
        "japan" | "jp" | "jpn" => "jp",
        "singapore" | "sg" | "sgp" => "sg",
        "india" | "in" | "ind" => "in",
        "eu" | "europe" | "european union" | "eea" => "eu",
        other => other,
    };
    STUDENT_VISA_PORTALS
        .iter()
        .find(|spec| {
            spec.country_code.eq_ignore_ascii_case(normalized)
                || spec.country_name.to_ascii_lowercase() == normalized
                || spec.country_name.to_ascii_lowercase().contains(normalized)
        })
        .map(StudentVisaPortal::from)
}

/// Parses the zero-key `https://www.gov.uk/api/content/student-visa` JSON payload.
#[must_use]
pub fn parse_uk_student_visa_json(json: &Value, last_checked: &str) -> StudentVisaSummary {
    let portal = lookup_student_visa("GB").expect("GB student visa portal is built in");
    let page_title = json
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let summary = json
        .get("description")
        .and_then(Value::as_str)
        .map(|s| truncate_chars(&strip_html_tags(s), 280))
        .filter(|s| !s.is_empty());
    let public_updated_at = json
        .get("public_updated_at")
        .and_then(Value::as_str)
        .map(str::to_string);
    StudentVisaSummary {
        portal,
        live_status: "ok".to_string(),
        page_title,
        summary,
        public_updated_at,
        last_checked: last_checked.to_string(),
    }
}

/// Fetches a live summary of the UK Student visa from GOV.UK's zero-key Content API.
pub async fn fetch_uk_student_visa_summary(
    fetcher: &dyn Fetcher,
    last_checked: &str,
) -> SocialResult<StudentVisaSummary> {
    let json: Value = fetch_json(
        fetcher,
        api_get(UK_STUDENT_VISA_GOV_API_URL),
        "gov_uk_student_visa",
    )
    .await?;
    Ok(parse_uk_student_visa_json(&json, last_checked))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_cache(label: &str) -> FileCache {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "bs-social-academia-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        FileCache::with_dir(dir)
    }

    #[test]
    fn entrance_tests_catalog_has_exact_22_unique_timeless_specs() {
        assert_eq!(ENTRANCE_TESTS.len(), 22);
        let mut ids = HashSet::new();
        for spec in ENTRANCE_TESTS {
            assert!(ids.insert(spec.id), "duplicate exam id: {}", spec.id);
            assert!(!spec.name.is_empty());
            assert!(!spec.exam_body.is_empty());
            assert!(!spec.countries.is_empty());
            assert!(!spec.target_level.is_empty());
            assert!(!spec.sections.is_empty());
            assert!(!spec.score_scale.is_empty());
            assert!(!spec.validity_note.is_empty());
            assert!(
                spec.official_url.starts_with("https://"),
                "expected https official_url for {}",
                spec.id
            );
            assert!(
                spec.registration_url.starts_with("https://"),
                "expected https registration_url for {}",
                spec.id
            );
        }
        for required in [
            "sat",
            "act",
            "gre",
            "gmat_focus",
            "lsat",
            "mcat",
            "toefl_ibt",
            "ielts",
            "pte_academic",
            "duolingo_det",
            "jee_main",
            "jee_advanced",
            "neet_ug",
            "gate",
            "cat",
            "upsc_cse_csat",
            "gaokao",
            "csat_suneung",
            "eju",
            "ucat",
            "testdaf",
            "delf",
        ] {
            assert!(ids.contains(required), "missing exam spec: {required}");
        }
    }

    #[test]
    fn scholarship_portals_catalog_has_exact_12_unique_official_portals() {
        assert_eq!(SCHOLARSHIP_PORTALS.len(), 12);
        let mut ids = HashSet::new();
        let valid_levels = ["ug", "masters", "phd", "postdoc", "non_degree"];
        for portal in SCHOLARSHIP_PORTALS {
            assert!(ids.insert(portal.id), "duplicate portal id: {}", portal.id);
            assert!(portal.source_url.starts_with("https://"));
            for lvl in portal.level {
                assert!(
                    valid_levels.contains(lvl),
                    "invalid level {lvl} on {}",
                    portal.id
                );
            }
        }
        for required in [
            "fulbright",
            "chevening",
            "erasmus_mundus",
            "daad",
            "mext",
            "csc",
            "australia_awards",
            "commonwealth",
            "iccr",
            "swiss_excellence",
            "gates_cambridge",
            "knight_hennessy",
        ] {
            assert!(
                ids.contains(required),
                "missing scholarship portal: {required}"
            );
        }
    }

    #[test]
    fn parses_openalex_institutions_and_ror_v2() {
        let oa_json: Value = serde_json::json!({
            "results": [{
                "id": "https://openalex.org/I63966007",
                "display_name": "Massachusetts Institute of Technology",
                "ror": "https://ror.org/042nb2s44",
                "country_code": "US",
                "homepage_url": "https://www.mit.edu/",
                "works_count": 250000,
                "cited_by_count": 15000000,
                "geo": {"city": "Cambridge", "country": "United States"}
            }]
        });
        let oa = parse_openalex_institutions(&oa_json);
        assert_eq!(oa.len(), 1);
        assert_eq!(oa[0].name, "Massachusetts Institute of Technology");
        assert_eq!(oa[0].country_code.as_deref(), Some("US"));
        assert_eq!(oa[0].works_count, Some(250000));

        let ror_json: Value = serde_json::json!({
            "items": [{
                "id": "https://ror.org/042nb2s44",
                "names": [{"value": "Massachusetts Institute of Technology", "types": ["ror_display"]}],
                "locations": [{"geonames_details": {"name": "Cambridge", "country_code": "US", "country_name": "United States"}}],
                "links": [{"type": "website", "value": "https://web.mit.edu"}],
                "domains": ["mit.edu"]
            }]
        });
        let ror = parse_ror_organizations(&ror_json);
        assert_eq!(ror.len(), 1);
        assert_eq!(ror[0].ror_id.as_deref(), Some("https://ror.org/042nb2s44"));
        assert_eq!(ror[0].domains, vec!["mit.edu".to_string()]);
    }

    #[test]
    fn parses_urban_ipeds_directory_admissions_and_net_price() {
        let dir_json = serde_json::json!({
            "results": [{
                "unitid": 166683,
                "inst_name": "Massachusetts Institute of Technology",
                "city": "Cambridge",
                "state_abbr": "MA",
                "url_school": "web.mit.edu",
                "avg_net_price": 21500.0
            }]
        });
        let dir = parse_urban_ipeds_directory(&dir_json);
        assert_eq!(dir.len(), 1);
        assert_eq!(dir[0].unitid, Some(166683));
        assert_eq!(dir[0].city.as_deref(), Some("Cambridge, MA"));
        assert_eq!(dir[0].homepage.as_deref(), Some("https://web.mit.edu"));

        let adm_json = serde_json::json!({
            "results": [{
                "unitid": 166683,
                "number_applied": 26914.0,
                "number_admitted": 1291.0
            }]
        });
        let adm = parse_urban_ipeds_admissions(&adm_json);
        let rate = adm.get(&166683).copied().expect("rate");
        assert!((rate - (1291.0 / 26914.0)).abs() < 1e-6);

        let fin_json = serde_json::json!({
            "results": [{
                "unitid": 166683,
                "net_price_0_30000": 4200.0,
                "net_price_30001_48000": 6800.0,
                "net_price_110001_plus": 34000.0
            }]
        });
        let fin = parse_urban_ipeds_finance(&fin_json);
        let brackets = fin.get(&166683).expect("brackets");
        assert_eq!(brackets.len(), 3);
        assert_eq!(brackets[0].bracket, "$0–$30,000");
        assert!((brackets[0].avg_net_price_usd - 4200.0).abs() < 1e-6);
    }

    #[test]
    fn parses_hipolabs_raw_github_json_and_never_uses_dead_domain() {
        assert!(HIPOLABS_RAW_GITHUB_URL.contains("raw.githubusercontent.com"));
        assert!(!HIPOLABS_RAW_GITHUB_URL.contains("universities.hipolabs.com"));
        let data = serde_json::json!([
            {
                "name": "Technical University of Munich",
                "alpha_two_code": "DE",
                "country": "Germany",
                "domains": ["tum.de"],
                "web_pages": ["https://www.tum.de/"]
            },
            {
                "name": "Stanford University",
                "alpha_two_code": "US",
                "country": "United States",
                "domains": ["stanford.edu"],
                "web_pages": ["https://www.stanford.edu/"]
            }
        ]);
        let res = parse_hipolabs_github_json(&data, "munich", Some("DE"), 5);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].name, "Technical University of Munich");
        assert_eq!(res[0].domains, vec!["tum.de".to_string()]);
    }

    #[tokio::test]
    async fn search_and_compare_universities_uses_cache_and_optional_openalex_key() {
        let cache = temp_cache("compare");
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "api.openalex.org/institutions",
                    r#"{"results":[{"id":"https://openalex.org/I63966007","display_name":"MIT","ror":"https://ror.org/042nb2s44","country_code":"US","works_count":100,"cited_by_count":5000}]}"#,
                )
                .with_json(
                    "api.ror.org/v2/organizations",
                    r#"{"items":[{"id":"https://ror.org/042nb2s44","names":[{"value":"MIT","types":["ror_display"]}],"locations":[{"geonames_details":{"name":"Cambridge","country_code":"US","country_name":"United States"}}],"links":[{"type":"website","value":"https://mit.edu"}],"domains":["mit.edu"]}]}"#,
                )
                .with_json(
                    "educationdata.urban.org",
                    r#"{"results":[{"unitid":166683,"inst_name":"MIT","city":"Cambridge","state_abbr":"MA","admission_rate":0.048,"net_price_0_30000":4200}]}"#,
                )
                .with_json(
                    "raw.githubusercontent.com",
                    r#"[{"name":"MIT","alpha_two_code":"US","country":"United States","domains":["mit.edu"],"web_pages":["https://mit.edu"]}]"#,
                ),
        );

        let mut q = UniversityQuery::new("MIT");
        q.country = Some("US".to_string());
        q.limit = 5;
        q.openalex_api_key = Some("test-key-123".to_string());
        q.cache = Some(cache.clone());
        let first = search_universities(mock.clone(), q.clone())
            .await
            .expect("first search");
        assert!(!first.items.is_empty());
        assert_eq!(first.items[0].country_code.as_deref(), Some("US"));
        assert!(
            mock.recorded_requests()
                .iter()
                .any(|r| r.url.contains("api_key=test%2Dkey%2D123")),
            "expected optional OPENALEX_API_KEY to be appended"
        );
        assert!(
            mock.recorded_requests()
                .iter()
                .all(|r| !r.url.contains("universities.hipolabs.com")),
            "must never call dead hipolabs host"
        );

        let count_after_first = mock.recorded_requests().len();
        let cmp = compare_universities(
            mock.clone(),
            &["MIT".to_string()],
            Some("US"),
            Some(cache.clone()),
        )
        .await
        .expect("compare");
        assert_eq!(cmp.universities.len(), 1);
        assert!(cmp.fields.contains(&"net_price_by_income".to_string()));
        // Cache should prevent re-hitting OpenAlex / ROR / Hipolabs on identical query.
        assert_eq!(mock.recorded_requests().len(), count_after_first);

        let _ = std::fs::remove_dir_all(cache.dir());
    }

    #[test]
    fn scholarship_filtering_and_eligibility_scoring() {
        let res = search_scholarships(ScholarshipQuery {
            level: Some("masters".to_string()),
            host_country: Some("UK".to_string()),
            profile: Some(ScholarshipProfile {
                origin_country: Some("IN".to_string()),
                target_level: Some("masters".to_string()),
                preferred_countries: vec!["UK".to_string()],
                fields: vec!["computer science".to_string()],
                tests_taken: vec!["IELTS".to_string()],
                needs_full_funding: true,
            }),
            ..ScholarshipQuery::default()
        })
        .expect("scholarships");
        assert!(!res.items.is_empty());
        let top = &res.items[0];
        assert!(top.eligibility_score >= 85);
        assert_eq!(top.scholarship.host_country, "UK");
        assert!(
            res.items
                .iter()
                .all(|s| s.eligibility_score <= 100 && s.scholarship.funding_type == "full")
        );
    }

    #[test]
    fn export_academic_ics_emits_rfc5545_calendar() {
        let records: Vec<ScholarshipRecord> = SCHOLARSHIP_PORTALS
            .iter()
            .take(2)
            .map(ScholarshipRecord::from)
            .collect();
        let events = scholarships_to_calendar_events(&records, 2027);
        let ics = export_academic_ics(&events, "Beast Scholarships; 2027, Draft");
        assert!(ics.starts_with("BEGIN:VCALENDAR\r\n"));
        assert!(ics.contains("VERSION:2.0\r\n"));
        assert!(ics.contains("X-WR-CALNAME:Beast Scholarships\\; 2027\\, Draft\r\n"));
        assert!(ics.contains("BEGIN:VEVENT\r\n"));
        assert!(ics.contains("DTSTART;VALUE=DATE:20270901\r\n"));
        assert!(ics.contains("END:VCALENDAR\r\n"));
        for line in ics.split("\r\n") {
            assert!(
                line.len() <= 75,
                "RFC 5545 line exceeded 75 octets: {}",
                line.len()
            );
        }
    }

    #[tokio::test]
    async fn live_dates_stops_cleanly_on_captcha_block() {
        let mock = Arc::new(MockFetcher::new().with_status(
            "ets.org",
            403,
            "text/html",
            "<html><title>Attention Required! | Cloudflare</title><body>Verify you are human captcha</body></html>",
        ));
        let res = search_entrance_tests(
            Some(mock),
            EntranceTestQuery {
                query: Some("gre".to_string()),
                live_dates: true,
                ..EntranceTestQuery::default()
            },
        )
        .await
        .expect("entrance test search");
        assert_eq!(res.items.len(), 1);
        let live = res.items[0].live_dates.as_ref().expect("live_dates");
        assert_eq!(live.status, "captcha_blocked");
        assert!(!res.warnings.is_empty());
    }

    #[test]
    fn regional_registries_and_exchange_programs_cover_all_major_regions() {
        let all_regs = list_regional_registries(None);
        assert!(all_regs.len() >= 8);
        assert!(all_regs.iter().all(|r| !r.id.contains("deqar")));
        for region in ["EU", "US", "CA", "AU", "IN", "JP", "AFRICA"] {
            assert!(
                !list_regional_registries(Some(region)).is_empty(),
                "missing regional registry for {region}"
            );
        }

        let all_ex = search_exchange_programs(None, None, None);
        assert!(all_ex.len() >= 10);
        for id in [
            "erasmus_plus",
            "fulbright_exchange",
            "daad_exchange",
            "jet_programme",
            "chevening_fellowships",
        ] {
            assert!(
                all_ex.iter().any(|e| e.id == id),
                "missing exchange program {id}"
            );
        }
        assert!(!search_exchange_programs(None, None, Some("phd")).is_empty());

        let eu_url = build_erasmus_europa_search_url("erasmus mobility", 5);
        assert!(eu_url.starts_with(ERASMUS_EUROPA_SEARCH_API_URL));
        let eu_json = serde_json::json!({
            "result": {
                "results": [{
                    "id": "erasmus-2026",
                    "title": {"en": "Erasmus+ Mobility Dataset"},
                    "description": {"en": "<p>Higher education exchanges.</p>"},
                    "landing_page": ["https://data.europa.eu/data/datasets/erasmus-2026"]
                }]
            }
        });
        let ds = parse_erasmus_europa_datasets(&eu_json, 5);
        assert_eq!(ds.len(), 1);
        assert_eq!(ds[0].name, "Erasmus+ Mobility Dataset");
    }

    #[test]
    fn wikidata_and_ipeds_institution_control_classification() {
        assert_eq!(classify_ipeds_control(Some(1)), InstitutionControl::Public);
        assert_eq!(
            classify_ipeds_control(Some(2)),
            InstitutionControl::PrivateNonprofit
        );
        assert_eq!(
            classify_ipeds_control(Some(3)),
            InstitutionControl::PrivateForProfit
        );
        assert_eq!(classify_ipeds_control(None), InstitutionControl::Unknown);

        let sparql = build_wikidata_institution_control_sparql("Oxford");
        assert!(sparql.contains("wd:Q875538"));
        assert!(sparql.contains("wd:Q902103"));
        assert!(sparql.contains("wdt:P31"));

        let wd_json = serde_json::json!({
            "results": {
                "bindings": [
                    {
                        "itemLabel": {"value": "University of Oxford"},
                        "control": {"value": "http://www.wikidata.org/entity/Q875538"}
                    },
                    {
                        "itemLabel": {"value": "Example Private College"},
                        "control": {"value": "http://www.wikidata.org/entity/Q902103"}
                    }
                ]
            }
        });
        let parsed = parse_wikidata_control_results(&wd_json);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].1, InstitutionControl::Public);
        assert_eq!(parsed[1].1, InstitutionControl::Private);
    }

    #[tokio::test]
    async fn student_visa_registry_and_uk_gov_api_summary() {
        let portals = list_student_visa_portals();
        assert_eq!(portals.len(), 10);
        for code in ["US", "UK", "CA", "AU", "DE", "FR", "JP", "SG", "IN", "EU"] {
            let p = lookup_student_visa(code).unwrap_or_else(|| panic!("missing {code}"));
            assert!(p.official_url.starts_with("https://"));
        }

        let mock = Arc::new(MockFetcher::new().with_json(
            "www.gov.uk/api/content/student-visa",
            r#"{"title":"Student visa","description":"Apply for a Student visa to study in the UK.","public_updated_at":"2026-01-15T10:00:00Z"}"#,
        ));
        let summary = fetch_uk_student_visa_summary(&*mock, "2026-12-22")
            .await
            .expect("uk visa summary");
        assert_eq!(summary.live_status, "ok");
        assert_eq!(summary.page_title.as_deref(), Some("Student visa"));
        assert_eq!(summary.portal.country_code, "GB");
        assert_eq!(
            summary.public_updated_at.as_deref(),
            Some("2026-01-15T10:00:00Z")
        );
    }

    #[test]
    fn scholarship_search_matches_haystack_all_and_origin_country() {
        let all = search_scholarships(ScholarshipQuery {
            query: Some("all".to_string()),
            ..Default::default()
        })
        .expect("all scholarships");
        assert_eq!(all.items.len(), SCHOLARSHIP_PORTALS.len());

        let full = search_scholarships(ScholarshipQuery {
            query: Some("full".to_string()),
            ..Default::default()
        })
        .expect("full funding haystack");
        assert!(!full.items.is_empty());

        let non_uk = search_scholarships(ScholarshipQuery {
            host_country: Some("UK".to_string()),
            origin_country: Some("IN".to_string()),
            field: Some("computer science".to_string()),
            ..Default::default()
        })
        .expect("separated host/origin filter");
        assert!(!non_uk.items.is_empty());
        assert!(
            non_uk
                .items
                .iter()
                .all(|s| s.scholarship.host_country.eq_ignore_ascii_case("UK"))
        );
    }

    #[tokio::test]
    async fn urban_ipeds_parallel_enrichment_caps_at_five() {
        let rows: Vec<String> = (1..=7)
            .map(|i| {
                format!(
                    r#"{{"unitid":{i},"inst_name":"State Univ {i}","city":"Town","state_abbr":"CA"}}"#
                )
            })
            .collect();
        let dir_body = format!(r#"{{"results":[{}]}}"#, rows.join(","));
        let mock = Arc::new(
            MockFetcher::new()
                .with_json("ipeds/directory/", &dir_body)
                .with_json(
                    "ipeds/admissions-enrollment/",
                    r#"{"results":[{"unitid":1,"admission_rate":0.25},{"unitid":6,"admission_rate":0.9}]}"#,
                )
                .with_json(
                    "scorecard/student-characteristics/aid-application/",
                    r#"{"results":[{"unitid":1,"net_price_0_30000":12000.0}]}"#,
                ),
        );
        let items = fetch_urban_ipeds(mock, "State Univ", 2022, 10, None)
            .await
            .expect("ipeds");
        assert_eq!(items.len(), 7);
        assert_eq!(items[0].acceptance_rate, Some(0.25));
        assert!(!items[0].net_price_by_income.is_empty());
        // Row 6 (index 5) is beyond MAX_IPEDS_ENRICH_ROWS (5), so not enriched.
        assert_eq!(items[5].acceptance_rate, None);
    }

    #[tokio::test]
    async fn search_universities_skips_urban_ipeds_when_no_us_matches() {
        use std::sync::atomic::{AtomicBool, Ordering};

        struct TrackingFetcher {
            ipeds_called: AtomicBool,
        }

        #[async_trait::async_trait]
        impl Fetcher for TrackingFetcher {
            async fn fetch(
                &self,
                req: bs_core::traits::FetchRequest,
            ) -> bs_core::error::Result<bs_core::traits::FetchResponse> {
                let body = if req.url.contains("api.openalex.org") {
                    r#"{"results":[{"id":"https://openalex.org/I1","display_name":"TU Munich","country_code":"DE"}]}"#
                } else if req.url.contains("api.ror.org") {
                    r#"{"items":[]}"#
                } else if req.url.contains("urban.org") {
                    self.ipeds_called.store(true, Ordering::SeqCst);
                    r#"{"results":[]}"#
                } else {
                    "[]"
                };
                Ok(bs_core::traits::FetchResponse {
                    url: req.url,
                    status: 200,
                    headers: Vec::new(),
                    content_type: "application/json".to_string(),
                    charset: None,
                    body: body.as_bytes().to_vec().into(),
                    elapsed_ms: 1,
                    title: None,
                    text: None,
                })
            }
        }

        let tracker = Arc::new(TrackingFetcher {
            ipeds_called: AtomicBool::new(false),
        });
        let mut q = UniversityQuery::new("TU Munich");
        q.cache = None;
        let res = search_universities(tracker.clone(), q)
            .await
            .expect("universities");
        assert!(!res.items.is_empty());
        assert!(!tracker.ipeds_called.load(Ordering::SeqCst));
    }

    #[test]
    fn scholarship_field_warns_when_only_all_portals_match() {
        let res = search_scholarships(ScholarshipQuery {
            field: Some("underwater basket weaving".to_string()),
            ..Default::default()
        })
        .expect("field query");
        assert!(!res.items.is_empty());
        assert!(res.items.iter().all(|s| {
            s.scholarship
                .field
                .iter()
                .any(|f| f.eq_ignore_ascii_case("all"))
        }));
        assert_eq!(res.warnings.len(), 1);
        let msg = format!("{:?}", res.warnings[0]);
        assert!(msg.contains("zero field-specific portals"));
    }

    #[test]
    fn scholarship_query_warns_when_zero_static_portals_match() {
        let res = search_scholarships(ScholarshipQuery {
            query: Some("nonexistentzzzz9999".to_string()),
            ..Default::default()
        })
        .expect("query should succeed");
        assert!(res.items.is_empty());
        assert_eq!(res.warnings.len(), 1);
        assert!(matches!(
            &res.warnings[0],
            PlatformDiagnostic::SourceError { platform, detail }
                if platform == "scholarships"
                    && detail.contains("nonexistentzzzz9999")
                    && detail.contains("matched 0 portals")
        ));
    }

    #[test]
    fn doaj_and_openaire_url_builders_and_json_parsers() {
        let doaj_url = build_doaj_search_url("open science", 10);
        assert!(doaj_url.starts_with(DOAJ_SEARCH_API_URL));
        assert!(doaj_url.contains("pageSize=10"));

        let doaj_json = serde_json::json!({
            "results": [{
                "id": "doaj-123",
                "bibjson": {
                    "title": "Reproducible Benchmarks in Rust",
                    "author": [{"name": "Ada Lovelace"}, {"name": "Grace Hopper"}],
                    "year": "2026",
                    "identifier": [{"type": "doi", "id": "10.1234/rust.2026"}],
                    "journal": {"title": "Journal of Open Systems"},
                    "link": [{"type": "fulltext", "url": "https://journal.example.org/rust-2026"}],
                    "abstract": "<p>Deterministic zero-key evaluation.</p>"
                }
            }]
        });
        let doaj_items = parse_doaj_search_json(&doaj_json, 5);
        assert_eq!(doaj_items.len(), 1);
        assert_eq!(doaj_items[0].source, "doaj");
        assert_eq!(doaj_items[0].title, "Reproducible Benchmarks in Rust");
        assert_eq!(doaj_items[0].authors.len(), 2);
        assert_eq!(doaj_items[0].year, Some(2026));
        assert_eq!(doaj_items[0].doi.as_deref(), Some("10.1234/rust.2026"));
        assert_eq!(
            doaj_items[0].abstract_text,
            "Deterministic zero-key evaluation."
        );

        let oa_url = build_openaire_search_url("climate modeling", 7);
        assert!(oa_url.starts_with(OPENAIRE_PUBLICATIONS_API_URL));
        assert!(oa_url.contains("size=7"));
        assert!(oa_url.contains("format=json"));

        let oa_json = serde_json::json!({
            "response": {
                "results": {
                    "result": [{
                        "header": {
                            "dri:objIdentifier": {"$": "dedup_wf_001::abc"}
                        },
                        "metadata": {
                            "oaf:entity": {
                                "oaf:result": {
                                    "title": {"$": "Open Climate Grids"},
                                    "creator": [{"$": "Marie Curie"}, {"$": "Alan Turing"}],
                                    "dateofacceptance": {"$": "2025-11-01"},
                                    "pid": [{"@classid": "doi", "$": "10.5678/climate.2025"}],
                                    "journal": {"$": "Earth Data Letters"},
                                    "description": {"$": "<b>Open</b> grid dataset."},
                                    "children": {
                                        "instance": [{"webresource": {"url": {"$": "https://zenodo.org/records/42"}}}]
                                    }
                                }
                            }
                        }
                    }]
                }
            }
        });
        let oa_items = parse_openaire_search_json(&oa_json, 5);
        assert_eq!(oa_items.len(), 1);
        assert_eq!(oa_items[0].source, "openaire");
        assert_eq!(oa_items[0].id, "dedup_wf_001::abc");
        assert_eq!(oa_items[0].year, Some(2025));
        assert_eq!(oa_items[0].doi.as_deref(), Some("10.5678/climate.2025"));
        assert_eq!(
            oa_items[0].url.as_deref(),
            Some("https://zenodo.org/records/42")
        );
        assert_eq!(oa_items[0].abstract_text, "Open grid dataset.");
    }
}

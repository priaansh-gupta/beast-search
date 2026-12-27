#![forbid(unsafe_code)]
//! Zero-key investor discovery via SEC EDGAR EFTS, open directories, and user overlays.
//!
//! Sources (zero mandatory API keys, zero CAPTCHA/WAF/paywall bypasses):
//! - **SEC EDGAR EFTS JSON:** `https://efts.sec.gov/LATEST/search-index?q=<q>&forms=D`
//!   (Form D private placements) and `forms=C` (Reg CF crowdfunding), with a contactable
//!   `User-Agent` and a strict `>= 110ms` pacing governor (staying under SEC's 10 req/s cap).
//! - **IARD / SEC AdviserInfo fallback:** Form ADV filings live on IARD, not in standard
//!   EDGAR EFTS corporate indexes; this module surfaces an AdviserInfo lookup URL instead of
//!   pretending EDGAR EFTS indexes Form ADV.
//! - **Open no-paywall directories:** `OpenVC`, `Colaeb`, `FindFunding.vc`, `FishTank`, and
//!   `NFX Signal` query/discovery link builders.
//! - **Fail-safe `"investors"` overlay:** User-supplied TOML/JSON entries loaded via
//!   [`bs_core::overlay`] for regional angels, sovereign funds, and syndicates.

use std::collections::HashMap;
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use bs_core::ssrf::validate_public_http_url;
use bs_core::traits::{FetchRequest, Fetcher, ImpersonateProfile};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult};
use crate::util::{
    canonicalize_url, check_status, elapsed_ms, encode_param, error_to_diagnostic, truncate_chars,
};

/// SEC EDGAR Full-Text Search (EFTS) zero-key JSON endpoint.
pub const SEC_EDGAR_EFTS_URL: &str = "https://efts.sec.gov/LATEST/search-index";

/// Contactable `User-Agent` required by SEC EDGAR fair-access policy (generic UAs get HTTP 403).
/// Override at runtime via `BEAST_SEC_USER_AGENT` if desired.
pub const SEC_EDGAR_USER_AGENT: &str = "BeastSearch/0.4 (contact@beast-search.org)";

/// Minimum spacing between consecutive SEC EDGAR requests (`>= 110ms` keeps traffic under 10 req/s).
pub const SEC_MIN_INTERVAL_MS: u64 = 110;

/// SEC AdviserInfo / IARD firm search portal (Form ADV fallback; not indexed in EDGAR EFTS).
pub const IARD_ADVISERINFO_SEARCH_URL: &str =
    "https://adviserinfo.sec.gov/search/genericsearch/firmgrid";

/// Overlay name passed to [`bs_core::overlay::load_overlay_dir`].
pub const INVESTORS_OVERLAY_NAME: &str = "investors";

/// TOML/JSON collection key inside the `"investors"` overlay.
pub const INVESTORS_OVERLAY_COLLECTION: &str = "investors";

const DEFAULT_INVESTORS_LIMIT: usize = 25;
const MAX_INVESTORS_LIMIT: usize = 100;
const SEC_MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

/// Signal source for investor discovery results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvestorSignalSource {
    /// SEC EDGAR Form D private placement filings.
    SecFormD,
    /// SEC EDGAR Form C (Regulation Crowdfunding) filings.
    SecFormC,
    /// SEC AdviserInfo / IARD Form ADV fallback reference.
    IardFormAdv,
    /// OpenVC free investor directory (`openvc.app`).
    OpenVc,
    /// Colaeb zero-paywall investor directory (`colaeb.com`).
    Colaeb,
    /// FindFunding.vc open-source early-stage directory.
    FindFunding,
    /// FishTank investor directory (`fishtank.vc`).
    FishTank,
    /// NFX Signal free investor network (`signal.nfx.com`).
    NfxSignal,
    /// User-supplied `"investors"` TOML/JSON overlay entry.
    Overlay,
}

impl InvestorSignalSource {
    /// Returns all supported investor signal sources.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::SecFormD,
            Self::SecFormC,
            Self::IardFormAdv,
            Self::OpenVc,
            Self::Colaeb,
            Self::FindFunding,
            Self::FishTank,
            Self::NfxSignal,
            Self::Overlay,
        ]
    }

    /// Returns the default zero-key live and discovery sources.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        Self::all()
    }

    /// Canonical lowercase snake_case slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SecFormD => "sec_form_d",
            Self::SecFormC => "sec_form_c",
            Self::IardFormAdv => "iard_form_adv",
            Self::OpenVc => "open_vc",
            Self::Colaeb => "colaeb",
            Self::FindFunding => "find_funding",
            Self::FishTank => "fish_tank",
            Self::NfxSignal => "nfx_signal",
            Self::Overlay => "overlay",
        }
    }

    /// Human-readable display label.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::SecFormD => "SEC EDGAR Form D",
            Self::SecFormC => "SEC EDGAR Form C",
            Self::IardFormAdv => "SEC AdviserInfo / IARD (Form ADV)",
            Self::OpenVc => "OpenVC",
            Self::Colaeb => "Colaeb",
            Self::FindFunding => "FindFunding.vc",
            Self::FishTank => "FishTank",
            Self::NfxSignal => "NFX Signal",
            Self::Overlay => "Local Investors Overlay",
        }
    }
}

impl FromStr for InvestorSignalSource {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sec_form_d" | "form_d" | "formd" | "d" => Ok(Self::SecFormD),
            "sec_form_c" | "form_c" | "formc" | "c" => Ok(Self::SecFormC),
            "iard_form_adv" | "iard" | "form_adv" | "adv" | "adviserinfo" => Ok(Self::IardFormAdv),
            "open_vc" | "openvc" => Ok(Self::OpenVc),
            "colaeb" => Ok(Self::Colaeb),
            "find_funding" | "findfunding" | "findfunding.vc" => Ok(Self::FindFunding),
            "fish_tank" | "fishtank" | "fishtank.vc" => Ok(Self::FishTank),
            "nfx_signal" | "nfx" | "signal" | "signal.nfx.com" => Ok(Self::NfxSignal),
            "overlay" | "local" => Ok(Self::Overlay),
            other => Err(SocialError::InvalidInput(format!(
                "unknown investor source '{other}' (expected sec_form_d|sec_form_c|iard_form_adv|open_vc|colaeb|find_funding|fish_tank|nfx_signal|overlay)"
            ))),
        }
    }
}

/// Query parameters for [`discover_investors`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvestorQuery {
    /// Topic, firm, sector, or company keyword query.
    pub query: String,
    /// Optional funding stage filter/boost (e.g. `"pre-seed"`, `"seed"`, `"series_a"`).
    #[serde(default)]
    pub stage: Option<String>,
    /// Optional sector filter/boost (e.g. `"ai"`, `"fintech"`, `"climate"`, `"biotech"`).
    #[serde(default)]
    pub sector: Option<String>,
    /// Optional geography filter/boost (e.g. `"US"`, `"EU"`, `"CA"`, `"San Francisco"`).
    #[serde(default)]
    pub geo: Option<String>,
    /// Enabled signal sources (defaults to [`InvestorSignalSource::all`]).
    #[serde(default)]
    pub sources: Vec<InvestorSignalSource>,
    /// Maximum deduplicated hits returned (clamped to `1..=100`).
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Whether to include fail-safe entries from the `"investors"` overlay.
    #[serde(default = "default_true")]
    pub include_overlay: bool,
    /// Whether to populate open no-paywall directory discovery links.
    #[serde(default = "default_true")]
    pub include_directory_links: bool,
    /// Reference ISO-8601 date/timestamp stamped into `last_checked`.
    #[serde(default)]
    pub last_checked: String,
}

const fn default_limit() -> usize {
    DEFAULT_INVESTORS_LIMIT
}

const fn default_true() -> bool {
    true
}

impl InvestorQuery {
    /// Creates a new [`InvestorQuery`] with zero-key defaults.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            stage: None,
            sector: None,
            geo: None,
            sources: InvestorSignalSource::defaults(),
            limit: DEFAULT_INVESTORS_LIMIT,
            include_overlay: true,
            include_directory_links: true,
            last_checked: default_last_checked(),
        }
    }

    /// Sets the target funding stage hint for scoring.
    #[must_use]
    pub fn with_stage(mut self, stage: impl Into<String>) -> Self {
        let s = stage.into();
        self.stage = (!s.trim().is_empty()).then_some(s);
        self
    }

    /// Sets the target sector hint for scoring.
    #[must_use]
    pub fn with_sector(mut self, sector: impl Into<String>) -> Self {
        let s = sector.into();
        self.sector = (!s.trim().is_empty()).then_some(s);
        self
    }

    /// Sets the target geography hint for scoring.
    #[must_use]
    pub fn with_geo(mut self, geo: impl Into<String>) -> Self {
        let g = geo.into();
        self.geo = (!g.trim().is_empty()).then_some(g);
        self
    }

    /// Restricts discovery to the specified sources.
    #[must_use]
    pub fn with_sources(mut self, sources: Vec<InvestorSignalSource>) -> Self {
        self.sources = sources;
        self
    }

    /// Sets the maximum number of returned investor hits.
    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
}

/// Normalized investor, fund, or filing hit returned by [`discover_investors`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvestorHit {
    /// Investor, entity, or issuer name associated with the signal.
    pub name: String,
    /// Firm, fund, syndicate, or filing entity name.
    pub firm_or_fund: String,
    /// Normalized or inferred stage (e.g. `"pre-seed"`, `"seed"`, `"series_a"`, `"reg_cf"`, `"private_placement"`).
    pub stage: String,
    /// Sector or industry classification tags.
    #[serde(default)]
    pub sectors: Vec<String>,
    /// Geographic location or region string.
    pub geo: String,
    /// Optional check-size hint when disclosed or configured.
    #[serde(default)]
    pub check_size_hint: Option<String>,
    /// Optional lead/follow preference (`"lead"`, `"follow"`, `"either"`).
    #[serde(default)]
    pub lead_or_follow: Option<String>,
    /// Most recent SEC filing or verification date (`YYYY-MM-DD`) when known.
    #[serde(default)]
    pub recent_filing_date: Option<String>,
    /// Publicly verifiable URL evidencing this investor or filing signal.
    pub evidence_url: String,
    /// Signal source that produced this hit.
    pub source: InvestorSignalSource,
    /// Deterministic relevance and signal confidence score in `[0.0, 1.0]`.
    pub confidence: f32,
    /// Date/timestamp when this hit was fetched or checked.
    pub last_checked: String,
}

/// Structured discovery link to an open, no-paywall investor directory or registry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryDiscoveryLink {
    /// Source identifier for this directory or registry.
    pub source: InvestorSignalSource,
    /// Human-readable directory name.
    pub name: String,
    /// Direct public URL with query parameters where supported.
    pub url: String,
    /// Suggested keyword/dork query string for follow-up web search.
    pub search_query: String,
    /// Short explanation of what the source covers and any caveats.
    pub note: String,
}

/// User-supplied TOML/JSON overlay entry for `"investors"` (`investors.toml` / `investors.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvestorOverlayEntry {
    /// Stable unique identifier used for override and `disable` tombstones.
    pub id: String,
    /// Investor, partner, or contact name.
    pub name: String,
    /// Firm, fund, sovereign fund, angel group, or syndicate name.
    pub firm_or_fund: String,
    /// Primary stage focus (e.g. `"pre-seed"`, `"seed"`, `"series_a"`, `"growth"`).
    #[serde(default = "default_unknown_stage")]
    pub stage: String,
    /// Sector focus tags.
    #[serde(default)]
    pub sectors: Vec<String>,
    /// Region or country focus (e.g. `"US"`, `"EU"`, `"MENA"`, `"Global"`).
    #[serde(default)]
    pub geo: String,
    /// Optional check-size range hint (e.g. `"$50k-$250k"`).
    #[serde(default)]
    pub check_size_hint: Option<String>,
    /// Optional lead/follow preference (`"lead"`, `"follow"`, `"either"`).
    #[serde(default)]
    pub lead_or_follow: Option<String>,
    /// Optional recent filing or verification date (`YYYY-MM-DD`).
    #[serde(default)]
    pub recent_filing_date: Option<String>,
    /// Public HTTP(S) URL for the investor profile, thesis page, or registry entry.
    pub url: String,
}

fn default_unknown_stage() -> String {
    "unspecified".to_string()
}

impl OverlayEntry for InvestorOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        vec![self.url.as_str()]
    }
}

/// Aggregated report returned by [`discover_investors`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvestorsReport {
    /// Normalized query string.
    pub query: String,
    /// Deduplicated, scored, and ranked investor hits.
    pub hits: Vec<InvestorHit>,
    /// Open no-paywall directory and registry discovery links.
    pub directory_links: Vec<DirectoryDiscoveryLink>,
    /// SEC AdviserInfo / IARD Form ADV fallback URL (EDGAR EFTS does not index ADV).
    pub iard_fallback_url: String,
    /// Non-fatal diagnostics from partial upstream failures or rate limits.
    pub warnings: Vec<PlatformDiagnostic>,
    /// Total elapsed wall-clock milliseconds.
    pub elapsed_ms: u64,
}

// =============================================================================
// Rate-limit governor for SEC EDGAR (strictly < 10 req/s)
// =============================================================================

/// Async pacing governor enforcing a minimum interval between consecutive SEC EDGAR requests.
#[derive(Debug)]
pub struct SecRateGovernor {
    min_interval: Duration,
    last_request: Mutex<Option<Instant>>,
}

impl SecRateGovernor {
    /// Creates a new governor with the specified minimum interval.
    #[must_use]
    pub fn new(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last_request: Mutex::new(None),
        }
    }

    /// Creates a governor honoring [`SEC_MIN_INTERVAL_MS`] (`>= 110ms`).
    #[must_use]
    pub fn for_sec_edgar() -> Self {
        Self::new(Duration::from_millis(SEC_MIN_INTERVAL_MS))
    }

    /// Waits until at least `min_interval` has elapsed since the previous call.
    pub async fn acquire(&self) {
        let mut last = self.last_request.lock().await;
        if let Some(prev) = *last {
            let elapsed = prev.elapsed();
            if elapsed < self.min_interval {
                tokio::time::sleep(self.min_interval - elapsed).await;
            }
        }
        *last = Some(Instant::now());
    }
}

// =============================================================================
// SEC EDGAR zero-key EFTS client & IARD Form ADV fallback
// =============================================================================

/// Builds a SEC EDGAR EFTS search-index URL for the given keyword query and form type (`"D"` or `"C"`).
#[must_use]
pub fn build_sec_efts_url(query: &str, form_type: &str) -> String {
    let encoded_q = encode_param(query);
    let encoded_form = encode_param(form_type);
    format!("{SEC_EDGAR_EFTS_URL}?q={encoded_q}&forms={encoded_form}")
}

/// Builds a SEC EDGAR `FetchRequest` with a contactable `User-Agent` and `allow_fallbacks = false`.
#[must_use]
pub fn build_sec_efts_request(url: impl Into<String>) -> FetchRequest {
    let mut req = FetchRequest::get(url);
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.stealthy_headers = false;
    req.negotiate_markdown = false;
    req.impersonate = ImpersonateProfile::None;
    req.max_bytes = SEC_MAX_RESPONSE_BYTES;
    req.headers.push((
        "Accept".to_string(),
        "application/json, text/plain;q=0.8, */*;q=0.5".to_string(),
    ));
    let ua = std::env::var("BEAST_SEC_USER_AGENT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| SEC_EDGAR_USER_AGENT.to_string());
    req.headers.push(("User-Agent".to_string(), ua));
    req
}

/// Builds a fallback lookup URL pointing to SEC AdviserInfo / IARD for Form ADV filings.
///
/// Form ADV is hosted on IARD and is not indexed in the standard EDGAR EFTS corporate index.
#[must_use]
pub fn build_iard_form_adv_url(query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return IARD_ADVISERINFO_SEARCH_URL.to_string();
    }
    format!("{IARD_ADVISERINFO_SEARCH_URL}?q={}", encode_param(trimmed))
}

/// Fetches and parses SEC EDGAR Form D private placement filings.
pub async fn fetch_sec_edgar_form_d(
    fetcher: &dyn Fetcher,
    governor: &SecRateGovernor,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<InvestorHit>> {
    fetch_sec_edgar_form(
        fetcher,
        governor,
        query,
        "D",
        InvestorSignalSource::SecFormD,
        "private_placement",
        limit,
        last_checked,
    )
    .await
}

/// Fetches and parses SEC EDGAR Form C (Reg CF crowdfunding) filings.
pub async fn fetch_sec_edgar_form_c(
    fetcher: &dyn Fetcher,
    governor: &SecRateGovernor,
    query: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<InvestorHit>> {
    fetch_sec_edgar_form(
        fetcher,
        governor,
        query,
        "C",
        InvestorSignalSource::SecFormC,
        "reg_cf",
        limit,
        last_checked,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn fetch_sec_edgar_form(
    fetcher: &dyn Fetcher,
    governor: &SecRateGovernor,
    query: &str,
    form_type: &str,
    source: InvestorSignalSource,
    default_stage: &str,
    limit: usize,
    last_checked: &str,
) -> SocialResult<Vec<InvestorHit>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    governor.acquire().await;
    let url = build_sec_efts_url(trimmed, form_type);
    let req = build_sec_efts_request(url);
    let resp = fetcher.fetch(req).await?;
    check_status(&resp, source.as_str())?;
    let json: Value = serde_json::from_slice(&resp.body).map_err(|e| SocialError::Parse {
        source_name: source.as_str().to_string(),
        detail: e.to_string(),
    })?;
    Ok(parse_sec_efts_response(
        &json,
        source,
        default_stage,
        limit,
        last_checked,
    ))
}

/// Parses a SEC EDGAR EFTS JSON payload into normalized [`InvestorHit`] items.
#[must_use]
pub fn parse_sec_efts_response(
    json: &Value,
    source: InvestorSignalSource,
    default_stage: &str,
    limit: usize,
    last_checked: &str,
) -> Vec<InvestorHit> {
    let Some(hits) = json
        .get("hits")
        .and_then(|h| h.get("hits"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    if limit == 0 {
        return Vec::new();
    }

    let mut out = Vec::new();
    for entry in hits.iter().take(limit) {
        let Some(src) = entry.get("_source") else {
            continue;
        };

        let entity_name = src
            .get("display_names")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .or_else(|| src.get("entity_name").and_then(Value::as_str))
            .map(clean_sec_display_name)
            .unwrap_or_default();

        if entity_name.is_empty() {
            continue;
        }

        let cik = src
            .get("ciks")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .map(|c| c.trim_start_matches('0').to_string())
            .filter(|c| !c.is_empty());

        let adsh = src
            .get("adsh")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|a| !a.is_empty());

        let id_raw = entry.get("_id").and_then(Value::as_str).unwrap_or_default();
        let evidence_url = build_sec_filing_url(cik.as_deref(), adsh, id_raw, &entity_name);

        let filing_date = src
            .get("file_date")
            .or_else(|| src.get("period_ending"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(str::to_string);

        let geo = src
            .get("biz_locations")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .or_else(|| {
                src.get("biz_states")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.first())
                    .and_then(Value::as_str)
            })
            .map(|g| truncate_chars(g.trim(), 80))
            .filter(|g| !g.is_empty())
            .unwrap_or_else(|| "US".to_string());

        let mut sectors = Vec::new();
        if let Some(sics) = src.get("sics").and_then(Value::as_array) {
            for sic in sics.iter().take(4) {
                if let Some(s) = sic.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    sectors.push(format!("SIC {s}"));
                }
            }
        }
        if sectors.is_empty()
            && let Some(form) = src.get("form").and_then(Value::as_str)
        {
            sectors.push(format!("SEC Form {}", form.trim()));
        }

        let base_confidence = match source {
            InvestorSignalSource::SecFormD => 0.72,
            InvestorSignalSource::SecFormC => 0.68,
            _ => 0.55,
        };

        out.push(InvestorHit {
            name: entity_name.clone(),
            firm_or_fund: entity_name,
            stage: default_stage.to_string(),
            sectors,
            geo,
            check_size_hint: None,
            lead_or_follow: None,
            recent_filing_date: filing_date,
            evidence_url,
            source,
            confidence: base_confidence,
            last_checked: last_checked.to_string(),
        });
    }

    out
}

fn clean_sec_display_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(idx) = trimmed.find(" (CIK ") {
        return trimmed[..idx].trim().to_string();
    }
    trimmed.to_string()
}

fn is_ascii_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn build_sec_filing_url(
    cik: Option<&str>,
    adsh: Option<&str>,
    doc_id: &str,
    entity_name: &str,
) -> String {
    if let (Some(c), Some(a)) = (cik.map(str::trim), adsh.map(str::trim)) {
        let adsh_nodash = a.replace('-', "");
        if is_ascii_digits(c) && is_ascii_digits(&adsh_nodash) {
            let candidate = format!("https://www.sec.gov/Archives/edgar/data/{c}/{adsh_nodash}/");
            if validate_public_http_url(&candidate).is_ok() {
                return candidate;
            }
        }
    }
    if let Some(c) = cik.map(str::trim).filter(|s| is_ascii_digits(s)) {
        let candidate =
            format!("https://www.sec.gov/cgi-bin/browse-edgar?action=getcompany&CIK={c}");
        if validate_public_http_url(&candidate).is_ok() {
            return candidate;
        }
    }
    let fallback_q = if !doc_id.trim().is_empty() {
        doc_id.trim()
    } else {
        entity_name
    };
    format!(
        "https://efts.sec.gov/LATEST/search-index?q={}",
        encode_param(fallback_q)
    )
}

// =============================================================================
// Open no-paywall directory query/discovery helpers
// =============================================================================

/// Builds an OpenVC (`openvc.app`) discovery URL for the query.
#[must_use]
pub fn build_openvc_url(query: &InvestorQuery) -> String {
    let terms = combine_query_terms(query);
    format!("https://www.openvc.app/search?q={}", encode_param(&terms))
}

/// Builds a Colaeb (`colaeb.com`) zero-paywall directory URL for the query.
#[must_use]
pub fn build_colaeb_url(query: &InvestorQuery) -> String {
    let terms = combine_query_terms(query);
    format!("https://colaeb.com/?q={}", encode_param(&terms))
}

/// Builds a FindFunding.vc open-source early-stage directory URL for the query.
#[must_use]
pub fn build_findfunding_url(query: &InvestorQuery) -> String {
    let terms = combine_query_terms(query);
    format!("https://findfunding.vc/?q={}", encode_param(&terms))
}

/// Builds a FishTank (`fishtank.vc`) investor directory URL for the query.
#[must_use]
pub fn build_fishtank_url(query: &InvestorQuery) -> String {
    let terms = combine_query_terms(query);
    format!("https://www.fishtank.vc/search?q={}", encode_param(&terms))
}

/// Builds an NFX Signal (`signal.nfx.com`) investor network URL for the query.
#[must_use]
pub fn build_nfx_signal_url(query: &InvestorQuery) -> String {
    let terms = combine_query_terms(query);
    format!("https://signal.nfx.com/search?q={}", encode_param(&terms))
}

/// Generates structured discovery links for enabled open no-paywall directories and IARD.
#[must_use]
pub fn build_directory_links(
    query: &InvestorQuery,
    enabled_sources: &[InvestorSignalSource],
) -> Vec<DirectoryDiscoveryLink> {
    let terms = combine_query_terms(query);
    let mut links = Vec::new();

    if enabled_sources.contains(&InvestorSignalSource::IardFormAdv) {
        links.push(DirectoryDiscoveryLink {
            source: InvestorSignalSource::IardFormAdv,
            name: InvestorSignalSource::IardFormAdv.display_name().to_string(),
            url: build_iard_form_adv_url(&query.query),
            search_query: format!(
                "site:adviserinfo.sec.gov \"{}\" Form ADV",
                query.query.trim()
            ),
            note: "Form ADV is hosted on IARD (not indexed in EDGAR EFTS corporate index)."
                .to_string(),
        });
    }
    if enabled_sources.contains(&InvestorSignalSource::OpenVc) {
        links.push(DirectoryDiscoveryLink {
            source: InvestorSignalSource::OpenVc,
            name: InvestorSignalSource::OpenVc.display_name().to_string(),
            url: build_openvc_url(query),
            search_query: format!("site:openvc.app {terms}"),
            note: "Free investor directory with stage, sector, and check-size filters.".to_string(),
        });
    }
    if enabled_sources.contains(&InvestorSignalSource::Colaeb) {
        links.push(DirectoryDiscoveryLink {
            source: InvestorSignalSource::Colaeb,
            name: InvestorSignalSource::Colaeb.display_name().to_string(),
            url: build_colaeb_url(query),
            search_query: format!("site:colaeb.com {terms}"),
            note: "Zero-paywall investor search and export directory.".to_string(),
        });
    }
    if enabled_sources.contains(&InvestorSignalSource::FindFunding) {
        links.push(DirectoryDiscoveryLink {
            source: InvestorSignalSource::FindFunding,
            name: InvestorSignalSource::FindFunding.display_name().to_string(),
            url: build_findfunding_url(query),
            search_query: format!("site:findfunding.vc {terms}"),
            note: "Open-source early-stage investor list (pre-seed through Series B).".to_string(),
        });
    }
    if enabled_sources.contains(&InvestorSignalSource::FishTank) {
        links.push(DirectoryDiscoveryLink {
            source: InvestorSignalSource::FishTank,
            name: InvestorSignalSource::FishTank.display_name().to_string(),
            url: build_fishtank_url(query),
            search_query: format!("site:fishtank.vc {terms}"),
            note: "Open investor discovery directory.".to_string(),
        });
    }
    if enabled_sources.contains(&InvestorSignalSource::NfxSignal) {
        links.push(DirectoryDiscoveryLink {
            source: InvestorSignalSource::NfxSignal,
            name: InvestorSignalSource::NfxSignal.display_name().to_string(),
            url: build_nfx_signal_url(query),
            search_query: format!("site:signal.nfx.com {terms}"),
            note: "Free investor network and sector/stage mapping.".to_string(),
        });
    }

    links
}

fn combine_query_terms(query: &InvestorQuery) -> String {
    let mut parts = vec![query.query.trim().to_string()];
    if let Some(stage) = query
        .stage
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(stage.to_string());
    }
    if let Some(sector) = query
        .sector
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(sector.to_string());
    }
    if let Some(geo) = query
        .geo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(geo.to_string());
    }
    parts.join(" ")
}

// =============================================================================
// Fail-safe "investors" overlay support (bs_core::overlay)
// =============================================================================

/// Embedded default entries for the `"investors"` overlay (empty so no fabricated entries ship).
#[must_use]
pub fn default_investor_overlay_entries() -> Vec<InvestorOverlayEntry> {
    Vec::new()
}

/// Loads the optional `"investors"` overlay (`investors.toml` / `investors.json`) from the
/// active sources directory. Never fails; returns an empty list if absent or malformed.
#[must_use]
pub fn load_investors_overlay() -> LoadedOverlay<InvestorOverlayEntry> {
    match resolve_sources_dir() {
        Some(dir) => load_investors_overlay_from(&dir),
        None => LoadedOverlay {
            items: default_investor_overlay_entries(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        },
    }
}

/// Loads the optional `"investors"` overlay from an explicit directory (fail-safe).
#[must_use]
pub fn load_investors_overlay_from(dir: &Path) -> LoadedOverlay<InvestorOverlayEntry> {
    load_overlay_dir(
        dir,
        INVESTORS_OVERLAY_NAME,
        INVESTORS_OVERLAY_COLLECTION,
        default_investor_overlay_entries(),
    )
}

fn overlay_entry_to_hit(entry: &InvestorOverlayEntry, last_checked: &str) -> Option<InvestorHit> {
    if validate_public_http_url(&entry.url).is_err() {
        return None;
    }
    Some(InvestorHit {
        name: entry.name.trim().to_string(),
        firm_or_fund: entry.firm_or_fund.trim().to_string(),
        stage: entry.stage.trim().to_string(),
        sectors: entry.sectors.clone(),
        geo: if entry.geo.trim().is_empty() {
            "unspecified".to_string()
        } else {
            entry.geo.trim().to_string()
        },
        check_size_hint: entry.check_size_hint.clone(),
        lead_or_follow: entry.lead_or_follow.clone(),
        recent_filing_date: entry.recent_filing_date.clone(),
        evidence_url: entry.url.trim().to_string(),
        source: InvestorSignalSource::Overlay,
        confidence: 0.75,
        last_checked: last_checked.to_string(),
    })
}

// =============================================================================
// Scoring, deduplication, and ranking
// =============================================================================

/// Computes a deterministic relevance score in `[0.0, 1.0]` combining base source confidence
/// with query-term, stage, sector, geography, and filing-recency signals.
#[must_use]
pub fn score_investor_hit(hit: &InvestorHit, query: &InvestorQuery) -> f32 {
    let mut score = hit.confidence.clamp(0.0, 1.0);
    let haystack = format!(
        "{} {} {} {} {}",
        hit.name,
        hit.firm_or_fund,
        hit.stage,
        hit.sectors.join(" "),
        hit.geo
    )
    .to_ascii_lowercase();

    let query_lower = query.query.trim().to_ascii_lowercase();
    if !query_lower.is_empty() {
        let tokens: Vec<&str> = query_lower
            .split_whitespace()
            .filter(|t| t.len() >= 2)
            .collect();
        if !tokens.is_empty() {
            let matched = tokens.iter().filter(|t| haystack.contains(**t)).count();
            score += 0.12 * (matched as f32 / tokens.len() as f32);
        }
    }

    if let Some(stage) = query
        .stage
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let stage_norm = stage.to_ascii_lowercase().replace(['-', ' '], "_");
        let hit_stage_norm = hit.stage.to_ascii_lowercase().replace(['-', ' '], "_");
        if hit_stage_norm.contains(&stage_norm) || haystack.contains(&stage.to_ascii_lowercase()) {
            score += 0.08;
        }
    }

    if let Some(sector) = query
        .sector
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let sector_lower = sector.to_ascii_lowercase();
        if hit
            .sectors
            .iter()
            .any(|s| s.to_ascii_lowercase().contains(&sector_lower))
            || haystack.contains(&sector_lower)
        {
            score += 0.08;
        }
    }

    if let Some(geo) = query
        .geo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let geo_lower = geo.to_ascii_lowercase();
        if hit.geo.to_ascii_lowercase().contains(&geo_lower) {
            score += 0.07;
        }
    }

    if hit
        .recent_filing_date
        .as_deref()
        .is_some_and(|d| !d.trim().is_empty())
    {
        score += 0.03;
    }

    score.clamp(0.0, 1.0)
}

/// Deduplicates hits by canonicalized URL or `(firm_or_fund, name, source)`, scores each hit
/// against `query`, sorts deterministically by descending confidence, and truncates to `limit`.
#[must_use]
pub fn dedup_and_rank_investors(
    hits: Vec<InvestorHit>,
    query: &InvestorQuery,
    limit: usize,
) -> Vec<InvestorHit> {
    let mut by_key: HashMap<String, InvestorHit> = HashMap::new();

    for mut hit in hits {
        hit.confidence = score_investor_hit(&hit, query);
        let key = canonicalize_url(&hit.evidence_url).unwrap_or_else(|| {
            format!(
                "{}|{}|{}",
                hit.firm_or_fund.trim().to_ascii_lowercase(),
                hit.name.trim().to_ascii_lowercase(),
                hit.source.as_str()
            )
        });
        match by_key.get_mut(&key) {
            Some(existing) => {
                if hit.confidence > existing.confidence {
                    *existing = hit;
                } else if existing.recent_filing_date.is_none() && hit.recent_filing_date.is_some()
                {
                    existing.recent_filing_date = hit.recent_filing_date;
                }
            }
            None => {
                by_key.insert(key, hit);
            }
        }
    }

    let mut ranked: Vec<InvestorHit> = by_key.into_values().collect();
    ranked.sort_by(|a, b| {
        b.confidence
            .total_cmp(&a.confidence)
            .then_with(|| b.recent_filing_date.cmp(&a.recent_filing_date))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
    });
    ranked.truncate(limit.min(MAX_INVESTORS_LIMIT));
    ranked
}

// =============================================================================
// Top-level orchestrator
// =============================================================================

/// Discovers zero-key investor signals across SEC EDGAR (Form D / Form C), IARD Form ADV
/// fallback, open no-paywall directories, and the fail-safe `"investors"` overlay.
pub async fn discover_investors(
    fetcher: Arc<dyn Fetcher>,
    query: InvestorQuery,
) -> SocialResult<InvestorsReport> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }

    let started = Instant::now();
    let limit = query.limit.min(MAX_INVESTORS_LIMIT);
    let sources = if query.sources.is_empty() {
        InvestorSignalSource::defaults()
    } else {
        query.sources.clone()
    };
    if limit == 0 {
        let directory_links = if query.include_directory_links {
            build_directory_links(&query, &sources)
        } else {
            Vec::new()
        };
        return Ok(InvestorsReport {
            query: trimmed.to_string(),
            hits: Vec::new(),
            directory_links,
            iard_fallback_url: build_iard_form_adv_url(trimmed),
            warnings: Vec::new(),
            elapsed_ms: elapsed_ms(started),
        });
    }
    let checked = if query.last_checked.trim().is_empty() {
        default_last_checked()
    } else {
        query.last_checked.clone()
    };

    let governor = SecRateGovernor::for_sec_edgar();
    let mut hits = Vec::new();
    let mut warnings = Vec::new();

    if sources.contains(&InvestorSignalSource::SecFormD) {
        match fetch_sec_edgar_form_d(&*fetcher, &governor, trimmed, limit, &checked).await {
            Ok(found) => hits.extend(found),
            Err(err) => warnings.push(error_to_diagnostic(
                InvestorSignalSource::SecFormD.as_str(),
                err,
            )),
        }
    }

    if sources.contains(&InvestorSignalSource::SecFormC) {
        match fetch_sec_edgar_form_c(&*fetcher, &governor, trimmed, limit, &checked).await {
            Ok(found) => hits.extend(found),
            Err(err) => warnings.push(error_to_diagnostic(
                InvestorSignalSource::SecFormC.as_str(),
                err,
            )),
        }
    }

    if query.include_overlay && sources.contains(&InvestorSignalSource::Overlay) {
        let overlay = load_investors_overlay();
        for diag in overlay.diagnostics {
            warnings.push(PlatformDiagnostic::SourceError {
                platform: InvestorSignalSource::Overlay.as_str().to_string(),
                detail: diag.message,
            });
        }
        for entry in overlay.items {
            if let Some(hit) = overlay_entry_to_hit(&entry, &checked) {
                hits.push(hit);
            }
        }
    }

    let directory_links = if query.include_directory_links {
        build_directory_links(&query, &sources)
    } else {
        Vec::new()
    };

    let iard_fallback_url = build_iard_form_adv_url(trimmed);
    let ranked = dedup_and_rank_investors(hits, &query, limit);

    Ok(InvestorsReport {
        query: trimmed.to_string(),
        hits: ranked,
        directory_links,
        iard_fallback_url,
        warnings,
        elapsed_ms: elapsed_ms(started),
    })
}

fn default_last_checked() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Civil date calculation (Howard Hinnant's algorithm) to avoid pulling in chrono.
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_efts_json(name: &str, cik: &str, adsh: &str, form: &str, date: &str) -> String {
        serde_json::json!({
            "hits": {
                "hits": [
                    {
                        "_id": format!("{adsh}:primary_doc.xml"),
                        "_source": {
                            "display_names": [format!("{name} (CIK {cik})")],
                            "ciks": [cik],
                            "adsh": adsh,
                            "form": form,
                            "file_date": date,
                            "biz_locations": ["San Francisco, CA"],
                            "sics": ["7372"]
                        }
                    }
                ]
            }
        })
        .to_string()
    }

    #[test]
    fn source_enum_roundtrips_and_serde() {
        for src in InvestorSignalSource::all() {
            let parsed = InvestorSignalSource::from_str(src.as_str()).expect("parse source");
            assert_eq!(parsed, src);
            let json = serde_json::to_string(&src).expect("serialize");
            let back: InvestorSignalSource = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(back, src);
        }
        assert!(InvestorSignalSource::from_str("not_a_source").is_err());
    }

    #[test]
    fn build_sec_efts_url_and_request_headers() {
        let url = build_sec_efts_url("climate tech", "D");
        assert!(url.starts_with(SEC_EDGAR_EFTS_URL));
        assert!(url.contains("forms=D"));
        assert!(url.contains("q=climate%20tech"));

        let req = build_sec_efts_request(url);
        assert!(!req.allow_fallbacks);
        assert!(!req.solve_challenges);
        let ua = req
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
            .map(|(_, v)| v.as_str())
            .expect("User-Agent header must be set");
        assert_eq!(ua, SEC_EDGAR_USER_AGENT);
        assert!(ua.contains("BeastSearch/"));
    }

    #[test]
    fn iard_form_adv_url_never_points_to_edgar_efts() {
        let url = build_iard_form_adv_url("Sequoia Capital");
        assert!(url.starts_with(IARD_ADVISERINFO_SEARCH_URL));
        assert!(!url.contains("efts.sec.gov"));
        assert!(url.contains("Sequoia%20Capital"));
    }

    #[tokio::test]
    async fn sec_rate_governor_enforces_min_interval() {
        let gov = SecRateGovernor::for_sec_edgar();
        gov.acquire().await;
        let t0 = Instant::now();
        gov.acquire().await;
        assert!(
            t0.elapsed() >= Duration::from_millis(SEC_MIN_INTERVAL_MS - 15),
            "expected >= {}ms pacing, got {:?}",
            SEC_MIN_INTERVAL_MS,
            t0.elapsed()
        );
    }

    #[test]
    fn parse_sec_efts_response_extracts_form_d_and_handles_empty() {
        let raw: Value = serde_json::from_str(&sample_efts_json(
            "Acme Ventures LP",
            "0001234567",
            "0001234567-26-000001",
            "D",
            "2026-11-01",
        ))
        .expect("json");
        let hits = parse_sec_efts_response(
            &raw,
            InvestorSignalSource::SecFormD,
            "private_placement",
            10,
            "2026-12-22",
        );
        assert_eq!(hits.len(), 1);
        let hit = &hits[0];
        assert_eq!(hit.name, "Acme Ventures LP");
        assert_eq!(hit.stage, "private_placement");
        assert_eq!(hit.geo, "San Francisco, CA");
        assert_eq!(hit.recent_filing_date.as_deref(), Some("2026-11-01"));
        assert_eq!(hit.sectors, vec!["SIC 7372"]);
        assert!(
            hit.evidence_url
                .contains("sec.gov/Archives/edgar/data/1234567/000123456726000001/")
        );

        let empty: Value = serde_json::json!({});
        assert!(
            parse_sec_efts_response(
                &empty,
                InvestorSignalSource::SecFormC,
                "reg_cf",
                10,
                "2026-12-22"
            )
            .is_empty()
        );
    }

    #[test]
    fn directory_links_cover_all_open_directories_and_iard() {
        let q = InvestorQuery::new("ai robotics")
            .with_stage("seed")
            .with_sector("robotics")
            .with_geo("US");
        let links = build_directory_links(&q, &InvestorSignalSource::all());
        let sources: Vec<InvestorSignalSource> = links.iter().map(|l| l.source).collect();
        assert!(sources.contains(&InvestorSignalSource::IardFormAdv));
        assert!(sources.contains(&InvestorSignalSource::OpenVc));
        assert!(sources.contains(&InvestorSignalSource::Colaeb));
        assert!(sources.contains(&InvestorSignalSource::FindFunding));
        assert!(sources.contains(&InvestorSignalSource::FishTank));
        assert!(sources.contains(&InvestorSignalSource::NfxSignal));
        assert!(build_openvc_url(&q).contains("openvc.app"));
        assert!(build_colaeb_url(&q).contains("colaeb.com"));
        assert!(build_findfunding_url(&q).contains("findfunding.vc"));
        assert!(build_fishtank_url(&q).contains("fishtank.vc"));
        assert!(build_nfx_signal_url(&q).contains("signal.nfx.com"));
    }

    #[test]
    fn overlay_loads_valid_entries_and_fails_safe_on_missing_or_ssrf() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bs-investors-overlay-test-{unique}"));
        let missing = load_investors_overlay_from(&dir);
        assert!(missing.items.is_empty());

        fs::create_dir_all(&dir).expect("mkdir");
        let toml_content = r#"
[[investors]]
id = "angel-1"
name = "Ada Lovelace"
firm_or_fund = "Analytical Fund"
stage = "seed"
sectors = ["ai", "devtools"]
geo = "UK"
check_size_hint = "$100k-$500k"
lead_or_follow = "lead"
url = "https://example.org/analytical-fund"

[[investors]]
id = "bad-ssrf"
name = "Local Loop"
firm_or_fund = "Loopback Ventures"
url = "http://127.0.0.1/internal"
"#;
        fs::write(dir.join("investors.toml"), toml_content).expect("write toml");
        let loaded = load_investors_overlay_from(&dir);
        let hits: Vec<InvestorHit> = loaded
            .items
            .iter()
            .filter_map(|e| overlay_entry_to_hit(e, "2026-12-22"))
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].firm_or_fund, "Analytical Fund");
        assert_eq!(hits[0].source, InvestorSignalSource::Overlay);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dedup_and_scoring_prioritize_matching_stage_sector_geo() {
        let q = InvestorQuery::new("climate")
            .with_stage("seed")
            .with_sector("climate")
            .with_geo("US");
        let weak = InvestorHit {
            name: "Generic Fund".to_string(),
            firm_or_fund: "Generic Fund".to_string(),
            stage: "growth".to_string(),
            sectors: vec!["retail".to_string()],
            geo: "JP".to_string(),
            check_size_hint: None,
            lead_or_follow: None,
            recent_filing_date: None,
            evidence_url: "https://example.org/generic".to_string(),
            source: InvestorSignalSource::SecFormD,
            confidence: 0.70,
            last_checked: "2026-12-22".to_string(),
        };
        let strong = InvestorHit {
            name: "Climate Seed Partners".to_string(),
            firm_or_fund: "Climate Seed Partners".to_string(),
            stage: "seed".to_string(),
            sectors: vec!["climate".to_string()],
            geo: "US".to_string(),
            check_size_hint: Some("$250k-$1M".to_string()),
            lead_or_follow: Some("lead".to_string()),
            recent_filing_date: Some("2026-12-01".to_string()),
            evidence_url: "https://example.org/climate-seed".to_string(),
            source: InvestorSignalSource::SecFormD,
            confidence: 0.70,
            last_checked: "2026-12-22".to_string(),
        };
        let dup = strong.clone();

        let ranked = dedup_and_rank_investors(vec![weak, strong, dup], &q, 10);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].name, "Climate Seed Partners");
        assert!(ranked[0].confidence > ranked[1].confidence);
    }

    #[tokio::test]
    async fn discover_investors_end_to_end_and_partial_failure() {
        let empty = Arc::new(MockFetcher::new());
        assert!(matches!(
            discover_investors(empty, InvestorQuery::new("   ")).await,
            Err(SocialError::EmptyQuery)
        ));

        let form_d = sample_efts_json(
            "Solar Seed Fund LP",
            "0009998887",
            "0009998887-26-000042",
            "D",
            "2026-12-10",
        );
        let mock = Arc::new(
            MockFetcher::new()
                .with_json("forms=D", &form_d)
                .with_status("forms=C", 429, "text/plain", "rate limited"),
        );

        let mut query = InvestorQuery::new("solar");
        query.include_overlay = false;
        let fetcher: Arc<dyn Fetcher> = mock.clone();
        let report = discover_investors(fetcher, query).await.expect("report");

        mock.assert_no_fallbacks();
        assert_eq!(report.hits.len(), 1);
        assert_eq!(report.hits[0].name, "Solar Seed Fund LP");
        assert_eq!(report.hits[0].source, InvestorSignalSource::SecFormD);
        assert!(
            report
                .iard_fallback_url
                .starts_with(IARD_ADVISERINFO_SEARCH_URL)
        );
        assert!(!report.directory_links.is_empty());
        assert_eq!(report.warnings.len(), 1);
        assert!(matches!(
            report.warnings[0],
            PlatformDiagnostic::RateLimited { .. }
        ));
    }

    #[test]
    fn build_sec_filing_url_rejects_non_digit_path_injection() {
        let valid = build_sec_filing_url(
            Some("0001234567"),
            Some("0001234567-26-000001"),
            "doc",
            "Acme",
        );
        assert_eq!(
            valid,
            "https://www.sec.gov/Archives/edgar/data/0001234567/000123456726000001/"
        );

        let bad_cik =
            build_sec_filing_url(Some("../evil"), Some("0001234567-26-000001"), "doc", "Acme");
        assert!(bad_cik.starts_with("https://efts.sec.gov/LATEST/search-index?q="));

        let bad_adsh =
            build_sec_filing_url(Some("0001234567"), Some("12345/../../evil"), "doc", "Acme");
        assert!(bad_adsh.starts_with(
            "https://www.sec.gov/cgi-bin/browse-edgar?action=getcompany&CIK=0001234567"
        ));
    }

    #[tokio::test]
    async fn zero_limit_returns_empty_without_network_calls() {
        let mock = Arc::new(MockFetcher::new());
        let mut query = InvestorQuery::new("solar");
        query.limit = 0;
        query.include_overlay = false;
        let fetcher: Arc<dyn Fetcher> = mock.clone();
        let report = discover_investors(fetcher, query).await.expect("report");

        assert!(report.hits.is_empty());
        assert!(report.warnings.is_empty());

        let ranked = dedup_and_rank_investors(
            vec![InvestorHit {
                name: "Test Fund".to_string(),
                firm_or_fund: "Test Fund".to_string(),
                stage: "seed".to_string(),
                sectors: vec![],
                geo: String::new(),
                check_size_hint: None,
                lead_or_follow: None,
                recent_filing_date: None,
                evidence_url: "https://example.com/fund".to_string(),
                source: InvestorSignalSource::SecFormD,
                confidence: 0.9,
                last_checked: "2026-12-27".to_string(),
            }],
            &InvestorQuery::new("solar"),
            0,
        );
        assert!(ranked.is_empty());
    }
}

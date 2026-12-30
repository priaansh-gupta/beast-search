// SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]
//! Zero-key public legal, regulatory, legislation, and case-law discovery (`bs legal`).
//!
//! Covers official public government and intergovernmental endpoints across:
//! - `US`: Federal Register API, eCFR search API, GovInfo RSS (`bills.xml`, `fr.xml`)
//! - `GB`: Find Case Law (The National Archives) Atom, `legislation.gov.uk` Atom
//! - `EU`: EUR-Lex SPARQL & Official Journal RSS, ECHR HUDOC RSS
//! - `DE`: Gesetze im Internet RSS, Rechtsprechung im Internet RSS
//! - `CA`: Supreme Court of Canada RSS, Justice Laws XML
//! - `AU`: Federal Register of Legislation RSS
//! - `JP`: e-Gov Law API v2 (JSON)
//!
//! Zero mandatory API keys, zero personal-data scraping, zero CAPTCHA bypasses.
//! Every [`LegalReport`] and formatted output carries [`LEGAL_DISCLAIMER`].

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult};
use crate::util::{
    api_get, api_post_json, elapsed_ms, encode_param, fetch_text, parse_feed_entries,
    strip_html_tags, truncate_chars,
};

/// Mandatory non-legal-advice disclaimer embedded in every [`LegalReport`].
pub const LEGAL_DISCLAIMER: &str = "Informational reference only. This output is NOT legal advice and does not create an attorney-client relationship. Always verify current statutory text, regulations, and case law on the linked official government portal.";

/// Default maximum legal documents returned per query.
pub const DEFAULT_LEGAL_LIMIT: usize = 15;

/// Hard upper bound for legal document result limits.
pub const MAX_LEGAL_LIMIT: usize = 50;

/// Official US Federal Register v1 documents JSON endpoint.
pub const FEDERAL_REGISTER_API_URL: &str = "https://www.federalregister.gov/api/v1/documents.json";

/// Official US eCFR search v1 JSON endpoint.
pub const ECFR_SEARCH_API_URL: &str = "https://www.ecfr.gov/api/search/v1/results";

/// Official US eCFR titles metadata v1 JSON endpoint.
pub const ECFR_TITLES_API_URL: &str = "https://www.ecfr.gov/api/versioner/v1/titles.json";

/// Official US GovInfo Congressional Bills RSS feed.
pub const GOVINFO_BILLS_RSS_URL: &str = "https://www.govinfo.gov/rss/bills.xml";

/// Official US GovInfo Federal Register RSS feed.
pub const GOVINFO_FR_RSS_URL: &str = "https://www.govinfo.gov/rss/fr.xml";

/// Official UK Find Case Law Atom feed.
pub const UK_FIND_CASE_LAW_ATOM_URL: &str = "https://caselaw.nationalarchives.gov.uk/atom.xml";

/// Official UK legislation.gov.uk Atom feed.
pub const UK_LEGISLATION_ATOM_URL: &str = "https://www.legislation.gov.uk/new/data.feed";

/// Official EU EUR-Lex CELLAR SPARQL endpoint.
pub const EURLEX_SPARQL_URL: &str = "https://publications.europa.eu/webapi/rdf/sparql";

/// Official EU EUR-Lex Official Journal daily RSS feed.
pub const EURLEX_OJ_RSS_URL: &str = "https://eur-lex.europa.eu/oj/daily-view/rss.xml";

/// Per-source timeout applied to parallel legal upstream requests.
const LEGAL_SOURCE_TIMEOUT: Duration = Duration::from_secs(8);

/// Official European Court of Human Rights (HUDOC) live JSON search API endpoint.
pub const ECHR_HUDOC_JSON_URL: &str = "https://hudoc.echr.coe.int/app/query/results";

/// Alias kept for backward compatibility (points to the live HUDOC JSON API; legacy RSS returns 404).
pub const ECHR_HUDOC_RSS_URL: &str = ECHR_HUDOC_JSON_URL;

/// Official German Gesetze im Internet RSS feed.
pub const DE_GESETZE_RSS_URL: &str = "https://www.gesetze-im-internet.de/aktuell.xml";

/// Official German Rechtsprechung im Internet RSS feed.
pub const DE_RECHTSPRECHUNG_RSS_URL: &str =
    "https://www.rechtsprechung-im-internet.de/jportal/docs/bsjrs/index.xml";

/// Official Supreme Court of Canada RSS feed.
pub const CA_SCC_RSS_URL: &str = "https://www.scc-csc.ca/case-dossier/cms-sgd/rss-eng.aspx";

/// Official Australian Federal Register of Legislation RSS feed.
pub const AU_LEGISLATION_RSS_URL: &str = "https://www.legislation.gov.au/RSS/WhatsNew.xml";

/// Official Japanese e-Gov Law API v2 JSON endpoint.
pub const JP_EGOV_V2_URL: &str = "https://laws.e-gov.go.jp/api/2/laws";

/// Supported legal jurisdictions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum LegalJurisdiction {
    /// United States federal legal sources.
    Us,
    /// United Kingdom legal and case-law sources.
    Gb,
    /// European Union & ECHR legal sources.
    Eu,
    /// Germany federal legislation and court decisions.
    De,
    /// Canada federal legislation and Supreme Court.
    Ca,
    /// Australia federal register of legislation.
    Au,
    /// Japan e-Gov Law API v2.
    Jp,
}

impl LegalJurisdiction {
    /// All supported jurisdictions in canonical order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Us,
            Self::Gb,
            Self::Eu,
            Self::De,
            Self::Ca,
            Self::Au,
            Self::Jp,
        ]
    }

    /// Uppercase ISO-2 / region code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Us => "US",
            Self::Gb => "GB",
            Self::Eu => "EU",
            Self::De => "DE",
            Self::Ca => "CA",
            Self::Au => "AU",
            Self::Jp => "JP",
        }
    }

    /// Lowercase slug identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Us => "us",
            Self::Gb => "gb",
            Self::Eu => "eu",
            Self::De => "de",
            Self::Ca => "ca",
            Self::Au => "au",
            Self::Jp => "jp",
        }
    }

    /// Parses a country/jurisdiction code or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "us" | "usa" | "united-states" => Some(Self::Us),
            "gb" | "uk" | "united-kingdom" => Some(Self::Gb),
            "eu" | "europe" | "eea" => Some(Self::Eu),
            "de" | "germany" | "deutschland" => Some(Self::De),
            "ca" | "canada" => Some(Self::Ca),
            "au" | "australia" => Some(Self::Au),
            "jp" | "japan" => Some(Self::Jp),
            _ => None,
        }
    }
}

impl fmt::Display for LegalJurisdiction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl FromStr for LegalJurisdiction {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            SocialError::InvalidInput(format!(
                "unknown legal jurisdiction '{s}'; expected one of: US, GB, EU, DE, CA, AU, JP"
            ))
        })
    }
}

/// Category of public legal instrument or feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LegalSourceKind {
    /// Enacted statutes, bills, or acts.
    Legislation,
    /// Executive/agency regulations and rulemaking.
    Regulation,
    /// Judicial opinions, judgments, and tribunal decisions.
    CaseLaw,
    /// Official daily journal or gazette.
    OfficialJournal,
}

impl LegalSourceKind {
    /// Canonical kebab-case slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Legislation => "legislation",
            Self::Regulation => "regulation",
            Self::CaseLaw => "case-law",
            Self::OfficialJournal => "official-journal",
        }
    }

    /// Parses a legal source kind slug or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let norm = input.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "legislation" | "statute" | "statutes" | "law" | "laws" | "bill" | "bills" => {
                Some(Self::Legislation)
            }
            "regulation" | "regulations" | "rule" | "rules" | "cfr" => Some(Self::Regulation),
            "case-law" | "caselaw" | "case" | "cases" | "judgment" | "judgments" => {
                Some(Self::CaseLaw)
            }
            "official-journal" | "journal" | "gazette" => Some(Self::OfficialJournal),
            _ => None,
        }
    }
}

impl fmt::Display for LegalSourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LegalSourceKind {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            SocialError::InvalidInput(format!(
                "unknown legal source kind '{s}'; expected one of: legislation, regulation, case-law, official-journal"
            ))
        })
    }
}

/// Static descriptor for a zero-key official legal source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LegalSourceEntry {
    /// Stable unique source identifier.
    pub id: &'static str,
    /// Official display name.
    pub name: &'static str,
    /// Jurisdiction code.
    pub jurisdiction: LegalJurisdiction,
    /// Primary legal document kind.
    pub kind: LegalSourceKind,
    /// Wire format (`json`, `rss`, `atom`, `sparql-json`, `xml`).
    pub format: &'static str,
    /// Canonical endpoint URL.
    pub url: &'static str,
    /// Whether the endpoint requires zero API keys.
    pub zero_key: bool,
}

/// Embedded registry of zero-key official legal and case-law sources.
pub const LEGAL_SOURCE_REGISTRY: &[LegalSourceEntry] = &[
    LegalSourceEntry {
        id: "us-federal-register",
        name: "US Federal Register",
        jurisdiction: LegalJurisdiction::Us,
        kind: LegalSourceKind::Regulation,
        format: "json",
        url: FEDERAL_REGISTER_API_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "us-ecfr",
        name: "US eCFR",
        jurisdiction: LegalJurisdiction::Us,
        kind: LegalSourceKind::Regulation,
        format: "json",
        url: ECFR_SEARCH_API_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "us-govinfo-bills-rss",
        name: "US GovInfo Bills RSS",
        jurisdiction: LegalJurisdiction::Us,
        kind: LegalSourceKind::Legislation,
        format: "rss",
        url: GOVINFO_BILLS_RSS_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "us-govinfo-fr-rss",
        name: "US GovInfo Federal Register RSS",
        jurisdiction: LegalJurisdiction::Us,
        kind: LegalSourceKind::OfficialJournal,
        format: "rss",
        url: GOVINFO_FR_RSS_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "gb-find-case-law",
        name: "UK Find Case Law",
        jurisdiction: LegalJurisdiction::Gb,
        kind: LegalSourceKind::CaseLaw,
        format: "atom",
        url: UK_FIND_CASE_LAW_ATOM_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "gb-legislation",
        name: "UK legislation.gov.uk",
        jurisdiction: LegalJurisdiction::Gb,
        kind: LegalSourceKind::Legislation,
        format: "atom",
        url: UK_LEGISLATION_ATOM_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "eu-eurlex-sparql",
        name: "EU EUR-Lex SPARQL",
        jurisdiction: LegalJurisdiction::Eu,
        kind: LegalSourceKind::Legislation,
        format: "sparql-json",
        url: EURLEX_SPARQL_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "eu-eurlex-oj-rss",
        name: "EU EUR-Lex Official Journal RSS",
        jurisdiction: LegalJurisdiction::Eu,
        kind: LegalSourceKind::OfficialJournal,
        format: "rss",
        url: EURLEX_OJ_RSS_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "eu-echr-hudoc",
        name: "ECHR HUDOC JSON API",
        jurisdiction: LegalJurisdiction::Eu,
        kind: LegalSourceKind::CaseLaw,
        format: "json",
        url: ECHR_HUDOC_JSON_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "de-gesetze-im-internet",
        name: "DE Gesetze im Internet",
        jurisdiction: LegalJurisdiction::De,
        kind: LegalSourceKind::Legislation,
        format: "rss",
        url: DE_GESETZE_RSS_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "de-rechtsprechung-im-internet",
        name: "DE Rechtsprechung im Internet",
        jurisdiction: LegalJurisdiction::De,
        kind: LegalSourceKind::CaseLaw,
        format: "rss",
        url: DE_RECHTSPRECHUNG_RSS_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "ca-scc-rss",
        name: "CA Supreme Court of Canada RSS",
        jurisdiction: LegalJurisdiction::Ca,
        kind: LegalSourceKind::CaseLaw,
        format: "rss",
        url: CA_SCC_RSS_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "au-federal-register-legislation",
        name: "AU Federal Register of Legislation",
        jurisdiction: LegalJurisdiction::Au,
        kind: LegalSourceKind::Legislation,
        format: "rss",
        url: AU_LEGISLATION_RSS_URL,
        zero_key: true,
    },
    LegalSourceEntry {
        id: "jp-egov-v2",
        name: "JP e-Gov Law API v2",
        jurisdiction: LegalJurisdiction::Jp,
        kind: LegalSourceKind::Legislation,
        format: "json",
        url: JP_EGOV_V2_URL,
        zero_key: true,
    },
];

/// Lists embedded legal sources, optionally filtered by jurisdiction.
#[must_use]
pub fn list_legal_sources(country: Option<LegalJurisdiction>) -> Vec<&'static LegalSourceEntry> {
    LEGAL_SOURCE_REGISTRY
        .iter()
        .filter(|entry| country.is_none_or(|c| entry.jurisdiction == c))
        .collect()
}

/// Descriptor for an additional curated zero-key official international legal portal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GlobalLegalEndpoint {
    /// Stable unique endpoint identifier.
    pub id: &'static str,
    /// ISO-3166 alpha-2 country or region code (`FR`, `NZ`, `SG`, `IN`, `BR`, `ZA`, `CH`, `NL`, etc.).
    pub country_code: &'static str,
    /// Official portal display name.
    pub name: &'static str,
    /// Primary legal document kind.
    pub kind: LegalSourceKind,
    /// Wire or portal format (`rss`, `atom`, `json`, `xml`, `html`).
    pub format: &'static str,
    /// Canonical HTTPS official government or court portal URL.
    pub url: &'static str,
    /// Whether access requires zero API keys.
    pub zero_key: bool,
}

/// Additional curated zero-key official legal endpoints broadening international coverage
/// beyond the primary [`LEGAL_SOURCE_REGISTRY`] dispatch list.
pub const GLOBAL_LEGAL_ENDPOINTS: &[GlobalLegalEndpoint] = &[
    GlobalLegalEndpoint {
        id: "fr-legifrance",
        country_code: "FR",
        name: "FR Légifrance",
        kind: LegalSourceKind::Legislation,
        format: "html",
        url: "https://www.legifrance.gouv.fr/",
        zero_key: true,
    },
    GlobalLegalEndpoint {
        id: "nz-legislation",
        country_code: "NZ",
        name: "NZ Parliamentary Counsel Office Legislation",
        kind: LegalSourceKind::Legislation,
        format: "xml",
        url: "https://www.legislation.govt.nz/",
        zero_key: true,
    },
    GlobalLegalEndpoint {
        id: "sg-sso-legislation",
        country_code: "SG",
        name: "SG Singapore Statutes Online",
        kind: LegalSourceKind::Legislation,
        format: "html",
        url: "https://sso.agc.gov.sg/",
        zero_key: true,
    },
    GlobalLegalEndpoint {
        id: "in-india-code",
        country_code: "IN",
        name: "IN India Code Digital Repository",
        kind: LegalSourceKind::Legislation,
        format: "html",
        url: "https://www.indiacode.nic.in/",
        zero_key: true,
    },
    GlobalLegalEndpoint {
        id: "br-planalto-legislacao",
        country_code: "BR",
        name: "BR Portal da Legislação (Planalto)",
        kind: LegalSourceKind::Legislation,
        format: "html",
        url: "https://www4.planalto.gov.br/legislacao/",
        zero_key: true,
    },
    GlobalLegalEndpoint {
        id: "za-gov-documents",
        country_code: "ZA",
        name: "ZA Government Legislation & Gazettes",
        kind: LegalSourceKind::OfficialJournal,
        format: "html",
        url: "https://www.gov.za/documents",
        zero_key: true,
    },
    GlobalLegalEndpoint {
        id: "ch-fedlex",
        country_code: "CH",
        name: "CH Fedlex Federal Law",
        kind: LegalSourceKind::Legislation,
        format: "html",
        url: "https://www.fedlex.admin.ch/",
        zero_key: true,
    },
    GlobalLegalEndpoint {
        id: "nl-overheid-wetten",
        country_code: "NL",
        name: "NL wetten.overheid.nl",
        kind: LegalSourceKind::Legislation,
        format: "xml",
        url: "https://wetten.overheid.nl/",
        zero_key: true,
    },
    GlobalLegalEndpoint {
        id: "ie-electronic-statute-book",
        country_code: "IE",
        name: "IE Irish Statute Book",
        kind: LegalSourceKind::Legislation,
        format: "html",
        url: "https://www.irishstatutebook.ie/",
        zero_key: true,
    },
    GlobalLegalEndpoint {
        id: "us-supremecourt-opinions",
        country_code: "US",
        name: "US Supreme Court Opinions",
        kind: LegalSourceKind::CaseLaw,
        format: "html",
        url: "https://www.supremecourt.gov/opinions/opinions.aspx",
        zero_key: true,
    },
];

/// Lists additional global zero-key legal endpoints, optionally filtered by ISO-2 country code.
#[must_use]
pub fn list_global_legal_endpoints(
    country_code: Option<&str>,
) -> Vec<&'static GlobalLegalEndpoint> {
    let needle = country_code
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);
    GLOBAL_LEGAL_ENDPOINTS
        .iter()
        .filter(|entry| {
            needle
                .as_deref()
                .is_none_or(|cc| entry.country_code.eq_ignore_ascii_case(cc))
        })
        .collect()
}

/// Returns total curated zero-key legal endpoints across both primary and global registries.
#[must_use]
pub fn zero_key_legal_endpoint_count() -> usize {
    LEGAL_SOURCE_REGISTRY.iter().filter(|e| e.zero_key).count()
        + GLOBAL_LEGAL_ENDPOINTS.iter().filter(|e| e.zero_key).count()
}

/// Query parameters for [`search_legal`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalQuery {
    /// Free-text search query (matched server-side where supported, or client-side on RSS/Atom feeds).
    pub query: String,
    /// Optional jurisdiction filter (`None` queries US, GB, EU core sources).
    pub country: Option<LegalJurisdiction>,
    /// Optional legal document kind filter.
    pub kind: Option<LegalSourceKind>,
    /// Maximum total items returned (`1..=50`).
    pub limit: usize,
    /// Trim summaries for compact context output.
    pub text_only: bool,
}

impl LegalQuery {
    /// Creates a new [`LegalQuery`] with defaults (`limit = 15`).
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            country: None,
            kind: None,
            limit: DEFAULT_LEGAL_LIMIT,
            text_only: false,
        }
    }

    /// Sets the jurisdiction filter.
    #[must_use]
    pub fn with_country(mut self, country: Option<LegalJurisdiction>) -> Self {
        self.country = country;
        self
    }

    /// Sets the document kind filter.
    #[must_use]
    pub fn with_kind(mut self, kind: Option<LegalSourceKind>) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the result limit, clamped to `1..=50`.
    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit.clamp(1, MAX_LEGAL_LIMIT);
        self
    }

    /// Enables compact text-only summaries.
    #[must_use]
    pub fn with_text_only(mut self, text_only: bool) -> Self {
        self.text_only = text_only;
        self
    }
}

/// Normalized legal, regulatory, or case-law document record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalDocument {
    /// Source registry ID (e.g. `"us-federal-register"`, `"gb-find-case-law"`).
    pub source: String,
    /// Jurisdiction code.
    pub jurisdiction: LegalJurisdiction,
    /// Document category.
    pub kind: LegalSourceKind,
    /// Document or judgment title.
    pub title: String,
    /// Official canonical URL.
    pub url: String,
    /// Official citation, document number, CELEX ID, or law number if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub citation: Option<String>,
    /// Publication or decision date string if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    /// Plain-text abstract or summary snippet.
    pub summary: String,
    /// Issuing agency, court, or legislative body if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agency_or_court: Option<String>,
}

/// Envelope returned by [`search_legal`], always carrying [`LEGAL_DISCLAIMER`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalReport {
    /// Normalized query string.
    pub query: String,
    /// Jurisdictions queried.
    pub jurisdictions: Vec<LegalJurisdiction>,
    /// Returned legal documents.
    pub items: Vec<LegalDocument>,
    /// Source IDs consulted.
    pub sources_consulted: Vec<String>,
    /// Non-fatal diagnostics from partial upstream failures.
    pub warnings: Vec<PlatformDiagnostic>,
    /// Total elapsed milliseconds.
    pub elapsed_ms: u64,
    /// Mandatory non-legal-advice disclaimer.
    pub disclaimer: String,
}

impl LegalReport {
    /// Formats the report as concise Markdown, always including [`LEGAL_DISCLAIMER`].
    #[must_use]
    pub fn format_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("# Legal Research Report: {}\n\n", self.query));
        out.push_str(&format!("> **Disclaimer:** {}\n\n", self.disclaimer));
        if self.items.is_empty() {
            out.push_str("_No matching documents found._\n");
            return out;
        }
        for (idx, doc) in self.items.iter().enumerate() {
            let cite = doc
                .citation
                .as_deref()
                .map(|c| format!(" ({c})"))
                .unwrap_or_default();
            let date = doc
                .published
                .as_deref()
                .map(|d| format!(" — {d}"))
                .unwrap_or_default();
            out.push_str(&format!(
                "{}. **[{}]({})**{} [{} · {}]{}\n",
                idx + 1,
                doc.title,
                doc.url,
                cite,
                doc.jurisdiction,
                doc.kind,
                date
            ));
            if !doc.summary.is_empty() {
                out.push_str(&format!("   {}\n", doc.summary));
            }
        }
        out
    }
}

/// Quotes hyphenated or dotted legal tokens (e.g. `GPL-3.0`, `230-c`) so upstream
/// search engines treat them as literals instead of splitting punctuation or negating terms.
#[must_use]
pub fn sanitize_legal_query(query: &str) -> String {
    query
        .split_whitespace()
        .map(|tok| {
            let already_quoted = tok.starts_with('"') && tok.ends_with('"') && tok.len() >= 2;
            if !already_quoted && (tok.contains('-') || tok.contains('.')) {
                format!("\"{tok}\"")
            } else {
                tok.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Returns `true` when the query references landmark EU legal instruments that should
/// prioritize EU sources even when no explicit jurisdiction filter is passed.
#[must_use]
pub fn is_eu_primary_query(query: &str) -> bool {
    let lower = query.to_ascii_lowercase();
    if lower.contains("ai act") {
        return true;
    }
    lower.split(|c: char| !c.is_alphanumeric()).any(|tok| {
        matches!(
            tok,
            "gdpr" | "dma" | "dsa" | "dora" | "nis2" | "eidas" | "mifid" | "sfdr"
        )
    })
}

/// Builds the official US Federal Register search JSON URL.
#[must_use]
pub fn build_federal_register_url(query: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_LEGAL_LIMIT);
    let sanitized = sanitize_legal_query(query);
    format!(
        "{FEDERAL_REGISTER_API_URL}?conditions%5Bterm%5D={}&per_page={clamped}",
        encode_param(&sanitized)
    )
}

/// Parses a US Federal Register v1 documents JSON response.
pub fn parse_federal_register_json(json: &str, limit: usize) -> SocialResult<Vec<LegalDocument>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "us-federal-register".to_string(),
        detail: e.to_string(),
    })?;
    let results = val
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in results.iter().take(limit.clamp(1, MAX_LEGAL_LIMIT)) {
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        let url = item
            .get("html_url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if title.is_empty() || url.is_empty() {
            continue;
        }
        let citation = item
            .get("document_number")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                item.get("citation")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
        let published = item
            .get("publication_date")
            .and_then(Value::as_str)
            .map(str::to_string);
        let summary = item
            .get("abstract")
            .and_then(Value::as_str)
            .map(|s| truncate_chars(&strip_html_tags(s), 400))
            .unwrap_or_default();
        let agency_or_court = item
            .get("agencies")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|a| a.get("name"))
            .and_then(Value::as_str)
            .map(str::to_string);
        out.push(LegalDocument {
            source: "us-federal-register".to_string(),
            jurisdiction: LegalJurisdiction::Us,
            kind: LegalSourceKind::Regulation,
            title,
            url,
            citation,
            published,
            summary,
            agency_or_court,
        });
    }
    Ok(out)
}

/// Builds the official US eCFR search JSON URL.
#[must_use]
pub fn build_ecfr_search_url(query: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_LEGAL_LIMIT);
    let sanitized = sanitize_legal_query(query);
    format!(
        "{ECFR_SEARCH_API_URL}?query={}&per_page={clamped}",
        encode_param(&sanitized)
    )
}

/// Builds the official US eCFR titles metadata URL.
#[must_use]
pub fn build_ecfr_titles_url() -> String {
    ECFR_TITLES_API_URL.to_string()
}

/// Parses a US eCFR search v1 JSON response.
pub fn parse_ecfr_search_json(json: &str, limit: usize) -> SocialResult<Vec<LegalDocument>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "us-ecfr".to_string(),
        detail: e.to_string(),
    })?;
    let results = val
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in results.iter().take(limit.clamp(1, MAX_LEGAL_LIMIT)) {
        let headings = item.get("headings");
        let title = headings
            .and_then(|h| h.get("section").or_else(|| h.get("title")))
            .and_then(Value::as_str)
            .or_else(|| item.get("label").and_then(Value::as_str))
            .unwrap_or_default()
            .trim()
            .to_string();
        let citation = item
            .get("hierarchy_headings")
            .and_then(|h| h.get("section").or_else(|| h.get("part")))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                item.get("hierarchy")
                    .and_then(|h| h.get("title"))
                    .and_then(Value::as_str)
                    .map(|t| format!("Title {t} CFR"))
            });
        let url = item
            .get("hierarchy")
            .and_then(|h| {
                let t = h.get("title").and_then(Value::as_str)?;
                let sec = h.get("section").and_then(Value::as_str);
                Some(match sec {
                    Some(s) => format!("https://www.ecfr.gov/current/title-{t}/section-{s}"),
                    None => format!("https://www.ecfr.gov/current/title-{t}"),
                })
            })
            .unwrap_or_else(|| "https://www.ecfr.gov/".to_string());
        if title.is_empty() {
            continue;
        }
        let summary = item
            .get("full_text_excerpt")
            .and_then(Value::as_str)
            .map(|s| truncate_chars(&strip_html_tags(s), 400))
            .unwrap_or_default();
        let published = item
            .get("starts_on")
            .and_then(Value::as_str)
            .map(str::to_string);
        out.push(LegalDocument {
            source: "us-ecfr".to_string(),
            jurisdiction: LegalJurisdiction::Us,
            kind: LegalSourceKind::Regulation,
            title,
            url,
            citation,
            published,
            summary,
            agency_or_court: Some("Office of the Federal Register".to_string()),
        });
    }
    Ok(out)
}

/// Builds the official Japanese e-Gov Law API v2 search URL.
#[must_use]
pub fn build_egov_jp_url(keyword: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_LEGAL_LIMIT);
    format!(
        "{JP_EGOV_V2_URL}?keyword={}&limit={clamped}",
        encode_param(keyword)
    )
}

/// Parses a Japanese e-Gov Law API v2 JSON response.
pub fn parse_egov_jp_json(json: &str, limit: usize) -> SocialResult<Vec<LegalDocument>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "jp-egov-v2".to_string(),
        detail: e.to_string(),
    })?;
    let laws = val
        .get("laws")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in laws.iter().take(limit.clamp(1, MAX_LEGAL_LIMIT)) {
        let info = item.get("law_info");
        let rev = item.get("revision_info");
        let law_id = info
            .and_then(|i| i.get("law_id"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let law_num = info
            .and_then(|i| i.get("law_num"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let title = rev
            .and_then(|r| r.get("law_title"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let published = info
            .and_then(|i| i.get("promulgation_date"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let url = if law_id.is_empty() {
            "https://laws.e-gov.go.jp/".to_string()
        } else {
            format!("https://laws.e-gov.go.jp/law/{law_id}")
        };
        let summary = rev
            .and_then(|r| r.get("category"))
            .and_then(Value::as_str)
            .map(|c| format!("Category: {c}"))
            .unwrap_or_default();
        out.push(LegalDocument {
            source: "jp-egov-v2".to_string(),
            jurisdiction: LegalJurisdiction::Jp,
            kind: LegalSourceKind::Legislation,
            title,
            url,
            citation: law_num,
            published,
            summary,
            agency_or_court: Some("Digital Agency (e-Gov Japan)".to_string()),
        });
    }
    Ok(out)
}

/// Filters parsed legal documents so at least one query token appears literally in
/// title, summary, or citation (preventing unrelated upstream fuzzy hits).
fn filter_legal_docs_by_query(docs: Vec<LegalDocument>, query: &str) -> Vec<LegalDocument> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|t| t.trim_matches('"').to_ascii_lowercase())
        .filter(|t| t.chars().count() >= 2)
        .collect();
    if tokens.is_empty() {
        return docs;
    }
    docs.into_iter()
        .filter(|doc| {
            let hay = format!(
                "{} {} {}",
                doc.title.to_ascii_lowercase(),
                doc.summary.to_ascii_lowercase(),
                doc.citation.as_deref().unwrap_or("").to_ascii_lowercase()
            );
            tokens.iter().all(|tok| hay.contains(tok))
        })
        .collect()
}

/// Builds a read-only Virtuoso-optimized SPARQL query for the EU EUR-Lex CELLAR endpoint.
///
/// Uses `bif:contains` full-text indexing, English language filtering, and a date bound
/// to avoid full-graph scans and duplicate multilingual expressions.
#[must_use]
pub fn build_eurlex_sparql_query(keyword: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_LEGAL_LIMIT);
    let safe_kw: String = keyword
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || *c == '-' || *c == '_')
        .collect();
    let terms: Vec<String> = safe_kw
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(|t| format!("'{t}'"))
        .collect();
    let bif_expr = if terms.is_empty() {
        "'directive'".to_string()
    } else {
        terms.join(" AND ")
    };
    format!(
        "PREFIX cdm: <http://publications.europa.eu/ontology/cdm#>\n\
         PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n\
         SELECT DISTINCT ?work ?title ?celex ?date WHERE {{\n\
           ?work cdm:resource_legal_id_celex ?celex .\n\
           ?work cdm:work_date_document ?date .\n\
           FILTER(?date >= \"2020-01-01\"^^xsd:date)\n\
           ?exp cdm:expression_belongs_to_work ?work .\n\
           ?exp cdm:expression_uses_language <http://publications.europa.eu/resource/authority/language/ENG> .\n\
           ?exp cdm:expression_title ?title .\n\
           FILTER(LANG(?title) = \"en\")\n\
           ?title bif:contains \"{bif_expr}\" .\n\
         }} ORDER BY DESC(?date) LIMIT {clamped}"
    )
}

/// Builds the live ECHR HUDOC JSON search API URL.
#[must_use]
pub fn build_echr_hudoc_url(query: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_LEGAL_LIMIT);
    let sanitized = sanitize_legal_query(query);
    let expr = format!("contentsitename:ECHR AND ({sanitized})");
    format!(
        "{ECHR_HUDOC_JSON_URL}?query={}&select=sharepointid,itemid,docname,appno,conclusion,importance,kpdate,respondent&sort=&start=0&length={clamped}",
        encode_param(&expr)
    )
}

/// Parses an ECHR HUDOC `/app/query/results` JSON payload.
pub fn parse_echr_hudoc_json(json: &str, limit: usize) -> SocialResult<Vec<LegalDocument>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "eu-echr-hudoc".to_string(),
        detail: e.to_string(),
    })?;
    let results = val
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in results.iter().take(limit.clamp(1, MAX_LEGAL_LIMIT)) {
        let cols = item.get("columns").unwrap_or(item);
        let title = cols
            .get("docname")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let itemid = cols
            .get("itemid")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let url = itemid
            .map(|id| format!("https://hudoc.echr.coe.int/eng?i={id}"))
            .unwrap_or_else(|| "https://hudoc.echr.coe.int/".to_string());
        let citation = cols
            .get("appno")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let published = cols
            .get("kpdate")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let summary = cols
            .get("conclusion")
            .and_then(Value::as_str)
            .map(|s| truncate_chars(&strip_html_tags(s), 400))
            .unwrap_or_default();
        let agency_or_court = cols
            .get("respondent")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|r| format!("ECHR (Respondent: {r})"))
            .or_else(|| Some("European Court of Human Rights".to_string()));
        out.push(LegalDocument {
            source: "eu-echr-hudoc".to_string(),
            jurisdiction: LegalJurisdiction::Eu,
            kind: LegalSourceKind::CaseLaw,
            title,
            url,
            citation,
            published,
            summary,
            agency_or_court,
        });
    }
    Ok(out)
}

/// Parses an EU EUR-Lex SPARQL JSON results payload.
pub fn parse_eurlex_sparql_json(json: &str, limit: usize) -> SocialResult<Vec<LegalDocument>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "eu-eurlex-sparql".to_string(),
        detail: e.to_string(),
    })?;
    let bindings = val
        .get("results")
        .and_then(|r| r.get("bindings"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    let mut seen_celex = std::collections::HashSet::new();
    let max_items = limit.clamp(1, MAX_LEGAL_LIMIT);
    for row in bindings {
        if out.len() >= max_items {
            break;
        }
        let field = |name: &str| {
            row.get(name)
                .and_then(|o| o.get("value"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let Some(title) = field("title") else {
            continue;
        };
        let celex = field("celex");
        if let Some(ref c) = celex
            && !seen_celex.insert(c.to_ascii_uppercase())
        {
            continue;
        }
        let url = celex
            .as_deref()
            .map(|c| format!("https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX:{c}"))
            .or_else(|| field("work"))
            .unwrap_or_else(|| "https://eur-lex.europa.eu/".to_string());
        let published = field("date");
        out.push(LegalDocument {
            source: "eu-eurlex-sparql".to_string(),
            jurisdiction: LegalJurisdiction::Eu,
            kind: LegalSourceKind::Legislation,
            title,
            url,
            citation: celex,
            published,
            summary: String::new(),
            agency_or_court: Some("Publications Office of the European Union".to_string()),
        });
    }
    Ok(out)
}

/// Parses an RSS or Atom feed XML document into normalized [`LegalDocument`] records.
#[must_use]
pub fn parse_legal_feed_xml(
    xml: &str,
    source_name: &str,
    jurisdiction: LegalJurisdiction,
    kind: LegalSourceKind,
    query_filter: Option<&str>,
    limit: usize,
) -> Vec<LegalDocument> {
    let needle = query_filter
        .map(|q| q.trim().to_ascii_lowercase())
        .filter(|q| !q.is_empty());
    parse_feed_entries(xml, source_name)
        .into_iter()
        .filter(|entry| {
            let Some(ref q) = needle else { return true };
            entry.title.to_ascii_lowercase().contains(q)
                || entry.summary.to_ascii_lowercase().contains(q)
        })
        .take(limit.clamp(1, MAX_LEGAL_LIMIT))
        .map(|entry| LegalDocument {
            source: source_name.to_string(),
            jurisdiction,
            kind,
            title: entry.title,
            url: entry.url,
            citation: None,
            published: entry.published,
            summary: entry.summary,
            agency_or_court: entry.author,
        })
        .collect()
}

async fn fetch_text_with_timeout(
    fetcher: &dyn Fetcher,
    req: bs_core::traits::FetchRequest,
    source_name: &str,
) -> SocialResult<String> {
    match tokio::time::timeout(LEGAL_SOURCE_TIMEOUT, fetch_text(fetcher, req, source_name)).await {
        Ok(res) => res,
        Err(_) => Err(SocialError::Fetch(bs_core::BeastError::Timeout)),
    }
}

/// Executes a zero-key public legal search across the requested jurisdiction(s)
/// concurrently with per-source 8-second timeouts.
///
/// Always populates [`LegalReport::disclaimer`] with [`LEGAL_DISCLAIMER`].
/// Partial upstream failures are recorded in [`LegalReport::warnings`].
pub async fn search_legal(
    fetcher: Arc<dyn Fetcher>,
    query: LegalQuery,
) -> SocialResult<LegalReport> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    if query.limit == 0 {
        return Ok(LegalReport {
            query: trimmed.to_string(),
            jurisdictions: Vec::new(),
            items: Vec::new(),
            sources_consulted: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            disclaimer: LEGAL_DISCLAIMER.to_string(),
        });
    }
    let started = Instant::now();
    let limit = query.limit.clamp(1, MAX_LEGAL_LIMIT);
    let jurisdictions = match query.country {
        Some(c) => vec![c],
        None if is_eu_primary_query(trimmed) => vec![
            LegalJurisdiction::Eu,
            LegalJurisdiction::Gb,
            LegalJurisdiction::Us,
        ],
        None => vec![
            LegalJurisdiction::Us,
            LegalJurisdiction::Gb,
            LegalJurisdiction::Eu,
        ],
    };

    type TaskOutput = (usize, String, Vec<LegalDocument>, Vec<PlatformDiagnostic>);
    let mut set: JoinSet<TaskOutput> = JoinSet::new();
    let mut sources_consulted = Vec::new();
    let mut next_order = 0usize;

    for jur in &jurisdictions {
        match jur {
            LegalJurisdiction::Us => {
                if query.kind.is_none() || query.kind == Some(LegalSourceKind::Regulation) {
                    let order = next_order;
                    next_order += 1;
                    sources_consulted.push("us-federal-register".to_string());
                    let f = Arc::clone(&fetcher);
                    let kw = trimmed.to_string();
                    let url = build_federal_register_url(trimmed, limit);
                    set.spawn(async move {
                        let mut docs = Vec::new();
                        let mut warns = Vec::new();
                        match fetch_text_with_timeout(
                            f.as_ref(),
                            api_get(url),
                            "us-federal-register",
                        )
                        .await
                        {
                            Ok(body) => match parse_federal_register_json(&body, limit) {
                                Ok(parsed) => docs = filter_legal_docs_by_query(parsed, &kw),
                                Err(e) => warns.push(PlatformDiagnostic::SchemaChanged {
                                    platform: "us-federal-register".to_string(),
                                    detail: e.to_string(),
                                }),
                            },
                            Err(e) => warns.push(PlatformDiagnostic::SourceError {
                                platform: "us-federal-register".to_string(),
                                detail: e.to_string(),
                            }),
                        }
                        (order, "us-federal-register".to_string(), docs, warns)
                    });
                }
                if query.kind.is_none() || query.kind == Some(LegalSourceKind::Legislation) {
                    let order = next_order;
                    next_order += 1;
                    sources_consulted.push("us-govinfo-bills-rss".to_string());
                    let f = Arc::clone(&fetcher);
                    let kw = trimmed.to_string();
                    set.spawn(async move {
                        let mut docs = Vec::new();
                        let mut warns = Vec::new();
                        match fetch_text_with_timeout(
                            f.as_ref(),
                            api_get(GOVINFO_BILLS_RSS_URL),
                            "us-govinfo-bills-rss",
                        )
                        .await
                        {
                            Ok(xml) => {
                                docs = parse_legal_feed_xml(
                                    &xml,
                                    "us-govinfo-bills-rss",
                                    LegalJurisdiction::Us,
                                    LegalSourceKind::Legislation,
                                    Some(&kw),
                                    limit,
                                );
                            }
                            Err(e) => warns.push(PlatformDiagnostic::SourceError {
                                platform: "us-govinfo-bills-rss".to_string(),
                                detail: e.to_string(),
                            }),
                        }
                        (order, "us-govinfo-bills-rss".to_string(), docs, warns)
                    });
                }
            }
            LegalJurisdiction::Gb => {
                if query.kind.is_none() || query.kind == Some(LegalSourceKind::CaseLaw) {
                    let order = next_order;
                    next_order += 1;
                    sources_consulted.push("gb-find-case-law".to_string());
                    let f = Arc::clone(&fetcher);
                    let url = format!(
                        "{UK_FIND_CASE_LAW_ATOM_URL}?query={}",
                        encode_param(trimmed)
                    );
                    set.spawn(async move {
                        let mut docs = Vec::new();
                        let mut warns = Vec::new();
                        match fetch_text_with_timeout(f.as_ref(), api_get(url), "gb-find-case-law")
                            .await
                        {
                            Ok(xml) => {
                                docs = parse_legal_feed_xml(
                                    &xml,
                                    "gb-find-case-law",
                                    LegalJurisdiction::Gb,
                                    LegalSourceKind::CaseLaw,
                                    None,
                                    limit,
                                );
                            }
                            Err(e) => warns.push(PlatformDiagnostic::SourceError {
                                platform: "gb-find-case-law".to_string(),
                                detail: e.to_string(),
                            }),
                        }
                        (order, "gb-find-case-law".to_string(), docs, warns)
                    });
                }
                if query.kind.is_none() || query.kind == Some(LegalSourceKind::Legislation) {
                    let order = next_order;
                    next_order += 1;
                    sources_consulted.push("gb-legislation".to_string());
                    let f = Arc::clone(&fetcher);
                    let kw = trimmed.to_string();
                    set.spawn(async move {
                        let mut docs = Vec::new();
                        let mut warns = Vec::new();
                        match fetch_text_with_timeout(
                            f.as_ref(),
                            api_get(UK_LEGISLATION_ATOM_URL),
                            "gb-legislation",
                        )
                        .await
                        {
                            Ok(xml) => {
                                docs = parse_legal_feed_xml(
                                    &xml,
                                    "gb-legislation",
                                    LegalJurisdiction::Gb,
                                    LegalSourceKind::Legislation,
                                    Some(&kw),
                                    limit,
                                );
                            }
                            Err(e) => warns.push(PlatformDiagnostic::SourceError {
                                platform: "gb-legislation".to_string(),
                                detail: e.to_string(),
                            }),
                        }
                        (order, "gb-legislation".to_string(), docs, warns)
                    });
                }
            }
            LegalJurisdiction::Eu => {
                if query.kind.is_none() || query.kind == Some(LegalSourceKind::Legislation) {
                    let order = next_order;
                    next_order += 1;
                    sources_consulted.push("eu-eurlex-sparql".to_string());
                    let f = Arc::clone(&fetcher);
                    let kw = trimmed.to_string();
                    let sparql = build_eurlex_sparql_query(trimmed, limit);
                    set.spawn(async move {
                        let mut docs = Vec::new();
                        let mut warns = Vec::new();
                        let mut req = api_post_json(
                            format!(
                                "{EURLEX_SPARQL_URL}?format=application%2Fsparql-results%2Bjson"
                            ),
                            sparql.into_bytes(),
                        );
                        req.content_type = Some("application/sparql-query".to_string());
                        let mut sparql_ok = false;
                        match fetch_text_with_timeout(f.as_ref(), req, "eu-eurlex-sparql").await {
                            Ok(body) => match parse_eurlex_sparql_json(&body, limit) {
                                Ok(parsed) => {
                                    docs = parsed;
                                    sparql_ok = true;
                                }
                                Err(e) => warns.push(PlatformDiagnostic::SchemaChanged {
                                    platform: "eu-eurlex-sparql".to_string(),
                                    detail: e.to_string(),
                                }),
                            },
                            Err(e) => warns.push(PlatformDiagnostic::SourceError {
                                platform: "eu-eurlex-sparql".to_string(),
                                detail: e.to_string(),
                            }),
                        }
                        if !sparql_ok {
                            match fetch_text_with_timeout(
                                f.as_ref(),
                                api_get(EURLEX_OJ_RSS_URL),
                                "eu-eurlex-oj-rss",
                            )
                            .await
                            {
                                Ok(xml) => {
                                    docs = parse_legal_feed_xml(
                                        &xml,
                                        "eu-eurlex-oj-rss",
                                        LegalJurisdiction::Eu,
                                        LegalSourceKind::OfficialJournal,
                                        Some(&kw),
                                        limit,
                                    );
                                }
                                Err(e) => warns.push(PlatformDiagnostic::SourceError {
                                    platform: "eu-eurlex-oj-rss".to_string(),
                                    detail: e.to_string(),
                                }),
                            }
                        }
                        (order, "eu-eurlex-sparql".to_string(), docs, warns)
                    });
                }
                if query.kind.is_none() || query.kind == Some(LegalSourceKind::CaseLaw) {
                    let order = next_order;
                    next_order += 1;
                    sources_consulted.push("eu-echr-hudoc".to_string());
                    let f = Arc::clone(&fetcher);
                    let kw = trimmed.to_string();
                    let url = build_echr_hudoc_url(trimmed, limit);
                    set.spawn(async move {
                        let mut docs = Vec::new();
                        let mut warns = Vec::new();
                        match fetch_text_with_timeout(f.as_ref(), api_get(url), "eu-echr-hudoc")
                            .await
                        {
                            Ok(body) => match parse_echr_hudoc_json(&body, limit) {
                                Ok(parsed) => docs = filter_legal_docs_by_query(parsed, &kw),
                                Err(e) => warns.push(PlatformDiagnostic::SchemaChanged {
                                    platform: "eu-echr-hudoc".to_string(),
                                    detail: e.to_string(),
                                }),
                            },
                            Err(e) => warns.push(PlatformDiagnostic::SourceError {
                                platform: "eu-echr-hudoc".to_string(),
                                detail: e.to_string(),
                            }),
                        }
                        (order, "eu-echr-hudoc".to_string(), docs, warns)
                    });
                }
            }
            LegalJurisdiction::De => {
                let order = next_order;
                next_order += 1;
                sources_consulted.push("de-gesetze-im-internet".to_string());
                let f = Arc::clone(&fetcher);
                let kw = trimmed.to_string();
                set.spawn(async move {
                    let mut docs = Vec::new();
                    let mut warns = Vec::new();
                    match fetch_text_with_timeout(
                        f.as_ref(),
                        api_get(DE_GESETZE_RSS_URL),
                        "de-gesetze-im-internet",
                    )
                    .await
                    {
                        Ok(xml) => {
                            docs = parse_legal_feed_xml(
                                &xml,
                                "de-gesetze-im-internet",
                                LegalJurisdiction::De,
                                LegalSourceKind::Legislation,
                                Some(&kw),
                                limit,
                            );
                        }
                        Err(e) => warns.push(PlatformDiagnostic::SourceError {
                            platform: "de-gesetze-im-internet".to_string(),
                            detail: e.to_string(),
                        }),
                    }
                    (order, "de-gesetze-im-internet".to_string(), docs, warns)
                });
            }
            LegalJurisdiction::Ca => {
                let order = next_order;
                next_order += 1;
                sources_consulted.push("ca-scc-rss".to_string());
                let f = Arc::clone(&fetcher);
                let kw = trimmed.to_string();
                set.spawn(async move {
                    let mut docs = Vec::new();
                    let mut warns = Vec::new();
                    match fetch_text_with_timeout(f.as_ref(), api_get(CA_SCC_RSS_URL), "ca-scc-rss")
                        .await
                    {
                        Ok(xml) => {
                            docs = parse_legal_feed_xml(
                                &xml,
                                "ca-scc-rss",
                                LegalJurisdiction::Ca,
                                LegalSourceKind::CaseLaw,
                                Some(&kw),
                                limit,
                            );
                        }
                        Err(e) => warns.push(PlatformDiagnostic::SourceError {
                            platform: "ca-scc-rss".to_string(),
                            detail: e.to_string(),
                        }),
                    }
                    (order, "ca-scc-rss".to_string(), docs, warns)
                });
            }
            LegalJurisdiction::Au => {
                let order = next_order;
                next_order += 1;
                sources_consulted.push("au-federal-register-legislation".to_string());
                let f = Arc::clone(&fetcher);
                let kw = trimmed.to_string();
                set.spawn(async move {
                    let mut docs = Vec::new();
                    let mut warns = Vec::new();
                    match fetch_text_with_timeout(
                        f.as_ref(),
                        api_get(AU_LEGISLATION_RSS_URL),
                        "au-federal-register-legislation",
                    )
                    .await
                    {
                        Ok(xml) => {
                            docs = parse_legal_feed_xml(
                                &xml,
                                "au-federal-register-legislation",
                                LegalJurisdiction::Au,
                                LegalSourceKind::Legislation,
                                Some(&kw),
                                limit,
                            );
                        }
                        Err(e) => warns.push(PlatformDiagnostic::SourceError {
                            platform: "au-federal-register-legislation".to_string(),
                            detail: e.to_string(),
                        }),
                    }
                    (
                        order,
                        "au-federal-register-legislation".to_string(),
                        docs,
                        warns,
                    )
                });
            }
            LegalJurisdiction::Jp => {
                let order = next_order;
                next_order += 1;
                sources_consulted.push("jp-egov-v2".to_string());
                let f = Arc::clone(&fetcher);
                let url = build_egov_jp_url(trimmed, limit);
                set.spawn(async move {
                    let mut docs = Vec::new();
                    let mut warns = Vec::new();
                    match fetch_text_with_timeout(f.as_ref(), api_get(url), "jp-egov-v2").await {
                        Ok(body) => match parse_egov_jp_json(&body, limit) {
                            Ok(parsed) => docs = parsed,
                            Err(e) => warns.push(PlatformDiagnostic::SchemaChanged {
                                platform: "jp-egov-v2".to_string(),
                                detail: e.to_string(),
                            }),
                        },
                        Err(e) => warns.push(PlatformDiagnostic::SourceError {
                            platform: "jp-egov-v2".to_string(),
                            detail: e.to_string(),
                        }),
                    }
                    (order, "jp-egov-v2".to_string(), docs, warns)
                });
            }
        }
    }

    let mut completed: Vec<TaskOutput> = Vec::with_capacity(next_order);
    while let Some(joined) = set.join_next().await {
        if let Ok(output) = joined {
            completed.push(output);
        }
    }
    completed.sort_by_key(|(order, _, _, _)| *order);

    let mut warnings = Vec::new();
    let mut by_jur: Vec<Vec<LegalDocument>> = vec![Vec::new(); jurisdictions.len()];
    for (_, _, docs, warns) in completed {
        warnings.extend(warns);
        for doc in docs {
            if let Some(pos) = jurisdictions.iter().position(|j| *j == doc.jurisdiction) {
                by_jur[pos].push(doc);
            }
        }
    }

    let mut items = Vec::new();
    if jurisdictions.len() > 1 {
        // Interleave across jurisdictions so a single high-volume source cannot crowd out EU/GB.
        let mut idx = 0usize;
        while items.len() < limit {
            let mut added_any = false;
            for bucket in &by_jur {
                if let Some(doc) = bucket.get(idx) {
                    items.push(doc.clone());
                    added_any = true;
                    if items.len() >= limit {
                        break;
                    }
                }
            }
            if !added_any {
                break;
            }
            idx += 1;
        }
    } else if let Some(bucket) = by_jur.into_iter().next() {
        items = bucket;
        items.truncate(limit);
    }

    if query.text_only {
        for doc in &mut items {
            doc.summary = truncate_chars(&doc.summary, 160);
        }
    }

    Ok(LegalReport {
        query: trimmed.to_string(),
        jurisdictions,
        items,
        sources_consulted,
        warnings,
        elapsed_ms: elapsed_ms(started),
        disclaimer: LEGAL_DISCLAIMER.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    const FIXTURE_FEDERAL_REGISTER: &str = r#"{
        "results": [
            {
                "title": "AI Safety Reporting Requirements",
                "document_number": "2026-01234",
                "html_url": "https://www.federalregister.gov/documents/2026/01/15/2026-01234/ai-safety",
                "publication_date": "2026-01-15",
                "abstract": "Establishes <b>voluntary</b> reporting procedures for frontier models.",
                "agencies": [{"name": "Department of Commerce"}]
            }
        ]
    }"#;

    const FIXTURE_ECFR: &str = r#"{
        "results": [
            {
                "headings": {"section": "§ 164.312 Technical safeguards"},
                "hierarchy": {"title": "45", "section": "164.312"},
                "hierarchy_headings": {"section": "45 CFR § 164.312"},
                "starts_on": "2024-01-01",
                "full_text_excerpt": "Implement technical policies for <em>electronic</em> PHI."
            }
        ]
    }"#;

    const FIXTURE_JP_EGOV: &str = r#"{
        "laws": [
            {
                "law_info": {
                    "law_id": "415AC0000000057",
                    "law_num": "平成十五年法律第五十七号",
                    "promulgation_date": "2003-05-30"
                },
                "revision_info": {
                    "law_title": "個人情報の保護に関する法律",
                    "category": "産業"
                }
            }
        ]
    }"#;

    const FIXTURE_EURLEX_SPARQL: &str = r#"{
        "results": {
            "bindings": [
                {
                    "work": {"value": "http://publications.europa.eu/resource/cellar/abc"},
                    "title": {"value": "Regulation (EU) 2024/1689 (Artificial Intelligence Act)"},
                    "celex": {"value": "32024R1689"},
                    "date": {"value": "2024-06-13"}
                }
            ]
        }
    }"#;

    const FIXTURE_ATOM_UK_CASELAW: &str = r#"<?xml version="1.0" encoding="utf-8"?>
    <feed xmlns="http://www.w3.org/2005/Atom">
      <entry>
        <title>Smith v Secretary of State [2026] UKSC 4</title>
        <link href="https://caselaw.nationalarchives.gov.uk/uksc/2026/4" rel="alternate"/>
        <updated>2026-02-10T10:00:00Z</updated>
        <summary>Judicial review of administrative guidance.</summary>
        <author><name>UK Supreme Court</name></author>
      </entry>
    </feed>"#;

    #[test]
    fn registry_covers_all_jurisdictions() {
        for jur in LegalJurisdiction::all() {
            let sources = list_legal_sources(Some(*jur));
            assert!(!sources.is_empty(), "missing sources for {jur}");
            assert!(sources.iter().all(|s| s.zero_key));
        }
    }

    #[test]
    fn parse_federal_register_extracts_fields() {
        let docs = parse_federal_register_json(FIXTURE_FEDERAL_REGISTER, 10).expect("parse");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].jurisdiction, LegalJurisdiction::Us);
        assert_eq!(docs[0].citation.as_deref(), Some("2026-01234"));
        assert_eq!(
            docs[0].agency_or_court.as_deref(),
            Some("Department of Commerce")
        );
        assert!(docs[0].summary.contains("voluntary"));
        assert!(!docs[0].summary.contains("<b>"));
    }

    #[test]
    fn parse_ecfr_extracts_section_and_url() {
        let docs = parse_ecfr_search_json(FIXTURE_ECFR, 10).expect("parse");
        assert_eq!(docs.len(), 1);
        assert_eq!(
            docs[0].url,
            "https://www.ecfr.gov/current/title-45/section-164.312"
        );
        assert_eq!(docs[0].citation.as_deref(), Some("45 CFR § 164.312"));
    }

    #[test]
    fn parse_jp_egov_v2_extracts_law() {
        let docs = parse_egov_jp_json(FIXTURE_JP_EGOV, 10).expect("parse");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].jurisdiction, LegalJurisdiction::Jp);
        assert_eq!(docs[0].url, "https://laws.e-gov.go.jp/law/415AC0000000057");
        assert_eq!(docs[0].published.as_deref(), Some("2003-05-30"));
    }

    #[test]
    fn parse_eurlex_sparql_builds_celex_url() {
        let docs = parse_eurlex_sparql_json(FIXTURE_EURLEX_SPARQL, 10).expect("parse");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].citation.as_deref(), Some("32024R1689"));
        assert!(docs[0].url.contains("CELEX:32024R1689"));
    }

    #[test]
    fn parse_legal_feed_filters_by_query() {
        let matched = parse_legal_feed_xml(
            FIXTURE_ATOM_UK_CASELAW,
            "gb-find-case-law",
            LegalJurisdiction::Gb,
            LegalSourceKind::CaseLaw,
            Some("administrative"),
            10,
        );
        assert_eq!(matched.len(), 1);
        let empty = parse_legal_feed_xml(
            FIXTURE_ATOM_UK_CASELAW,
            "gb-find-case-law",
            LegalJurisdiction::Gb,
            LegalSourceKind::CaseLaw,
            Some("unmatched-keyword"),
            10,
        );
        assert!(empty.is_empty());
    }

    #[tokio::test]
    async fn search_legal_us_includes_disclaimer() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json("federalregister.gov", FIXTURE_FEDERAL_REGISTER)
                .with_xml(
                    "govinfo.gov/rss/bills.xml",
                    "<rss><channel></channel></rss>",
                ),
        );
        let report = search_legal(
            mock,
            LegalQuery::new("AI safety")
                .with_country(Some(LegalJurisdiction::Us))
                .with_limit(5),
        )
        .await
        .expect("search_legal");
        assert_eq!(report.disclaimer, LEGAL_DISCLAIMER);
        assert_eq!(report.items.len(), 1);
        let md = report.format_markdown();
        assert!(md.contains("NOT legal advice"));
    }

    #[test]
    fn empty_query_is_rejected() {
        let rt = tokio::runtime::Runtime::new().expect("rt");
        let mock = Arc::new(MockFetcher::new());
        let err = rt
            .block_on(search_legal(mock, LegalQuery::new("   ")))
            .expect_err("should fail");
        assert!(matches!(err, SocialError::EmptyQuery));
    }

    #[test]
    fn eurlex_sparql_uses_bif_contains_and_date_bound() {
        let sparql = build_eurlex_sparql_query("artificial intelligence", 10);
        assert!(sparql.contains("bif:contains"));
        assert!(sparql.contains("'artificial' AND 'intelligence'"));
        assert!(sparql.contains("2020-01-01"));
    }

    #[tokio::test]
    async fn legal_sanitizes_punctuation_and_prioritizes_eu_for_gdpr() {
        assert_eq!(sanitize_legal_query("GPL-3.0"), "\"GPL-3.0\"");
        assert_eq!(sanitize_legal_query("section 230-c"), "section \"230-c\"");
        assert!(build_federal_register_url("GPL-3.0", 5).contains(&encode_param("\"GPL-3.0\"")));
        assert!(is_eu_primary_query("GDPR"));
        assert!(is_eu_primary_query("EU AI Act compliance"));
        assert!(!is_eu_primary_query("patent law"));

        let mock = Arc::new(
            MockFetcher::new()
                .with_json("federalregister.gov", FIXTURE_FEDERAL_REGISTER)
                .with_xml(
                    "govinfo.gov/rss/bills.xml",
                    "<rss><channel></channel></rss>",
                )
                .with_xml("caselaw.nationalarchives.gov.uk", "<feed></feed>")
                .with_xml("legislation.gov.uk", "<feed></feed>")
                .with_json("publications.europa.eu", FIXTURE_EURLEX_SPARQL)
                .with_json("hudoc.echr.coe.int", r#"{"results":[]}"#),
        );
        let report = search_legal(mock, LegalQuery::new("GDPR").with_limit(5))
            .await
            .expect("gdpr search");
        assert_eq!(report.jurisdictions[0], LegalJurisdiction::Eu);
        assert!(
            report
                .items
                .iter()
                .any(|d| d.jurisdiction == LegalJurisdiction::Eu),
            "expected EU documents for default GDPR query"
        );
        assert_eq!(report.items[0].jurisdiction, LegalJurisdiction::Eu);
    }

    #[test]
    fn parse_echr_hudoc_json_extracts_case_fields() {
        let fixture = r#"{
            "results": [
                {
                    "columns": {
                        "itemid": "001-234567",
                        "docname": "CASE OF DOE v. EXAMPLE",
                        "appno": "12345/20",
                        "kpdate": "2025-05-01T00:00:00",
                        "conclusion": "Violation of Article 8",
                        "respondent": "DEU"
                    }
                }
            ]
        }"#;
        let url = build_echr_hudoc_url("privacy", 5);
        assert!(url.starts_with(ECHR_HUDOC_JSON_URL));
        let docs = parse_echr_hudoc_json(fixture, 5).expect("parse hudoc");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].source, "eu-echr-hudoc");
        assert_eq!(docs[0].url, "https://hudoc.echr.coe.int/eng?i=001-234567");
        assert_eq!(docs[0].citation.as_deref(), Some("12345/20"));
        assert_eq!(docs[0].summary, "Violation of Article 8");
    }

    #[test]
    fn eurlex_sparql_filters_english_and_deduplicates_celex() {
        let sparql = build_eurlex_sparql_query("GDPR", 5);
        assert!(sparql.contains("expression_uses_language"));
        assert!(sparql.contains("authority/language/ENG"));
        assert!(sparql.contains("FILTER(LANG(?title) = \"en\")"));

        let fixture = r#"{
            "results": {
                "bindings": [
                    {"celex":{"value":"32024R1689"},"title":{"value":"AI Act"},"date":{"value":"2024-06-13"}},
                    {"celex":{"value":"32024R1689"},"title":{"value":"Loi IA"},"date":{"value":"2024-06-13"}},
                    {"celex":{"value":"32016R0679"},"title":{"value":"GDPR"},"date":{"value":"2016-04-27"}}
                ]
            }
        }"#;
        let docs = parse_eurlex_sparql_json(fixture, 5).expect("parse eurlex");
        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].citation.as_deref(), Some("32024R1689"));
        assert_eq!(docs[1].citation.as_deref(), Some("32016R0679"));
    }

    #[test]
    fn hudoc_sanitizes_query_and_post_filter_drops_unrelated_docs() {
        let url = build_echr_hudoc_url("GPL-3.0", 5);
        assert!(url.contains(&encode_param("\"GPL-3.0\"")));

        let docs = vec![
            LegalDocument {
                source: "us-federal-register".to_string(),
                jurisdiction: LegalJurisdiction::Us,
                kind: LegalSourceKind::Regulation,
                title: "Open Source Licensing Under GPL-3.0".to_string(),
                url: "https://example.com/1".to_string(),
                citation: None,
                published: None,
                summary: String::new(),
                agency_or_court: None,
            },
            LegalDocument {
                source: "us-federal-register".to_string(),
                jurisdiction: LegalJurisdiction::Us,
                kind: LegalSourceKind::Regulation,
                title: "Unrelated Fisheries Quota Notice".to_string(),
                url: "https://example.com/2".to_string(),
                citation: None,
                published: None,
                summary: "Annual catch limits".to_string(),
                agency_or_court: None,
            },
        ];
        let filtered = filter_legal_docs_by_query(docs, "GPL-3.0");
        assert_eq!(filtered.len(), 1);
        assert!(filtered[0].title.contains("GPL-3.0"));
    }

    #[test]
    fn global_legal_endpoints_broaden_zero_key_international_coverage() {
        let all = list_global_legal_endpoints(None);
        assert!(all.len() >= 10);
        assert!(
            all.iter()
                .all(|e| e.zero_key && e.url.starts_with("https://"))
        );
        assert!(zero_key_legal_endpoint_count() >= LEGAL_SOURCE_REGISTRY.len() + all.len());
        for code in ["FR", "NZ", "SG", "IN", "BR", "ZA", "CH", "NL", "IE"] {
            assert!(
                !list_global_legal_endpoints(Some(code)).is_empty(),
                "missing global legal endpoint for {code}"
            );
        }
    }
}

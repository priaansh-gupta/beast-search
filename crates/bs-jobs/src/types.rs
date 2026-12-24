#![forbid(unsafe_code)]
//! Shared types, query options, records, and errors for `bs-jobs`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Unified result alias for job search operations.
pub type JobResult<T> = std::result::Result<T, JobError>;

/// Errors produced by `bs-jobs`.
#[derive(Debug, Error)]
pub enum JobError {
    /// Query was empty or invalid.
    #[error("invalid job query: {0}")]
    InvalidQuery(String),

    /// Upstream HTTP or search provider failure.
    #[error("job source error ({source_name}): {message}")]
    Source {
        /// Identifier of the failing ATS, feed, or board search source.
        source_name: String,
        /// Underlying diagnostic message.
        message: String,
    },

    /// JSON or XML payload could not be parsed.
    #[error("failed to parse job payload from {source_name}: {message}")]
    Parse {
        /// Identifier of the source.
        source_name: String,
        /// Diagnostic message.
        message: String,
    },

    /// Embedded registry data failed to deserialize.
    #[error("registry error: {0}")]
    Registry(String),

    /// Core Beast Search error.
    #[error(transparent)]
    Core(#[from] bs_core::BeastError),
}

/// Supported public ATS platforms for Tier 1 direct API polling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AtsPlatform {
    /// Greenhouse Job Board API.
    Greenhouse,
    /// Lever Postings API.
    Lever,
    /// Ashby Public Posting API.
    Ashby,
    /// Workday CXS JSON endpoint.
    Workday,
    /// SmartRecruiters Public Postings API.
    SmartRecruiters,
    /// Workable Public Account API.
    Workable,
    /// Recruitee Careers Offer API.
    Recruitee,
    /// Personio XML Careers Feed.
    Personio,
    /// Teamtailor Public RSS/JSON Feed.
    Teamtailor,
    /// Breezy HR Public JSON API.
    Breezy,
}

impl AtsPlatform {
    /// Lowercase canonical identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Greenhouse => "greenhouse",
            Self::Lever => "lever",
            Self::Ashby => "ashby",
            Self::Workday => "workday",
            Self::SmartRecruiters => "smartrecruiters",
            Self::Workable => "workable",
            Self::Recruitee => "recruitee",
            Self::Personio => "personio",
            Self::Teamtailor => "teamtailor",
            Self::Breezy => "breezy",
        }
    }

    /// Parses a case-insensitive ATS identifier.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "greenhouse" | "gh" => Some(Self::Greenhouse),
            "lever" => Some(Self::Lever),
            "ashby" | "ashbyhq" => Some(Self::Ashby),
            "workday" | "myworkdayjobs" => Some(Self::Workday),
            "smartrecruiters" | "sr" => Some(Self::SmartRecruiters),
            "workable" => Some(Self::Workable),
            "recruitee" => Some(Self::Recruitee),
            "personio" => Some(Self::Personio),
            "teamtailor" => Some(Self::Teamtailor),
            "breezy" | "breezyhr" => Some(Self::Breezy),
            _ => None,
        }
    }
}

/// Which retrieval tier produced a job record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobTier {
    /// Tier 1: Direct public ATS JSON/XML APIs.
    Ats,
    /// Tier 2: Free zero-key job feeds and APIs.
    Feed,
    /// Tier 3: Declarative country job board search dorks.
    Dork,
}

/// Sort order for returned job listings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobSort {
    /// Ranked by query relevance and cross-source RRF score.
    #[default]
    Relevance,
    /// Newest posted timestamp first.
    Date,
    /// Highest normalized salary first.
    Salary,
}

/// Tier selection mask controlling which retrieval layers execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierMask {
    /// Query Tier 1 direct ATS company boards.
    pub ats: bool,
    /// Query Tier 2 free zero-key feeds.
    pub feeds: bool,
    /// Query Tier 3 country job board dorks via `SearchProvider`.
    pub dorks: bool,
}

impl Default for TierMask {
    fn default() -> Self {
        Self {
            ats: true,
            feeds: true,
            dorks: true,
        }
    }
}

impl TierMask {
    /// Only Tier 1 ATS boards.
    #[must_use]
    pub const fn ats_only() -> Self {
        Self {
            ats: true,
            feeds: false,
            dorks: false,
        }
    }

    /// Only Tier 2 zero-key feeds.
    #[must_use]
    pub const fn feeds_only() -> Self {
        Self {
            ats: false,
            feeds: true,
            dorks: false,
        }
    }

    /// Only Tier 3 regional job board dorks.
    #[must_use]
    pub const fn dorks_only() -> Self {
        Self {
            ats: false,
            feeds: false,
            dorks: true,
        }
    }
}

/// Unified job posting schema shared across all three retrieval tiers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobRecord {
    /// Role title.
    pub title: String,
    /// Hiring company name.
    pub company: String,
    /// Normalized human-readable location string.
    pub location: String,
    /// Lower bound annual-equivalent salary when parsed.
    pub salary_min: Option<u64>,
    /// Upper bound annual-equivalent salary when parsed.
    pub salary_max: Option<u64>,
    /// ISO 4217 currency code (e.g. `"USD"`, `"EUR"`, `"INR"`).
    pub currency: Option<String>,
    /// Whether the posting allows remote work.
    pub remote: bool,
    /// Normalized posting date or raw ISO timestamp when provided.
    pub posted: Option<String>,
    /// Canonical direct application or listing URL.
    pub apply_url: String,
    /// Originating source identifier (e.g. `"greenhouse:stripe"`, `"remoteok"`, `"dork:naukri"`).
    pub source: String,
    /// Two-letter ISO country code or `"GLOBAL"`.
    pub country: String,
    /// Optional concise snippet or description excerpt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    /// Retrieval tier that produced this record.
    #[serde(default = "default_tier")]
    pub tier: JobTier,
    /// Computed relevance / RRF ranking score.
    #[serde(default)]
    pub score: f64,
    /// Work arrangement (`"remote"`, `"hybrid"`, `"onsite"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_mode: Option<String>,
    /// Seniority level (`"intern"`, `"junior"`, `"mid"`, `"senior"`, `"staff"`, `"lead"`, `"principal"`, `"director"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seniority: Option<String>,
    /// Engineering/role category (`"backend"`, `"frontend"`, `"fullstack"`, `"ml"`, `"devops"`, `"mobile"`, `"security"`, `"data"`, `"design"`, `"product"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Normalized skill tags extracted from title/snippet/description.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
    /// Employment type (`"full_time"`, `"part_time"`, `"contract"`, `"internship"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employment_type: Option<String>,
}

const fn default_tier() -> JobTier {
    JobTier::Feed
}

/// Parameters controlling a multi-tier job search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobQuery {
    /// Keywords such as `"rust backend engineer"`.
    pub query: String,
    /// Optional ISO country filter (`"US"`, `"IN"`, `"UK"`, `"DE"`, `"GLOBAL"`, etc.).
    pub country: Option<String>,
    /// Optional region filter (`"global"`, `"india"`, `"europe"`, `"apac"`, `"americas"`, `"mena"`, `"africa"`).
    pub region: Option<String>,
    /// Filter to specific companies or careers URLs (supports auto-detection).
    pub companies: Vec<String>,
    /// Restrict results to remote postings only.
    pub remote_only: bool,
    /// Optional minimum annual salary threshold.
    pub salary_min: Option<u64>,
    /// Maximum number of deduplicated jobs to return.
    pub limit: usize,
    /// Maximum number of Tier 1 ATS boards to poll concurrently when `companies` is empty.
    pub max_ats_boards: usize,
    /// Maximum number of Tier 3 board dork queries to issue.
    pub max_dork_queries: usize,
    /// Output sort ordering.
    pub sort: JobSort,
    /// Which tiers to execute.
    pub tiers: TierMask,
    /// Optional free-text location hint added to dork queries.
    pub location: Option<String>,
    /// Optional work-mode filter (`"remote"`, `"hybrid"`, `"onsite"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_mode: Option<String>,
    /// Optional seniority filter (`"intern"`, `"junior"`, `"mid"`, `"senior"`, `"staff"`, `"lead"`, `"principal"`, `"director"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seniority: Option<String>,
    /// Optional role category filter (`"backend"`, `"frontend"`, `"fullstack"`, `"ml"`, `"devops"`, `"mobile"`, `"security"`, `"data"`, `"design"`, `"product"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Optional required skill tags filter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
    /// Optional employment type filter (`"full_time"`, `"part_time"`, `"contract"`, `"internship"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employment_type: Option<String>,
}

impl JobQuery {
    /// Builds a default 3-tier query for `query`.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            country: None,
            region: None,
            companies: Vec::new(),
            remote_only: false,
            salary_min: None,
            limit: 25,
            max_ats_boards: 8,
            max_dork_queries: 6,
            sort: JobSort::Relevance,
            tiers: TierMask::default(),
            location: None,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        }
    }
}

/// Per-source execution diagnostic returned alongside results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceDiagnostic {
    /// Source identifier (e.g. `"greenhouse:stripe"`, `"remoteok"`).
    pub source: String,
    /// Retrieval tier.
    pub tier: JobTier,
    /// Number of raw postings fetched before deduplication.
    pub count: usize,
    /// Optional non-fatal error or warning message.
    pub warning: Option<String>,
}

/// Aggregated response from [`crate::JobService::search`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobSearchResponse {
    /// Normalized query string.
    pub query: String,
    /// Ranked, deduplicated job records.
    pub jobs: Vec<JobRecord>,
    /// Total raw records collected across sources prior to deduplication.
    pub total_raw: usize,
    /// Per-source counts and warnings.
    pub diagnostics: Vec<SourceDiagnostic>,
    /// Non-fatal warnings surfaced for CLI/MCP display.
    pub warnings: Vec<String>,
    /// Total elapsed wall-clock time in milliseconds.
    pub elapsed_ms: u64,
}

/// Entry in embedded `data/ats_companies.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtsCompany {
    /// Human-readable employer name.
    pub name: String,
    /// ATS slug or Workday `tenant/shard/site` triple.
    pub slug: String,
    /// ATS platform identifier.
    pub ats: AtsPlatform,
    /// Public careers board URL.
    pub board_url: String,
    /// HQ or primary hiring country code (`"US"`, `"IN"`, `"GLOBAL"`, etc.).
    pub country: String,
}

/// Entry in embedded `data/job_boards.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobBoardEntry {
    /// Display name of the job board.
    pub name: String,
    /// Domain or path prefix used in `site:<domain>` dork queries.
    pub domain: String,
    /// Broad geographic region bucket.
    pub region: String,
    /// Two-letter ISO country code or `"GLOBAL"`.
    pub country: String,
    /// Whether this board is a dual-listed LinkedIn regional surface.
    #[serde(default)]
    pub dual_listed: bool,
}

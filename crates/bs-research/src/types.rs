#![forbid(unsafe_code)]
//! Shared types, configuration, and dossier schema for `bs-research`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Default token budget for BM25 passage compression.
pub const DEFAULT_BUDGET_TOKENS: usize = 8_000;
/// Default maximum sources retained from the same normalized domain.
pub const DEFAULT_PER_DOMAIN: usize = 2;
/// Default RRF smoothing constant.
pub const DEFAULT_RRF_K: f64 = 60.0;
/// Default recursive research depth (`1..=3`).
pub const DEFAULT_DEPTH: u8 = 1;
/// Maximum allowed recursive research depth.
pub const MAX_DEPTH: u8 = 3;
/// Default step budget across all depth iterations.
pub const DEFAULT_MAX_STEPS: usize = 12;
/// Default reference year for recency decomposition and staleness checks.
pub const DEFAULT_REFERENCE_YEAR: u16 = 2026;
/// Default age threshold (in years) before a dated source is flagged stale.
pub const DEFAULT_STALE_AFTER_YEARS: u16 = 2;

/// Errors returned by the `bs-research` engine.
#[derive(Debug, Error)]
pub enum ResearchError {
    /// Query was empty or whitespace-only.
    #[error("research query must not be empty")]
    EmptyQuery,
    /// Underlying `bs-core` error.
    #[error("core error: {0}")]
    Core(#[from] bs_core::BeastError),
    /// Underlying `bs-social` error.
    #[error("academic source error: {0}")]
    Social(#[from] bs_social::SocialError),
    /// Underlying `bs-local` error.
    #[error("local docs error: {0}")]
    Local(#[from] bs_local::LocalError),
}

/// Convenience result alias for `bs-research`.
pub type ResearchResult<T> = std::result::Result<T, ResearchError>;

/// Deterministic research angle used in zero-LLM query decomposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResearchAngle {
    /// Foundational concepts, definitions, and architecture overview.
    Overview,
    /// Quantitative benchmarks, metrics, latency, throughput, and numbers.
    Benchmarks,
    /// Limitations, critiques, failure modes, and security/operational risks.
    Critiques,
    /// Formal specifications, RFCs, standards, and peer-reviewed papers.
    Papers,
    /// Recent releases, updates, and current-year developments.
    Recency,
    /// Follow-up expansion derived from top-ranked documents at depth >= 2.
    Expansion,
}

impl ResearchAngle {
    /// Returns the short stable label for this angle.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Benchmarks => "benchmarks",
            Self::Critiques => "critiques",
            Self::Papers => "papers",
            Self::Recency => "recency",
            Self::Expansion => "expansion",
        }
    }

    /// Relative fusion weight for hits originating from this angle.
    #[must_use]
    pub const fn rrf_weight(self) -> f64 {
        match self {
            Self::Overview => 1.15,
            Self::Benchmarks => 1.10,
            Self::Critiques => 1.00,
            Self::Papers => 1.20,
            Self::Recency => 1.05,
            Self::Expansion => 0.85,
        }
    }
}

/// A decomposed or expanded search query associated with a [`ResearchAngle`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AngleQuery {
    /// Research angle this query targets.
    pub angle: ResearchAngle,
    /// Concrete query string sent to search providers.
    pub query: String,
    /// 1-based depth iteration where this query runs.
    pub depth: u8,
}

/// Origin category of a retrieved research document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// General web search result.
    Web,
    /// Academic literature result (arXiv, Europe PMC, OpenAlex).
    Academic,
    /// Local filesystem documentation result (`bs-local`).
    Local,
}

impl SourceKind {
    /// Returns the short stable label for this source kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Academic => "academic",
            Self::Local => "local",
        }
    }
}

/// Normalized candidate document collected across web, academic, and local sources.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResearchDocument {
    /// Canonical URL (or `file://` URI for local documents).
    pub url: String,
    /// Normalized domain (`www.` stripped) or `"local"` for local files.
    pub domain: String,
    /// Document title.
    pub title: String,
    /// Search snippet or abstract summary.
    pub snippet: String,
    /// Full body text if fetched or read locally; otherwise empty.
    pub body: String,
    /// Origin category (`web`, `academic`, `local`).
    pub source_kind: SourceKind,
    /// Specific engine or database name (e.g., `"arxiv"`, `"duckduckgo"`, `"local"`).
    pub engine: String,
    /// Extracted publication year, if known.
    pub published_year: Option<u16>,
    /// Extracted ISO date (`YYYY-MM-DD`) or year string, if known.
    pub published_date: Option<String>,
    /// Fused Reciprocal Rank Fusion score.
    pub rrf_score: f64,
    /// Depth iteration where this document was first discovered.
    pub depth: u8,
    /// Primary angle that produced this document.
    pub origin_angle: ResearchAngle,
    /// Outbound HTTP(S) links discovered inside this document (for depth expansion).
    #[serde(default)]
    pub outbound_links: Vec<String>,
}

/// A heading-delimited passage selected by in-process BM25 compression.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompressedPassage {
    /// 1-based citation index (`[1]..[N]`) referencing [`CitationEntry`].
    pub citation_index: usize,
    /// Source document URL.
    pub source_url: String,
    /// Normalized source domain.
    pub domain: String,
    /// Nearest Markdown heading above this chunk, if any.
    pub heading: Option<String>,
    /// Passage text retained within the token budget.
    pub text: String,
    /// Okapi BM25 relevance score for the query.
    pub bm25_score: f64,
    /// Estimated token count consumed by this passage.
    pub token_estimate: usize,
    /// Source origin category.
    pub source_kind: SourceKind,
}

/// Numbered source entry in the final citation table (`[1]..[N]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CitationEntry {
    /// 1-based citation index (`[1]..[N]`).
    pub index: usize,
    /// Canonical URL.
    pub url: String,
    /// Normalized domain.
    pub domain: String,
    /// Source title.
    pub title: String,
    /// Source origin category.
    pub source_kind: SourceKind,
    /// Originating engine or academic database.
    pub engine: String,
    /// Publication date string if available.
    pub published_date: Option<String>,
    /// Publication year if available.
    pub published_year: Option<u16>,
    /// True when the publication year is older than `reference_year - stale_after_years`.
    pub stale: bool,
    /// Fused RRF score.
    pub rrf_score: f64,
    /// Short snippet for the source table.
    pub snippet: String,
}

/// Category of cross-source factual disagreement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    /// Two sources report disagreeing numeric metrics on the same topic/unit.
    Numeric,
    /// Two sources report disagreeing years/dates on the same topic.
    Date,
}

/// Detected contradiction between two cited sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictFinding {
    /// Type of conflict (`numeric` or `date`).
    pub kind: ConflictKind,
    /// Shared topic keywords linking the two claims.
    pub topic: String,
    /// First claim excerpt.
    pub claim_a: String,
    /// 1-based citation index for source A.
    pub citation_a: usize,
    /// Second claim excerpt.
    pub claim_b: String,
    /// 1-based citation index for source B.
    pub citation_b: usize,
    /// Concise human-readable explanation.
    pub detail: String,
}

/// Configuration for [`crate::ResearchEngine`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchConfig {
    /// Recursive research depth (`1..=3`, clamped automatically).
    pub depth: u8,
    /// Maximum hits retained per normalized domain (`--per-domain`).
    pub per_domain: usize,
    /// Token budget ceiling for BM25 passage compression (`--budget-tokens`).
    pub budget_tokens: usize,
    /// Maximum total search steps across all depths.
    pub max_steps: usize,
    /// Maximum candidate documents per individual search query.
    pub hits_per_query: usize,
    /// Maximum final cited sources in the dossier.
    pub max_sources: usize,
    /// RRF smoothing parameter `k`.
    pub rrf_k: f64,
    /// Enable academic API fan-out (arXiv, Europe PMC, OpenAlex).
    pub include_academic: bool,
    /// Optional local documentation roots searched via `bs-local`.
    pub local_roots: Vec<PathBuf>,
    /// Fetch top web pages via [`bs_core::Fetcher`] to enrich BM25 passages.
    pub fetch_pages: bool,
    /// Maximum web pages hydrated when `fetch_pages` is true.
    pub max_fetch_pages: usize,
    /// Reference year for recency queries and staleness detection.
    pub reference_year: u16,
    /// Flag sources older than this many years as stale.
    pub stale_after_years: u16,
}

impl Default for ResearchConfig {
    fn default() -> Self {
        Self {
            depth: DEFAULT_DEPTH,
            per_domain: DEFAULT_PER_DOMAIN,
            budget_tokens: DEFAULT_BUDGET_TOKENS,
            max_steps: DEFAULT_MAX_STEPS,
            hits_per_query: 8,
            max_sources: 20,
            rrf_k: DEFAULT_RRF_K,
            include_academic: true,
            local_roots: Vec::new(),
            fetch_pages: false,
            max_fetch_pages: 6,
            reference_year: DEFAULT_REFERENCE_YEAR,
            stale_after_years: DEFAULT_STALE_AFTER_YEARS,
        }
    }
}

/// Complete deterministic research dossier produced by `bs-research`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResearchDossier {
    /// Original user research query.
    pub query: String,
    /// Actual recursive depth reached (`1..=3`).
    pub depth_reached: u8,
    /// Reference year used for recency and staleness analysis.
    pub reference_year: u16,
    /// All decomposed and expanded queries executed.
    pub angles: Vec<AngleQuery>,
    /// Total raw candidate documents collected before dedup/capping.
    pub total_candidates: usize,
    /// Number of unique sources retained after RRF and per-domain capping.
    pub selected_sources: usize,
    /// Token budget configured for BM25 compression.
    pub token_budget: usize,
    /// Total estimated tokens used by retained passages.
    pub tokens_used: usize,
    /// Non-fatal per-source warnings.
    pub warnings: Vec<String>,
    /// Wall-clock duration in milliseconds.
    pub elapsed_ms: u64,
    /// Numbered citation entries (`[1]..[N]`).
    pub citations: Vec<CitationEntry>,
    /// BM25-compressed passages referencing `[1]..[N]`.
    pub passages: Vec<CompressedPassage>,
    /// Detected numeric and date conflicts across cited sources.
    pub conflicts: Vec<ConflictFinding>,
    /// 1-based citation indices flagged as stale.
    pub stale_citations: Vec<usize>,
    /// Rendered Markdown dossier with inline `[1]..[N]` citations.
    pub summary_markdown: String,
}

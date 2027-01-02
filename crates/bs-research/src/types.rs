#![forbid(unsafe_code)]
//! Shared types, configuration, and dossier schema for `bs-research`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::window::{ResearchSource, TimeFilter};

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
/// Default Maximal Marginal Relevance trade-off parameter (`λ`).
pub const DEFAULT_MMR_LAMBDA: f64 = 0.70;
/// Default MinHash/Jaccard near-duplicate drop threshold.
pub const DEFAULT_DEDUP_THRESHOLD: f64 = 0.85;

/// Policy mode governing optional BYO (bring-your-own-key) research callbacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ByoMode {
    /// Never invoke optional BYO search or rerank callbacks.
    Off,
    /// Always try zero-key sources first; invoke BYO only when zero-key returns empty or low quality.
    #[default]
    Fallback,
    /// Always try zero-key sources first, then also invoke BYO within `max_calls`.
    Always,
}

/// Budget and trigger policy for optional BYO callbacks in `bs-research`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByoResearchPolicy {
    /// Trigger mode (`fallback` / zero-key-first by default).
    #[serde(default)]
    pub mode: ByoMode,
    /// Maximum number of BYO search/rerank calls permitted per research run.
    #[serde(default = "default_byo_max_calls")]
    pub max_calls: usize,
    /// Minimum zero-key candidate count considered sufficient in `Fallback` mode.
    #[serde(default = "default_byo_min_zero_key_docs")]
    pub min_zero_key_docs: usize,
}

const fn default_byo_max_calls() -> usize {
    2
}

const fn default_byo_min_zero_key_docs() -> usize {
    3
}

impl Default for ByoResearchPolicy {
    fn default() -> Self {
        Self {
            mode: ByoMode::Fallback,
            max_calls: default_byo_max_calls(),
            min_zero_key_docs: default_byo_min_zero_key_docs(),
        }
    }
}

/// IDF weighting strategy for BM25F passage compression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdfMode {
    /// Automatically choose `q`-log odds IDF when hapax density indicates technical/code text.
    #[default]
    Adaptive,
    /// Classic Robertson-Spärck Jones BM25 IDF (`ln((N - df + 0.5)/(df + 0.5) + 1)`).
    Standard,
    /// Force Tsallis `q`-log odds IDF for rare-identifier / technical retrieval.
    QLog,
}

/// Errors returned by the `bs-research` engine.
#[derive(Debug, Error)]
pub enum ResearchError {
    /// Query was empty or whitespace-only.
    #[error("research query must not be empty")]
    EmptyQuery,
    /// Invalid time window, date range, historical slice, or source filter.
    #[error("invalid research filter: {0}")]
    InvalidFilter(String),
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
    /// Hierarchical heading breadcrumb stack `[H1, H2, H3]` above this chunk.
    #[serde(default)]
    pub heading_path: Vec<String>,
    /// Formatted context prefix `[Title | H1 > H2 > H3]` prepended to the chunk.
    #[serde(default)]
    pub breadcrumb: Option<String>,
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
    /// True when an active time filter is enabled and no publication date could be extracted.
    #[serde(default)]
    pub undated: bool,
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
    /// Optional time window, explicit range (`from`/`to`), or historical slice (`ago` + `span`).
    #[serde(default)]
    pub time_filter: TimeFilter,
    /// Optional explicit source filter (`web,hn,reddit,arxiv,news,polymarket`).
    /// When `None`, preserves default behavior (`web` + `academic` when `include_academic` is true).
    #[serde(default)]
    pub sources: Option<Vec<ResearchSource>>,
    /// IDF weighting mode (`adaptive` default, `standard`, or `q_log`).
    #[serde(default)]
    pub idf_mode: IdfMode,
    /// MMR relevance/diversity trade-off `λ` in `[0.0, 1.0]`.
    #[serde(default = "default_mmr_lambda")]
    pub mmr_lambda: f64,
    /// MinHash / 5-shingle Jaccard similarity threshold for dropping syndicated duplicates.
    #[serde(default = "default_dedup_threshold")]
    pub dedup_threshold: f64,
    /// When `true`, skips all network fetches (CAG/CRAG `--offline` local-only mode).
    #[serde(default)]
    pub offline: bool,
    /// Optional strict ISO cutoff (`YYYY-MM-DD`): retains only documents with `published_date < target_date`.
    #[serde(default)]
    pub target_date: Option<String>,
    /// Policy governing optional zero-key-first BYO search/rerank callbacks.
    #[serde(default)]
    pub byo_policy: ByoResearchPolicy,
}

const fn default_mmr_lambda() -> f64 {
    DEFAULT_MMR_LAMBDA
}

const fn default_dedup_threshold() -> f64 {
    DEFAULT_DEDUP_THRESHOLD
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
            time_filter: TimeFilter::default(),
            sources: None,
            idf_mode: IdfMode::Adaptive,
            mmr_lambda: DEFAULT_MMR_LAMBDA,
            dedup_threshold: DEFAULT_DEDUP_THRESHOLD,
            offline: false,
            target_date: None,
            byo_policy: ByoResearchPolicy::default(),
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
    /// Zero-LLM Pass-2 follow-up query suggestions from BM25 entity chaining.
    #[serde(default)]
    pub follow_up_queries: Vec<String>,
    /// Number of optional BYO search/rerank calls executed during this run.
    #[serde(default)]
    pub byo_calls_used: usize,
    /// Remaining BYO call budget after this run.
    #[serde(default)]
    pub byo_calls_remaining: usize,
    /// Number of cache hits observed during this research run.
    #[serde(default)]
    pub cache_hits: usize,
    /// Rendered Markdown dossier with inline `[1]..[N]` citations.
    pub summary_markdown: String,
}

/// Typed discussion comment attached to a primary document candidate.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Comment {
    /// Optional upstream comment identifier used for exact deduplication.
    #[serde(default)]
    pub id: Option<String>,
    /// Optional author handle or display name.
    #[serde(default)]
    pub author: Option<String>,
    /// Comment body text.
    pub body: String,
}

/// Immutable per-run metrics snapshot for a single research execution.
///
/// Always constructed locally per run with zero global mutable counters.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ResearchRunMetrics {
    /// Total decomposed and expanded queries executed in the run.
    pub queries_executed: usize,
    /// Total raw candidate documents collected across all sources.
    pub candidates_collected: usize,
    /// Number of unique sources retained after RRF fusion and capping.
    pub sources_selected: usize,
    /// Number of near-duplicate candidates dropped during dedup.
    pub duplicates_dropped: usize,
    /// Number of compressed passages packed inside the token budget.
    pub passages_packed: usize,
    /// Estimated tokens consumed by the packed passages.
    pub tokens_used: usize,
    /// Configured token budget ceiling.
    pub token_budget: usize,
    /// Non-fatal warnings recorded for this run.
    pub warnings_count: usize,
    /// Number of optional BYO search/rerank calls executed during this run.
    #[serde(default)]
    pub byo_calls_used: usize,
    /// Remaining BYO call budget after this run.
    #[serde(default)]
    pub byo_calls_remaining: usize,
    /// Number of cache hits observed during this research run.
    #[serde(default)]
    pub cache_hits: usize,
    /// Wall-clock duration in milliseconds.
    pub elapsed_ms: u64,
}

impl ResearchRunMetrics {
    /// Builds an immutable [`ResearchRunMetrics`] snapshot from a completed [`ResearchDossier`].
    #[must_use]
    pub fn from_dossier(dossier: &ResearchDossier, duplicates_dropped: usize) -> Self {
        Self {
            queries_executed: dossier.angles.len(),
            candidates_collected: dossier.total_candidates,
            sources_selected: dossier.selected_sources,
            duplicates_dropped,
            passages_packed: dossier.passages.len(),
            tokens_used: dossier.tokens_used,
            token_budget: dossier.token_budget,
            warnings_count: dossier.warnings.len(),
            byo_calls_used: dossier.byo_calls_used,
            byo_calls_remaining: dossier.byo_calls_remaining,
            cache_hits: dossier.cache_hits,
            elapsed_ms: dossier.elapsed_ms,
        }
    }
}

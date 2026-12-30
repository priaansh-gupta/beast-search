//! Repository digesting, architecture diagramming, wiki synthesis, and
//! developer ecosystem registry search (`bs git`).

pub mod anatomy;
pub mod arch_advise;
pub mod arch_map;
pub mod diagram;
pub mod diff_radius;
pub mod forges;
pub mod history;
pub mod ingest;
pub mod redact;
pub mod registry;
pub mod reverse;
pub mod skeleton;
pub mod wiki;

use serde::{Deserialize, Serialize};

pub use anatomy::{
    AnatomyEdge, CachedFileAnatomy, ContentFingerprintCache, ExportedSymbol, FileAnatomy,
    RepoAnatomyReport, TokenSavingsReceipt, build_repo_anatomy, build_repo_anatomy_cached,
    build_repo_anatomy_with_diff, content_fingerprint, estimate_tokens_saved,
    extract_exported_symbols, is_priority_doc,
};
pub use arch_advise::{
    ArchAdvisorReport, ArchAdvisorRequest, ArchDecision, CapacityEstimate, FailureMode,
    advise_architecture,
};
pub use arch_map::{
    ArchHotspot, ArchLayerStats, ArchMapReport, DEFAULT_PAGERANK_ALPHA, DEFAULT_PAGERANK_ITERS,
    RankedNode, build_arch_map, compute_pagerank,
};

pub use diagram::{DiagramEdge, DiagramNode, RepoDiagram, build_mermaid_diagram};
pub use diff_radius::{BlastRadiusReport, FileDiffStat, RiskLevel, analyze_diff_blast_radius};
pub use forges::{
    CommitFilter, CommitSummary, ForgeRepo, GitForge, GithubAuthor, GithubCommit,
    GithubCommitAuthorInfo, GithubCommitPayload, GithubRelease, filter_commits, parse_forge_repo,
    parse_github_commits, parse_github_release, parse_github_releases,
};
pub use history::{
    DEFAULT_HISTORY_LIMIT, DEFAULT_HISTORY_REF, FileHistoryCommit, FileHistoryReport,
    MAX_HISTORY_LIMIT, clamp_history_limit, get_file_history, get_github_file_history,
    get_local_file_history, githistory_url_for_repo, github_file_commits_url, validate_git_ref,
    validate_history_file_path,
};
pub use ingest::{
    estimate_tokens, format_token_count, github_commits_url, github_compare_url,
    github_pr_diff_url, ingest_entries, ingest_local_dir, ingest_zip_bytes, render_digest_sections,
};
pub use redact::{RedactionHit, RedactionResult, is_likely_high_entropy_secret, redact_secrets};
pub use registry::{
    AwesomeEntry, AwesomeResult, EcosystemKind, EcosystemPackage, EcosystemSearchRequest,
    EcosystemSearchResult, search_awesome, search_ecosystem,
};
pub use reverse::{RepoReversePrompt, build_reverse_prompt, gitreverse_url_for_repo};
pub use skeleton::{
    EntityDiffSummary, diff_source_entities, extract_skeleton_symbols, skeletonize_for_ext,
    skeletonize_source,
};
pub use wiki::{ModuleDoc, RepoWiki, build_repo_wiki};

/// Safety limits for repository ingestion to prevent zip-bomb and memory exhaustion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestLimits {
    /// Maximum size of a single file in bytes (default: 10 MiB).
    pub max_file_size_bytes: usize,
    /// Maximum directory nesting depth (default: 20).
    pub max_directory_depth: usize,
    /// Maximum total number of files ingested (default: 500).
    pub max_files: usize,
    /// Maximum total uncompressed bytes across all files (default: 2 MiB).
    pub max_total_size_bytes: usize,
}

impl Default for IngestLimits {
    fn default() -> Self {
        Self {
            max_file_size_bytes: 10 * 1024 * 1024,
            max_directory_depth: 20,
            max_files: 500,
            max_total_size_bytes: 2 * 1024 * 1024,
        }
    }
}

/// Request parameters for repository ingestion (`--ingest` / `--compress`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoIngestRequest {
    /// Target repository slug (`owner/repo`), URL, or local directory path.
    pub target: String,
    /// Optional branch or git ref.
    pub branch: Option<String>,
    /// Optional commit SHA.
    pub commit: Option<String>,
    /// Optional subpath filter inside the repository (e.g. `/src`).
    pub subpath: Option<String>,
    /// Compress output by stripping comments/blank lines and summarizing large blocks.
    pub compress: bool,
    /// Optional glob/pattern exclusions in addition to `.gitignore`.
    pub exclude_patterns: Vec<String>,
    /// Disable default secret redaction on ingested file contents (`--no-redact`).
    #[serde(default)]
    pub no_redact: bool,
    /// Bomb-cap limits.
    pub limits: IngestLimits,
}

impl RepoIngestRequest {
    /// Creates a default ingest request for a repository slug, URL, or local path.
    #[must_use]
    pub fn new(target: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            branch: None,
            commit: None,
            subpath: None,
            compress: false,
            exclude_patterns: Vec::new(),
            no_redact: false,
            limits: IngestLimits::default(),
        }
    }
}

/// A single ingested source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestedFile {
    /// Repository-relative POSIX path.
    pub path: String,
    /// File text content (possibly compressed when `compress` is enabled).
    pub content: String,
    /// Line count of the file.
    pub lines: usize,
    /// Byte size of the file.
    pub bytes: usize,
    /// Estimated LLM token count for this file.
    pub estimated_tokens: usize,
}

/// Complete repository digest containing `summary`, `tree`, and `content` sections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoDigest {
    /// Repository identifier (`owner/repo` or directory name).
    pub repository: String,
    /// Branch name if specified.
    pub branch: Option<String>,
    /// Commit SHA if specified.
    pub commit: Option<String>,
    /// Subpath filter if specified.
    pub subpath: Option<String>,
    /// Number of files included in the digest.
    pub files_analyzed: usize,
    /// Total bytes across included files.
    pub total_bytes: usize,
    /// Total estimated tokens across included files.
    pub estimated_tokens: usize,
    /// Whether ingestion stopped early due to bomb caps.
    pub truncated: bool,
    /// Rendered `summary` section text.
    pub summary: String,
    /// Rendered `tree` section text.
    pub tree: String,
    /// Rendered `content` section text.
    pub content: String,
    /// Structured file records (omitted from default JSON serialization to avoid duplicating `content`).
    #[serde(skip_serializing, default)]
    pub files: Vec<IngestedFile>,
}

/// Request parameters for `--diagram`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoDiagramRequest {
    /// Target repository slug, URL, or local directory path.
    pub target: String,
    /// Optional branch or git ref.
    pub branch: Option<String>,
    /// Optional subpath filter.
    pub subpath: Option<String>,
}

/// Request parameters for `--wiki`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoWikiRequest {
    /// Target repository slug, URL, or local directory path.
    pub target: String,
    /// Optional branch or git ref.
    pub branch: Option<String>,
    /// Optional subpath filter.
    pub subpath: Option<String>,
}

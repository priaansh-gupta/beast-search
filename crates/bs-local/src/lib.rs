#![forbid(unsafe_code)]
//! Local filesystem indexing, fuzzy matching, BM25 content search, live watching,
//! OS fast-path hooks, and AI session log search for Beast Search.

pub mod error;
pub mod fast_path;
pub mod frecency;
pub mod fuzzy;
pub mod index;
pub mod intel;
pub mod security;
pub mod sessions;
pub mod usage;
pub mod walk;
pub mod watch;

pub use error::{LocalError, Result};
pub use fast_path::{FastPathBackend, FastPathProbe, probe_fast_path, try_fast_path_paths};
pub use frecency::{
    FrecencyEntry, SECS_PER_DAY, SECS_PER_HOUR, SECS_PER_MONTH, SECS_PER_WEEK, SEMANTIC_EMBED_DIM,
    cosine_similarity, embed_text_hashed, fnv1a_64, frecency_decay_weight, frecency_score,
    rank_with_frecency, rerank_content_semantic, rerank_fuzzy_semantic, semantic_similarity,
};
pub use fuzzy::{ExtendedQuery, FuzzyMatch, FuzzyMatcher, QueryClause, QueryTerm, QueryTermKind};
pub use index::{
    ContentHit, DEFAULT_MAX_INDEX_FILE_BYTES, GrepContextLine, GrepMatch, GrepSearchOptions,
    IndexStats, LocalContentIndex, grep_search_paths, is_skipped_binary_extension,
    persistent_index_dir,
};
pub use intel::{
    ActionConfirmToken, ArchiveEntry, ArchiveFormat, ArchiveListing, AvailableAvScanner,
    CustomRule, DEFAULT_MAX_ARCHIVE_ENTRIES, DEFAULT_MAX_DUPLICATE_FILE_BYTES,
    DEFAULT_MAX_DUPLICATE_FILES, DEFAULT_MAX_HASH_BYTES, DEFAULT_MAX_SCAN_BYTES,
    DEFAULT_PREVIEW_BYTES, DriveInfo, DuplicateGroup, DuplicateOptions, DuplicateReport,
    ExtractedDocFields, FileActionKind, FileActionPlan, FileFlags, FileProperties,
    FilePropertiesOptions, FileTimestamp, ImageMetadataPresence, MAX_DOC_FIELD_EXTRACT_BYTES,
    MAX_METADATA_PROBE_BYTES, MagicDetection, RulePattern, ThreatFinding, ThreatScanOptions,
    ThreatScanReport, ThreatSeverity, check_extension_spoof, check_suspicious_archive_path,
    detect_available_av_scanners, detect_image_metadata_presence, detect_magic_bytes,
    extract_doc_fields, extract_doc_fields_from_file, find_duplicates, format_unix_iso8601_utc,
    git_status_badge, inspect_file_properties, list_archive_entries, list_mounted_drives,
    load_custom_rules_from_dir, parse_yara_like_rules, probe_image_metadata_file,
    read_bounded_utf8_preview, scan_file_threats, sha256_file_hex,
};
pub use security::{SecurityPolicy, is_sensitive_path};
pub use sessions::{
    DiscoveredSessionFile, SessionProvider, SessionRoot, SessionSearchConfig, SessionSearchReport,
    SessionSearchResult, SessionWalkPolicy, SessionWarning, WarningStage, default_session_roots,
    discover_session_files, search_sessions,
};
pub use usage::{SessionUsage, UsageTotals, aggregate_usage, parse_session_usage_jsonl};
pub use walk::{
    FileFilter, SnapshotEntry, VOLUME_SNAPSHOT_SCHEMA_VERSION, VolumeSnapshot, WalkOptions,
    WalkResult, build_volume_snapshot, detect_file_mime, guess_mime_from_extension,
    load_volume_snapshot, save_volume_snapshot, snapshot_paths_filtered, walk_parallel,
    walk_parallel_filtered, walk_root, walk_root_filtered,
};
pub use watch::{
    LocalWatcher, SelectorDiffEntry, SelectorDiffReport, WatchAlert, WatchAlertKind, WatchEvent,
    WatchEventKind, WatchFilterResult, WatchSelector, WatchSelectorKind, WatchStateStore,
    build_selector_diff_report, evaluate_watch_selector,
};

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Search mode for [`LocalSearchEngine::search`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalSearchMode {
    /// Sub-millisecond fuzzy path matching via `nucleo`.
    FuzzyPath,
    /// Full-text BM25 content search via `tantivy` (`tokio::task::spawn_blocking`).
    ContentBm25,
    /// Combine fuzzy path hits and BM25 content hits.
    Hybrid,
}

/// Configuration for [`LocalSearchEngine`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalSearchConfig {
    /// Allowed root directories (`--allow-local-roots`). Empty fails closed.
    pub allow_local_roots: Vec<PathBuf>,
    /// Traversal options for `ignore` parallel walking.
    pub walk_options: WalkOptions,
    /// Maximum file size in bytes indexed by Tantivy.
    pub max_index_file_bytes: usize,
    /// Whether to attempt OS fast-path hooks (`mdfind`, `plocate`, Windows NTFS probe)
    /// before falling back to `ignore` traversal.
    pub use_os_fast_path: bool,
    /// Maximum number of results to return.
    pub limit: usize,
}

impl Default for LocalSearchConfig {
    fn default() -> Self {
        Self {
            allow_local_roots: Vec::new(),
            walk_options: WalkOptions::default(),
            max_index_file_bytes: DEFAULT_MAX_INDEX_FILE_BYTES,
            use_os_fast_path: true,
            limit: 25,
        }
    }
}

/// Unified local file search response.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalSearchResponse {
    /// Fuzzy path matches.
    pub path_hits: Vec<FuzzyMatch>,
    /// BM25 content matches.
    pub content_hits: Vec<ContentHit>,
    /// Fast-path backend used (or `WalkFallback`).
    pub backend: Option<FastPathBackend>,
    /// Non-fatal traversal warnings.
    pub warnings: Vec<String>,
}

/// High-level local search orchestrator enforcing [`SecurityPolicy`].
#[derive(Debug, Clone)]
pub struct LocalSearchEngine {
    policy: SecurityPolicy,
    config: LocalSearchConfig,
}

impl LocalSearchEngine {
    /// Construct a new [`LocalSearchEngine`] from `config`.
    #[must_use]
    pub fn new(config: LocalSearchConfig) -> Self {
        let policy = SecurityPolicy::new(config.allow_local_roots.clone());
        Self { policy, config }
    }

    /// Return a reference to the enforced [`SecurityPolicy`].
    #[must_use]
    pub const fn policy(&self) -> &SecurityPolicy {
        &self.policy
    }

    /// Search `roots` according to `mode`, enforcing `--allow-local-roots` and
    /// the strict sensitive-path denylist.
    pub async fn search(
        &self,
        roots: &[PathBuf],
        query: &str,
        mode: LocalSearchMode,
    ) -> Result<LocalSearchResponse> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Err(LocalError::EmptyQuery);
        }

        if roots.is_empty() || self.policy.allowed_roots().is_empty() {
            let msg = if self.policy.allowed_roots().is_empty() {
                "no local roots configured (allow_local_roots is empty); pass --root <DIR> / --path <DIR> or run `bs config set allow_local_roots <DIR>`".to_string()
            } else {
                "no search root specified; pass --root <DIR> / --path <DIR>".to_string()
            };
            return Ok(LocalSearchResponse {
                warnings: vec![msg],
                ..Default::default()
            });
        }

        let mut validated_roots = Vec::with_capacity(roots.len());
        for root in roots {
            validated_roots.push(self.policy.validate_root(root)?);
        }

        let mut backend_used = None;
        let mut candidate_files = Vec::new();
        let mut warnings = Vec::new();

        if self.config.use_os_fast_path && mode == LocalSearchMode::FuzzyPath {
            let mut all_fast_paths = Vec::new();
            let mut fast_ok = !validated_roots.is_empty();
            for root in &validated_roots {
                let outcome = try_fast_path_paths(root, trimmed, self.config.limit);
                backend_used = Some(outcome.backend);
                if let Some(paths) = outcome.paths {
                    all_fast_paths.extend(paths);
                } else {
                    fast_ok = false;
                    break;
                }
            }
            if fast_ok {
                candidate_files = all_fast_paths;
            }
        }

        if candidate_files.is_empty() {
            backend_used.get_or_insert(FastPathBackend::WalkFallback);
            let walk_res = walk_parallel(&validated_roots, &self.config.walk_options);
            candidate_files = walk_res.files;
            warnings = walk_res.warnings;
        }

        let mut response = LocalSearchResponse {
            backend: backend_used,
            warnings,
            ..Default::default()
        };

        if matches!(mode, LocalSearchMode::FuzzyPath | LocalSearchMode::Hybrid) {
            let mut matcher = FuzzyMatcher::new();
            response.path_hits = matcher.rank_paths(trimmed, &candidate_files, self.config.limit);
        }

        if matches!(mode, LocalSearchMode::ContentBm25 | LocalSearchMode::Hybrid) {
            let index_dir = persistent_index_dir(&validated_roots);
            let index = match LocalContentIndex::open_or_create(&index_dir) {
                Ok(idx) => idx,
                Err(err) => {
                    response.warnings.push(format!(
                        "persistent index unavailable ({err}); falling back to in-RAM index"
                    ));
                    LocalContentIndex::in_ram()?
                }
            };
            index
                .index_files_incremental(candidate_files, self.config.max_index_file_bytes, true)
                .await?;
            response.content_hits = index.search(trimmed, self.config.limit).await?;
        }

        Ok(response)
    }

    /// Search `roots_override` directly, temporarily allowing those explicit roots
    /// while still enforcing the strict sensitive-path denylist.
    pub async fn search_with_roots_override(
        &self,
        roots_override: &[PathBuf],
        query: &str,
        mode: LocalSearchMode,
    ) -> Result<LocalSearchResponse> {
        let mut cfg = self.config.clone();
        cfg.allow_local_roots = roots_override.to_vec();
        let scoped = Self::new(cfg);
        scoped.search(roots_override, query, mode).await
    }

    /// Start a live `notify` watcher on `roots` (enforcing [`SecurityPolicy`]).
    pub fn watch(
        &self,
        roots: &[PathBuf],
    ) -> Result<(
        LocalWatcher,
        tokio::sync::mpsc::UnboundedReceiver<WatchEvent>,
    )> {
        LocalWatcher::watch_roots(roots, &self.policy)
    }

    /// Execute `--sessions` AI session search.
    pub fn search_sessions(
        &self,
        query: &str,
        config: &SessionSearchConfig,
    ) -> Result<SessionSearchReport> {
        sessions::search_sessions(query, config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn engine_hybrid_search_enforces_roots_and_excludes_sensitive_files() {
        let dir = tempdir().unwrap();
        let outside = tempdir().unwrap();

        let src_dir = dir.path().join("src");
        std::fs::create_dir_all(&src_dir).unwrap();
        let rust_file = src_dir.join("search_engine.rs");
        std::fs::write(
            &rust_file,
            "pub fn hybrid_search() { /* beast local tantivy nucleo */ }",
        )
        .unwrap();
        std::fs::write(dir.path().join(".env"), "SECRET=tantivy_secret").unwrap();

        let engine = LocalSearchEngine::new(LocalSearchConfig {
            allow_local_roots: vec![dir.path().to_path_buf()],
            ..Default::default()
        });

        let denied = engine
            .search(
                &[outside.path().to_path_buf()],
                "search",
                LocalSearchMode::FuzzyPath,
            )
            .await;
        assert!(matches!(denied, Err(LocalError::RootNotAllowed(_))));

        let res = engine
            .search(
                &[dir.path().to_path_buf()],
                "search_engine",
                LocalSearchMode::Hybrid,
            )
            .await
            .unwrap();

        assert!(!res.path_hits.is_empty());
        assert!(!res.content_hits.is_empty());
        assert!(res.content_hits.iter().all(|h| !is_sensitive_path(&h.path)));
    }

    #[tokio::test]
    async fn empty_allow_local_roots_returns_actionable_warning() {
        let engine = LocalSearchEngine::new(LocalSearchConfig::default());
        let res = engine
            .search(&[], "hello", LocalSearchMode::Hybrid)
            .await
            .expect("empty roots should warn instead of silently succeeding");
        assert!(res.path_hits.is_empty());
        assert!(res.content_hits.is_empty());
        assert!(!res.warnings.is_empty());
        assert!(res.warnings[0].contains("allow_local_roots"));
        assert!(res.warnings[0].contains("--root"));
    }
}

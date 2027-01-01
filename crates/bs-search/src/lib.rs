#![forbid(unsafe_code)]
//! Native async meta-search adapters and Reciprocal Rank Fusion (RRF) for Beast Search.
//!
//! Pure-Rust concurrent meta-searcher over [`bs_core::Fetcher`],
//! providing query validation, RRF fusion, and plain-text formatting.

pub mod engines;
pub mod format;
pub mod health;
pub mod rrf;
pub mod similar;
pub mod url_norm;

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use bs_core::{
    Result,
    traits::{Fetcher, SearchProvider, SearchResult},
};

pub use format::{
    DEFAULT_LIMIT, MAX_LIMIT, MAX_SNIPPET, SearchQuery, SummaryCard, build_summary_card,
    clean_snippet, format_search_result, normalize_country_code, validate_query,
};
use health::{EngineHealth, SearchCoalescer};
pub use rrf::{
    FusedHit, SAME_FAMILY_VOTE_WEIGHT, engine_family, fuse_rrf_with_families,
    hybrid_rerank_from_models_dir, hybrid_rerank_static_embed, hybrid_rerank_with_embedder,
    hybrid_rrf_fuse, rrf_overlap_warning,
};
pub use similar::build_similar_queries;
pub use url_norm::{filter_results_by_domains, matches_domain_rule, strip_tracker_params};

/// Configuration for [`MetaSearchEngine`].
#[derive(Debug, Clone)]
pub struct MetaSearchConfig {
    /// Soft cutoff waiting for slower engines once initial results arrive.
    pub soft_timeout: Duration,
    /// Hard upper deadline for the entire fan-out search.
    pub hard_timeout: Duration,
    /// Short grace window after at least two web engines return hits (`None` waits full soft timeout).
    pub quorum_grace: Option<Duration>,
    /// Cooldown applied to an engine after a CAPTCHA or HTTP 429 block.
    pub circuit_breaker_cooldown: Duration,
    /// Reciprocal Rank Fusion smoothing constant (`k = 60.0` by default).
    pub rrf_k: f64,
}

impl Default for MetaSearchConfig {
    fn default() -> Self {
        Self {
            soft_timeout: Duration::from_millis(3_500),
            hard_timeout: Duration::from_millis(8_000),
            quorum_grace: Some(Duration::from_millis(15)),
            circuit_breaker_cooldown: Duration::from_secs(60),
            rrf_k: 60.0,
        }
    }
}

/// Concurrent pure-Rust meta-search engine implementing [`SearchProvider`].
///
/// Fans out across general web search adapters and knowledge APIs over a shared
/// [`Fetcher`], deduplicates canonical URLs, fuses rankings via Reciprocal Rank
/// Fusion (`k = 60`), and guards against rate limits with per-engine token
/// buckets and 60-second CAPTCHA/429 circuit breakers.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use bs_core::{BeastFetcher, SearchProvider};
/// use bs_search::MetaSearchEngine;
///
/// let fetcher = Arc::new(BeastFetcher::new().expect("fetcher builds"));
/// let engine = MetaSearchEngine::new(fetcher);
/// assert_eq!(engine.name(), "meta");
/// ```
pub struct MetaSearchEngine {
    fetcher: Arc<dyn Fetcher>,
    config: MetaSearchConfig,
    health: Arc<EngineHealth>,
    coalescer: SearchCoalescer,
}

impl MetaSearchEngine {
    /// Creates a [`MetaSearchEngine`] with default timeouts and RRF parameters.
    #[must_use]
    pub fn new(fetcher: Arc<dyn Fetcher>) -> Self {
        Self::with_config(fetcher, MetaSearchConfig::default())
    }

    /// Creates a [`MetaSearchEngine`] with explicit [`MetaSearchConfig`].
    #[must_use]
    pub fn with_config(fetcher: Arc<dyn Fetcher>, config: MetaSearchConfig) -> Self {
        let health = Arc::new(EngineHealth::with_default_persistence(
            config.circuit_breaker_cooldown,
        ));
        Self {
            fetcher,
            config,
            health,
            coalescer: SearchCoalescer::new(),
        }
    }

    /// Creates a [`MetaSearchEngine`] with explicit [`MetaSearchConfig`] and in-memory
    /// circuit-breaker state (no host cache persistence).
    #[must_use]
    pub fn with_config_in_memory(fetcher: Arc<dyn Fetcher>, config: MetaSearchConfig) -> Self {
        let health = Arc::new(EngineHealth::new(config.circuit_breaker_cooldown));
        Self {
            fetcher,
            config,
            health,
            coalescer: SearchCoalescer::new(),
        }
    }

    /// Returns the active [`MetaSearchConfig`].
    #[must_use]
    pub const fn config(&self) -> &MetaSearchConfig {
        &self.config
    }

    /// Runs a meta-search restricted to an explicit allowlist of engine names.
    ///
    /// When `engines` is empty, behaves identically to [`SearchProvider::search`].
    /// Bypasses the unfiltered `(query, limit)` coalescer when `engines` is non-empty.
    ///
    /// # Errors
    ///
    /// Returns [`bs_core::BeastError`] if query validation fails.
    pub async fn search_with_engines(
        &self,
        query: &str,
        limit: usize,
        engines: &[String],
    ) -> Result<SearchResult> {
        if engines.is_empty() {
            return self.search(query, limit).await;
        }
        let normalized = validate_query(query)?;
        if limit == 0 {
            return Ok(SearchResult {
                query: normalized,
                hits: Vec::new(),
                elapsed_ms: 0,
                answers: Vec::new(),
                infoboxes: Vec::new(),
                unresponsive_engines: Vec::new(),
            });
        }
        let clamped_limit = limit.clamp(1, MAX_LIMIT);
        engines::run_meta_search_filtered(
            normalized,
            clamped_limit,
            Arc::clone(&self.fetcher),
            Arc::clone(&self.health),
            &self.config,
            Some(engines),
        )
        .await
    }
}

#[async_trait]
impl SearchProvider for MetaSearchEngine {
    fn name(&self) -> &'static str {
        "meta"
    }

    async fn search(&self, query: &str, limit: usize) -> Result<SearchResult> {
        let normalized = validate_query(query)?;
        if limit == 0 {
            return Ok(SearchResult {
                query: normalized,
                hits: Vec::new(),
                elapsed_ms: 0,
                answers: Vec::new(),
                infoboxes: Vec::new(),
                unresponsive_engines: Vec::new(),
            });
        }
        let clamped_limit = limit.clamp(1, MAX_LIMIT);
        self.coalescer
            .run(&normalized, clamped_limit, || {
                engines::run_meta_search(
                    normalized.clone(),
                    clamped_limit,
                    Arc::clone(&self.fetcher),
                    Arc::clone(&self.health),
                    &self.config,
                )
            })
            .await
    }
}

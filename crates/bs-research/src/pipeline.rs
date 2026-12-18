#![forbid(unsafe_code)]
//! Recursive depth orchestration pipeline for `bs-research`.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::{Fetcher, SearchProvider};
use bs_search::MetaSearchEngine;

use crate::bm25::compress_passages_bm25;
use crate::cite::{build_citations, detect_conflicts};
use crate::decompose::{decompose_query, expand_queries_from_docs, normalize_query};
use crate::render::render_dossier_markdown;
use crate::rerank::{RankedBatch, fuse_with_domain_cap};
use crate::sources::{
    fan_out_web, fetch_academic_batch, fetch_local_batch, hydrate_outbound_links,
    hydrate_selected_bodies,
};
use crate::types::{
    AngleQuery, MAX_DEPTH, ResearchAngle, ResearchConfig, ResearchDossier, ResearchError,
    ResearchResult,
};

const MAX_EXPANSION_LINKS_FETCHED: usize = 3;

/// Deterministic zero-LLM deep research orchestrator.
pub struct ResearchEngine {
    fetcher: Arc<dyn Fetcher>,
    search_provider: Arc<dyn SearchProvider>,
    config: ResearchConfig,
}

impl ResearchEngine {
    /// Creates a [`ResearchEngine`] backed by [`MetaSearchEngine`] and `fetcher`.
    #[must_use]
    pub fn new(fetcher: Arc<dyn Fetcher>, config: ResearchConfig) -> Self {
        let search_provider: Arc<dyn SearchProvider> =
            Arc::new(MetaSearchEngine::new(Arc::clone(&fetcher)));
        Self {
            fetcher,
            search_provider,
            config,
        }
    }

    /// Creates a [`ResearchEngine`] with a custom [`SearchProvider`] (useful for tests or BYOK).
    #[must_use]
    pub fn with_search_provider(
        fetcher: Arc<dyn Fetcher>,
        search_provider: Arc<dyn SearchProvider>,
        config: ResearchConfig,
    ) -> Self {
        Self {
            fetcher,
            search_provider,
            config,
        }
    }

    /// Returns the active [`ResearchConfig`].
    #[must_use]
    pub const fn config(&self) -> &ResearchConfig {
        &self.config
    }

    /// Executes the full deterministic deep research pipeline for `query`.
    pub async fn research(&self, query: &str) -> ResearchResult<ResearchDossier> {
        let normalized = normalize_query(query);
        if normalized.is_empty() {
            return Err(ResearchError::EmptyQuery);
        }

        let started = Instant::now();
        let target_depth = self.config.depth.clamp(1, MAX_DEPTH);
        let max_steps = self.config.max_steps.max(1);
        let mut steps_used = 0usize;
        let mut depth_reached = 1u8;

        let mut all_angles: Vec<AngleQuery> = Vec::new();
        let mut seen_queries: HashSet<String> = HashSet::new();
        let mut batches: Vec<RankedBatch> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut total_candidates = 0usize;

        let initial_angles = decompose_query(&normalized, self.config.reference_year);
        let mut pending: Vec<AngleQuery> = initial_angles.into_iter().take(max_steps).collect();
        for a in &pending {
            seen_queries.insert(a.query.to_ascii_lowercase());
        }

        for depth in 1..=target_depth {
            if pending.is_empty() || steps_used >= max_steps {
                break;
            }
            depth_reached = depth;
            let remaining = max_steps.saturating_sub(steps_used);
            let round_queries: Vec<AngleQuery> = pending.drain(..).take(remaining).collect();
            steps_used += round_queries.len();
            all_angles.extend(round_queries.clone());

            let (web_batches, web_warnings, web_count) = fan_out_web(
                Arc::clone(&self.search_provider),
                &round_queries,
                self.config.hits_per_query,
            )
            .await;
            total_candidates += web_count;
            batches.extend(web_batches);
            warnings.extend(web_warnings);

            if depth == 1 {
                self.run_depth_one_extras(
                    &normalized,
                    &mut batches,
                    &mut warnings,
                    &mut total_candidates,
                )
                .await;
            }

            if depth < target_depth && steps_used < max_steps {
                let intermediate = fuse_with_domain_cap(
                    &batches,
                    self.config.rrf_k,
                    self.config.per_domain,
                    self.config.max_sources,
                );
                if self.config.fetch_pages {
                    let outbound = hydrate_outbound_links(
                        Arc::clone(&self.fetcher),
                        &intermediate,
                        MAX_EXPANSION_LINKS_FETCHED,
                        depth + 1,
                        &mut warnings,
                    )
                    .await;
                    if !outbound.is_empty() {
                        total_candidates += outbound.len();
                        batches.push(RankedBatch {
                            weight: ResearchAngle::Expansion.rrf_weight(),
                            docs: outbound,
                        });
                    }
                }
                let max_new = (max_steps - steps_used).min(3);
                pending = expand_queries_from_docs(
                    &normalized,
                    &intermediate,
                    &seen_queries,
                    depth + 1,
                    max_new,
                );
                for a in &pending {
                    seen_queries.insert(a.query.to_ascii_lowercase());
                }
            }
        }

        let mut selected = fuse_with_domain_cap(
            &batches,
            self.config.rrf_k,
            self.config.per_domain,
            self.config.max_sources,
        );

        if self.config.fetch_pages && !selected.is_empty() {
            hydrate_selected_bodies(
                Arc::clone(&self.fetcher),
                &mut selected,
                self.config.max_fetch_pages,
                &mut warnings,
            )
            .await;
        }

        let (citations, stale_citations) = build_citations(
            &selected,
            self.config.reference_year,
            self.config.stale_after_years,
        );
        let (passages, tokens_used) =
            compress_passages_bm25(&normalized, &selected, self.config.budget_tokens);
        let conflicts = detect_conflicts(&passages);
        let summary_markdown = render_dossier_markdown(
            &normalized,
            &citations,
            &passages,
            &conflicts,
            &stale_citations,
            tokens_used,
            self.config.budget_tokens,
        );

        Ok(ResearchDossier {
            query: normalized,
            depth_reached,
            reference_year: self.config.reference_year,
            angles: all_angles,
            total_candidates,
            selected_sources: selected.len(),
            token_budget: self.config.budget_tokens,
            tokens_used,
            warnings,
            elapsed_ms: started.elapsed().as_millis() as u64,
            citations,
            passages,
            conflicts,
            stale_citations,
            summary_markdown,
        })
    }

    async fn run_depth_one_extras(
        &self,
        query: &str,
        batches: &mut Vec<RankedBatch>,
        warnings: &mut Vec<String>,
        total_candidates: &mut usize,
    ) {
        if self.config.include_academic {
            match fetch_academic_batch(Arc::clone(&self.fetcher), query, self.config.hits_per_query)
                .await
            {
                Ok((acad_batch, acad_warnings)) => {
                    *total_candidates += acad_batch.docs.len();
                    if !acad_batch.docs.is_empty() {
                        batches.push(acad_batch);
                    }
                    warnings.extend(acad_warnings);
                }
                Err(err) => warnings.push(format!("academic: {err}")),
            }
        }

        if !self.config.local_roots.is_empty() {
            match fetch_local_batch(&self.config.local_roots, query, self.config.hits_per_query)
                .await
            {
                Ok((local_batch, local_warnings)) => {
                    *total_candidates += local_batch.docs.len();
                    if !local_batch.docs.is_empty() {
                        batches.push(local_batch);
                    }
                    warnings.extend(local_warnings);
                }
                Err(err) => warnings.push(format!("local: {err}")),
            }
        }
    }
}

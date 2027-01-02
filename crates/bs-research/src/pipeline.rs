#![forbid(unsafe_code)]
//! Recursive depth orchestration pipeline for `bs-research`.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use bs_core::traits::{Fetcher, SearchProvider};
use bs_search::MetaSearchEngine;

use crate::bm25::compress_passages_bm25_with_mode;
use crate::cite::{build_citations_with_time_filter, detect_conflicts};
use crate::decompose::{
    decompose_query, expand_queries_from_docs, extract_top_entities_bm25, normalize_query,
};
use crate::render::render_dossier_markdown;
use crate::rerank::{
    RankedBatch, fuse_with_domain_cap, fuse_with_domain_cap_and_diagnostics, rerank_mmr,
};
use crate::router::{RouteDecision, route_query};
use crate::sources::{
    fan_out_web, fetch_academic_batch, fetch_hn_batch_with_range, fetch_local_batch,
    fetch_news_batch_with_range, fetch_polymarket_batch, fetch_reddit_batch,
    fetch_scholarly_extras_batch, fetch_vertical_batches, filter_docs_by_date_range,
    hydrate_outbound_links, hydrate_selected_bodies,
};
use crate::types::{
    AngleQuery, ByoMode, MAX_DEPTH, ResearchAngle, ResearchConfig, ResearchDocument,
    ResearchDossier, ResearchError, ResearchResult,
};
use crate::window::{CivilDate, DateRange, ResearchSource, filter_strictly_before_date};

const MAX_EXPANSION_LINKS_FETCHED: usize = 3;

/// Optional BYO (bring-your-own-key) search and rerank callbacks invoked
/// only after zero-key sources have run, bounded by [`crate::types::ByoResearchPolicy`].
#[async_trait]
pub trait ByoResearchHook: Send + Sync {
    /// Short provider identifier used in warnings and diagnostics.
    fn name(&self) -> &'static str {
        "byo"
    }

    /// Optional fallback/supplemental search callback returning candidate documents.
    async fn search(&self, _query: &str, _limit: usize) -> bs_core::Result<Vec<ResearchDocument>> {
        Ok(Vec::new())
    }

    /// Optional rerank callback reordering fused zero-key (and optional BYO) documents.
    async fn rerank(
        &self,
        _query: &str,
        docs: Vec<ResearchDocument>,
    ) -> bs_core::Result<Vec<ResearchDocument>> {
        Ok(docs)
    }
}

/// Deterministic zero-LLM deep research orchestrator.
pub struct ResearchEngine {
    fetcher: Arc<dyn Fetcher>,
    search_provider: Arc<dyn SearchProvider>,
    byo_hook: Option<Arc<dyn ByoResearchHook>>,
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
            byo_hook: None,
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
            byo_hook: None,
            config,
        }
    }

    /// Attaches an optional zero-key-first [`ByoResearchHook`] governed by `config.byo_policy`.
    #[must_use]
    pub fn with_byo_hook(mut self, hook: Arc<dyn ByoResearchHook>) -> Self {
        self.byo_hook = Some(hook);
        self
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
        let active_range = self.config.time_filter.resolve(CivilDate::today_utc())?;
        let target_cutoff = self
            .config
            .target_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                CivilDate::parse_ymd(s).ok_or_else(|| {
                    ResearchError::InvalidFilter(format!(
                        "invalid 'target_date' '{s}' (expected YYYY-MM-DD)"
                    ))
                })
            })
            .transpose()?;
        let time_filter_active = active_range.is_some() || target_cutoff.is_some();
        let route = route_query(&normalized);
        let routed_sources = if self.config.sources.is_some() {
            None
        } else {
            let mut list = route.sources.clone();
            if !self.config.include_academic {
                list.retain(|s| *s != ResearchSource::Arxiv);
            }
            Some(list)
        };
        let effective_sources = self.config.sources.as_deref().or(routed_sources.as_deref());
        let run_web = source_enabled_in(
            effective_sources,
            ResearchSource::Web,
            self.config.include_academic,
        );
        let target_depth = self.config.depth.clamp(1, MAX_DEPTH);
        let effective_fetch_pages = self.config.fetch_pages || target_depth >= 2;
        let max_steps = self.config.max_steps.max(1);
        let mut steps_used = 0usize;
        let mut depth_reached = 1u8;

        let mut all_angles: Vec<AngleQuery> = Vec::new();
        let mut seen_queries: HashSet<String> = HashSet::new();
        let mut batches: Vec<RankedBatch> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut total_candidates = 0usize;

        if self.config.offline {
            warnings.push(
                "offline mode active: skipped network fetches (CAG/CRAG local-only)".to_string(),
            );
        }
        if let Some(ref r) = active_range {
            warnings.push(format!("time_filter active: {}", r.label));
        }
        if let Some(cutoff) = target_cutoff {
            warnings.push(format!(
                "target_date cutoff active: published_at < {cutoff}"
            ));
        }

        let initial_angles = decompose_query(&normalized, self.config.reference_year);
        let mut pending: Vec<AngleQuery> = initial_angles.into_iter().take(max_steps).collect();
        for a in &pending {
            seen_queries.insert(a.query.to_lowercase());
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

            if run_web && !self.config.offline {
                let (web_batches, web_warnings, web_count) = fan_out_web(
                    Arc::clone(&self.search_provider),
                    &round_queries,
                    self.config.hits_per_query,
                )
                .await;
                total_candidates += web_count;
                batches.extend(web_batches);
                warnings.extend(web_warnings);
            }

            if depth == 1 {
                let auto_route = self.config.sources.is_none().then_some(&route);
                self.run_depth_one_extras(
                    &normalized,
                    active_range.as_ref(),
                    effective_sources,
                    auto_route,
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
                if effective_fetch_pages && !self.config.offline {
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
                    seen_queries.insert(a.query.to_lowercase());
                }
            }
        }

        let mut byo_calls_used = 0usize;
        let cache_hits = 0usize;
        let zero_key_candidates = batches.iter().map(|b| b.docs.len()).sum::<usize>();
        let should_invoke_byo = match self.config.byo_policy.mode {
            ByoMode::Off => false,
            ByoMode::Fallback => zero_key_candidates < self.config.byo_policy.min_zero_key_docs,
            ByoMode::Always => true,
        };

        if !self.config.offline
            && should_invoke_byo
            && let Some(ref hook) = self.byo_hook
            && byo_calls_used < self.config.byo_policy.max_calls
        {
            byo_calls_used += 1;
            match hook.search(&normalized, self.config.hits_per_query).await {
                Ok(byo_docs) if !byo_docs.is_empty() => {
                    total_candidates += byo_docs.len();
                    batches.push(RankedBatch {
                        weight: 1.0,
                        docs: byo_docs,
                    });
                }
                Ok(_) => {}
                Err(err) => warnings.push(format!("byo({}) search: {err}", hook.name())),
            }
        }

        if let Some(ref range) = active_range {
            filter_batches_by_date_range(&mut batches, range);
        }
        if let Some(cutoff) = target_cutoff {
            for batch in &mut batches {
                let docs = std::mem::take(&mut batch.docs);
                batch.docs = filter_strictly_before_date(docs, cutoff);
            }
        }

        let (fused_selected, rrf_diags) = fuse_with_domain_cap_and_diagnostics(
            &batches,
            self.config.rrf_k,
            self.config.per_domain,
            self.config.max_sources,
        );
        warnings.extend(rrf_diags);

        let (mut selected, dropped_dups) = rerank_mmr(
            fused_selected,
            self.config.mmr_lambda,
            self.config.dedup_threshold,
            self.config.max_sources,
        );
        if dropped_dups > 0 {
            warnings.push(format!(
                "minhash/mmr dedup: dropped {dropped_dups} near-duplicate sources"
            ));
        }

        if !self.config.offline
            && should_invoke_byo
            && !selected.is_empty()
            && let Some(ref hook) = self.byo_hook
            && byo_calls_used < self.config.byo_policy.max_calls
        {
            byo_calls_used += 1;
            match hook.rerank(&normalized, selected.clone()).await {
                Ok(reranked) if !reranked.is_empty() => {
                    selected = reranked;
                }
                Ok(_) => {}
                Err(err) => warnings.push(format!("byo({}) rerank: {err}", hook.name())),
            }
        }

        let byo_calls_remaining = self
            .config
            .byo_policy
            .max_calls
            .saturating_sub(byo_calls_used);

        if effective_fetch_pages && !self.config.offline && !selected.is_empty() {
            hydrate_selected_bodies(
                Arc::clone(&self.fetcher),
                &mut selected,
                self.config.max_fetch_pages,
                &mut warnings,
            )
            .await;
        }

        let (citations, stale_citations) = build_citations_with_time_filter(
            &selected,
            self.config.reference_year,
            self.config.stale_after_years,
            time_filter_active,
        );
        warnings = dedup_warnings_preserving_order(warnings);
        let (passages, tokens_used) = compress_passages_bm25_with_mode(
            &normalized,
            &selected,
            self.config.budget_tokens,
            self.config.idf_mode,
        );
        let follow_up_queries = extract_top_entities_bm25(&normalized, &selected, 4)
            .into_iter()
            .map(|h| h.query)
            .collect();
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
            elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            citations,
            passages,
            conflicts,
            stale_citations,
            follow_up_queries,
            byo_calls_used,
            byo_calls_remaining,
            cache_hits,
            summary_markdown,
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_depth_one_extras(
        &self,
        query: &str,
        active_range: Option<&DateRange>,
        effective_sources: Option<&[ResearchSource]>,
        auto_route: Option<&RouteDecision>,
        batches: &mut Vec<RankedBatch>,
        warnings: &mut Vec<String>,
        total_candidates: &mut usize,
    ) {
        if !self.config.offline
            && source_enabled_in(
                effective_sources,
                ResearchSource::Arxiv,
                self.config.include_academic,
            )
        {
            let (acad_res, (extra_batches, extra_warnings)) = tokio::join!(
                fetch_academic_batch(Arc::clone(&self.fetcher), query, self.config.hits_per_query),
                fetch_scholarly_extras_batch(
                    Arc::clone(&self.fetcher),
                    query,
                    self.config.hits_per_query,
                ),
            );
            match acad_res {
                Ok((acad_batch, acad_warnings)) => {
                    *total_candidates += acad_batch.docs.len();
                    if !acad_batch.docs.is_empty() {
                        batches.push(acad_batch);
                    }
                    warnings.extend(acad_warnings);
                }
                Err(err) => warnings.push(format!("academic: {err}")),
            }
            for eb in extra_batches {
                *total_candidates += eb.docs.len();
                batches.push(eb);
            }
            warnings.extend(extra_warnings);
        }

        if !self.config.offline
            && let Some(route) = auto_route
        {
            let (vert_batches, vert_warnings) = fetch_vertical_batches(
                Arc::clone(&self.fetcher),
                query,
                route,
                self.config.hits_per_query,
            )
            .await;
            for vb in vert_batches {
                *total_candidates += vb.docs.len();
                batches.push(vb);
            }
            warnings.extend(vert_warnings);
        }

        if !self.config.offline
            && source_enabled_in(
                effective_sources,
                ResearchSource::Hn,
                self.config.include_academic,
            )
        {
            match fetch_hn_batch_with_range(
                Arc::clone(&self.fetcher),
                query,
                self.config.hits_per_query,
                active_range,
            )
            .await
            {
                Ok((hn_batch, hn_warnings)) => {
                    *total_candidates += hn_batch.docs.len();
                    if !hn_batch.docs.is_empty() {
                        batches.push(hn_batch);
                    }
                    warnings.extend(hn_warnings);
                }
                Err(err) => warnings.push(format!("hn: {err}")),
            }
        }

        if !self.config.offline
            && source_enabled_in(
                effective_sources,
                ResearchSource::News,
                self.config.include_academic,
            )
        {
            match fetch_news_batch_with_range(
                Arc::clone(&self.fetcher),
                query,
                self.config.hits_per_query,
                active_range,
            )
            .await
            {
                Ok((news_batch, news_warnings)) => {
                    *total_candidates += news_batch.docs.len();
                    if !news_batch.docs.is_empty() {
                        batches.push(news_batch);
                    }
                    warnings.extend(news_warnings);
                }
                Err(err) => warnings.push(format!("news: {err}")),
            }
        }

        if !self.config.offline
            && source_enabled_in(
                effective_sources,
                ResearchSource::Reddit,
                self.config.include_academic,
            )
        {
            let hint = active_range.map_or("all", DateRange::reddit_time_hint);
            match fetch_reddit_batch(
                Arc::clone(&self.fetcher),
                query,
                self.config.hits_per_query,
                hint,
            )
            .await
            {
                Ok((reddit_batch, reddit_warnings)) => {
                    *total_candidates += reddit_batch.docs.len();
                    if !reddit_batch.docs.is_empty() {
                        batches.push(reddit_batch);
                    }
                    warnings.extend(reddit_warnings);
                }
                Err(err) => warnings.push(format!("reddit: {err}")),
            }
        }

        if !self.config.offline
            && source_enabled_in(
                effective_sources,
                ResearchSource::Polymarket,
                self.config.include_academic,
            )
        {
            match fetch_polymarket_batch(
                Arc::clone(&self.fetcher),
                query,
                self.config.hits_per_query,
            )
            .await
            {
                Ok((pm_batch, pm_warnings)) => {
                    *total_candidates += pm_batch.docs.len();
                    if !pm_batch.docs.is_empty() {
                        batches.push(pm_batch);
                    }
                    warnings.extend(pm_warnings);
                }
                Err(err) => warnings.push(format!("polymarket: {err}")),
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

fn source_enabled_in(
    sources: Option<&[ResearchSource]>,
    source: ResearchSource,
    include_academic: bool,
) -> bool {
    match sources {
        Some(list) => list.contains(&source),
        None => match source {
            ResearchSource::Web => true,
            ResearchSource::Arxiv => include_academic,
            ResearchSource::Hn
            | ResearchSource::Reddit
            | ResearchSource::News
            | ResearchSource::Polymarket => false,
        },
    }
}

fn filter_batches_by_date_range(batches: &mut [RankedBatch], range: &DateRange) {
    for batch in batches.iter_mut() {
        filter_docs_by_date_range(&mut batch.docs, range);
    }
}

fn dedup_warnings_preserving_order(warnings: Vec<String>) -> Vec<String> {
    let mut order: Vec<(String, usize)> = Vec::new();
    let mut idx_map: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for w in warnings {
        if let Some(&idx) = idx_map.get(&w) {
            order[idx].1 += 1;
        } else {
            let idx = order.len();
            idx_map.insert(w.clone(), idx);
            order.push((w, 1));
        }
    }
    order
        .into_iter()
        .map(|(w, count)| {
            if count > 1 {
                format!("{w} (x{count})")
            } else {
                w
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use bs_core::traits::{FetchRequest, FetchResponse, SearchHit, SearchResult};
    use bytes::Bytes;

    use super::*;
    use crate::types::{ByoResearchPolicy, SourceKind};

    struct RecordingFetcher {
        urls: Arc<Mutex<Vec<String>>>,
    }

    #[async_trait]
    impl Fetcher for RecordingFetcher {
        async fn fetch(&self, req: FetchRequest) -> bs_core::Result<FetchResponse> {
            self.urls.lock().expect("urls lock").push(req.url.clone());
            let body = if req.url.contains("services.nvd.nist.gov") {
                r#"{
                    "vulnerabilities": [{
                        "cve": {
                            "id": "CVE-2026-1234",
                            "published": "2026-02-01T00:00:00.000",
                            "descriptions": [{"lang": "en", "value": "Sample vulnerability detail."}]
                        }
                    }]
                }"#
            } else {
                "{}"
            };
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "application/json".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from(body),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    struct EmptySearch;

    #[async_trait]
    impl SearchProvider for EmptySearch {
        fn name(&self) -> &'static str {
            "empty"
        }

        async fn search(&self, query: &str, _limit: usize) -> bs_core::Result<SearchResult> {
            Ok(SearchResult {
                query: query.to_string(),
                hits: vec![SearchHit {
                    title: "Web Hit".to_string(),
                    url: "https://example.org/advisory".to_string(),
                    snippet: "Advisory overview".to_string(),
                    engine: "empty".to_string(),
                    score: 1.0,
                }],
                ..Default::default()
            })
        }
    }

    #[tokio::test]
    async fn explicit_sources_skip_auto_routed_verticals() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher: Arc<dyn Fetcher> = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
        });
        let config = ResearchConfig {
            sources: Some(vec![ResearchSource::Web]),
            include_academic: false,
            fetch_pages: false,
            max_steps: 1,
            ..Default::default()
        };
        let engine = ResearchEngine::with_search_provider(fetcher, Arc::new(EmptySearch), config);
        let dossier = engine
            .research("CVE-2026-1234 vulnerability exploit")
            .await
            .expect("research succeeds");

        let seen = urls.lock().expect("urls lock");
        assert!(
            !seen.iter().any(|u| u.contains("services.nvd.nist.gov")),
            "explicit sources must not trigger auto-routed NVD vertical, saw: {seen:?}"
        );
        assert!(
            !dossier.citations.iter().any(|c| c.engine == "vuln"),
            "explicit sources must not inject auto-routed vuln citations"
        );
    }

    struct CountingByoHook {
        search_calls: Arc<AtomicUsize>,
        rerank_calls: Arc<AtomicUsize>,
    }

    #[async_trait]
    impl ByoResearchHook for CountingByoHook {
        fn name(&self) -> &'static str {
            "mock-byo"
        }

        async fn search(
            &self,
            _query: &str,
            _limit: usize,
        ) -> bs_core::Result<Vec<ResearchDocument>> {
            self.search_calls.fetch_add(1, Ordering::SeqCst);
            Ok(vec![ResearchDocument {
                url: "https://byo.example/doc".to_string(),
                domain: "byo.example".to_string(),
                title: "BYO Fallback Result".to_string(),
                snippet: "Supplemental result from BYO provider.".to_string(),
                body: String::new(),
                source_kind: SourceKind::Web,
                engine: "mock-byo".to_string(),
                published_year: Some(2026),
                published_date: Some("2026-01-10".to_string()),
                rrf_score: 0.5,
                depth: 1,
                origin_angle: ResearchAngle::Overview,
                outbound_links: Vec::new(),
            }])
        }

        async fn rerank(
            &self,
            _query: &str,
            mut docs: Vec<ResearchDocument>,
        ) -> bs_core::Result<Vec<ResearchDocument>> {
            self.rerank_calls.fetch_add(1, Ordering::SeqCst);
            docs.reverse();
            Ok(docs)
        }
    }

    struct ZeroResultSearch;

    #[async_trait]
    impl SearchProvider for ZeroResultSearch {
        fn name(&self) -> &'static str {
            "zero"
        }

        async fn search(&self, query: &str, _limit: usize) -> bs_core::Result<SearchResult> {
            Ok(SearchResult {
                query: query.to_string(),
                hits: Vec::new(),
                ..Default::default()
            })
        }
    }

    #[tokio::test]
    async fn byo_policy_is_zero_key_first_and_respects_mode_and_budget() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher: Arc<dyn Fetcher> = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
        });

        // 1. Off mode never calls BYO even when zero-key returns empty.
        let s_off = Arc::new(AtomicUsize::new(0));
        let r_off = Arc::new(AtomicUsize::new(0));
        let off_engine = ResearchEngine::with_search_provider(
            Arc::clone(&fetcher),
            Arc::new(ZeroResultSearch),
            ResearchConfig {
                sources: Some(vec![ResearchSource::Web]),
                include_academic: false,
                max_steps: 1,
                byo_policy: ByoResearchPolicy {
                    mode: ByoMode::Off,
                    max_calls: 2,
                    min_zero_key_docs: 1,
                },
                ..Default::default()
            },
        )
        .with_byo_hook(Arc::new(CountingByoHook {
            search_calls: Arc::clone(&s_off),
            rerank_calls: Arc::clone(&r_off),
        }));
        let d_off = off_engine.research("zero key test").await.unwrap();
        assert_eq!(s_off.load(Ordering::SeqCst), 0);
        assert_eq!(r_off.load(Ordering::SeqCst), 0);
        assert_eq!(d_off.byo_calls_used, 0);
        assert_eq!(d_off.byo_calls_remaining, 2);

        // 2. Fallback mode invokes BYO when zero-key returns empty, bounded by max_calls.
        let s_fb = Arc::new(AtomicUsize::new(0));
        let r_fb = Arc::new(AtomicUsize::new(0));
        let fb_engine = ResearchEngine::with_search_provider(
            Arc::clone(&fetcher),
            Arc::new(ZeroResultSearch),
            ResearchConfig {
                sources: Some(vec![ResearchSource::Web]),
                include_academic: false,
                max_steps: 1,
                byo_policy: ByoResearchPolicy {
                    mode: ByoMode::Fallback,
                    max_calls: 2,
                    min_zero_key_docs: 1,
                },
                ..Default::default()
            },
        )
        .with_byo_hook(Arc::new(CountingByoHook {
            search_calls: Arc::clone(&s_fb),
            rerank_calls: Arc::clone(&r_fb),
        }));
        let d_fb = fb_engine.research("fallback test").await.unwrap();
        assert_eq!(s_fb.load(Ordering::SeqCst), 1);
        assert_eq!(r_fb.load(Ordering::SeqCst), 1);
        assert_eq!(d_fb.byo_calls_used, 2);
        assert_eq!(d_fb.byo_calls_remaining, 0);
        assert!(d_fb.citations.iter().any(|c| c.engine == "mock-byo"));

        // 3. Always mode invokes BYO even when zero-key succeeds, respecting max_calls=1.
        let s_alw = Arc::new(AtomicUsize::new(0));
        let r_alw = Arc::new(AtomicUsize::new(0));
        let alw_engine = ResearchEngine::with_search_provider(
            fetcher,
            Arc::new(EmptySearch),
            ResearchConfig {
                sources: Some(vec![ResearchSource::Web]),
                include_academic: false,
                max_steps: 1,
                byo_policy: ByoResearchPolicy {
                    mode: ByoMode::Always,
                    max_calls: 1,
                    min_zero_key_docs: 1,
                },
                ..Default::default()
            },
        )
        .with_byo_hook(Arc::new(CountingByoHook {
            search_calls: Arc::clone(&s_alw),
            rerank_calls: Arc::clone(&r_alw),
        }));
        let d_alw = alw_engine.research("always test").await.unwrap();
        assert_eq!(s_alw.load(Ordering::SeqCst), 1);
        assert_eq!(r_alw.load(Ordering::SeqCst), 0);
        assert_eq!(d_alw.byo_calls_used, 1);
        assert_eq!(d_alw.byo_calls_remaining, 0);
        assert_eq!(d_alw.cache_hits, 0);
    }
}

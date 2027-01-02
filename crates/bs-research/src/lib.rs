#![forbid(unsafe_code)]
//! Deterministic, zero-LLM, zero-API-key deep research engine for Beast Search.
//!
//! Pipeline stages:
//! 1. Multi-angle query decomposition (`overview`, `benchmarks`, `critiques`, `papers`, `recency`)
//! 2. Parallel multi-source fan-out (`bs-search`, arXiv/Europe PMC/OpenAlex via `bs-social`, optional `bs-local`)
//! 3. Recursive depth loop (`1..=3`) with entity and outbound-link expansion inside step budgets
//! 4. Domain-diversity Reciprocal Rank Fusion reranking (`per_domain = 2` default cap)
//! 5. In-process Okapi BM25 heading-chunk passage compression within `budget_tokens` (`8,000` default)
//! 6. Numbered `[1]..[N]` inline citation dossier with conflict detection and staleness flags

pub mod bm25;
pub mod cite;
pub mod decompose;
pub mod pipeline;
pub mod render;
pub mod rerank;
pub mod router;
pub mod sources;
pub mod types;
pub mod window;

pub use bm25::{
    Bm25FieldWeights, FIELD_WEIGHT_BODY, FIELD_WEIGHT_HEADING, FIELD_WEIGHT_TITLE,
    FIELD_WEIGHT_URL_SLUG, HierarchicalChunk, block_source_refs, chunk_markdown_by_heading,
    chunk_markdown_with_hierarchy, compress_passages_bm25, compress_passages_bm25_with_mode,
    compute_idf, estimate_hapax_density, estimate_tokens, excerpt_head_middle_tail,
    extract_url_slug_tokens, format_breadcrumb, looks_like_code_query, pack_passages_budget,
    pack_passages_with_excerpt_fallback, resolve_idf_mode,
};
pub use cite::{
    build_citations, build_citations_with_time_filter, detect_conflicts, extract_publication_date,
};
pub use decompose::{
    EntityHopSuggestion, decompose_query, expand_queries_from_docs, extract_outbound_links,
    extract_top_entities_bm25, normalize_query, tokenize_significant,
};
pub use pipeline::{ByoResearchHook, ResearchEngine};
pub use render::render_dossier_markdown;
pub use rerank::{
    HitsScore, MINHASH_PERMUTATIONS, RankedBatch, SHINGLE_WIDTH, compute_hits_scores,
    dedup_comments, derive_domain, exact_jaccard_5shingle, funnel_mix_u64, fuse_with_domain_cap,
    fuse_with_domain_cap_and_diagnostics, minhash_signature, minhash_similarity, normalize_doc_url,
    rerank_mmr, rrf_overlap_diagnostic, select_longest_body_with_comments, shingle_hashes_5,
    total_body_and_comments_len,
};
pub use router::{
    FallbackMeta, FreshnessWindow, MAX_AUTO_CATEGORIES, MAX_ROUTER_QUERY_BYTES, ResearchCategory,
    ResearchIntent, RouteDecision, ScoredCandidate, classify_categories, domain_authority_prior,
    evaluate_confidence_gate, normalize_country_code, parse_freshness, parse_research_category,
    plan_tools_for_categories, recency_decay_multiplier, route_query, route_query_with_options,
    score_with_confidence,
};
pub use types::{
    AngleQuery, ByoMode, ByoResearchPolicy, CitationEntry, Comment, CompressedPassage,
    ConflictFinding, ConflictKind, DEFAULT_BUDGET_TOKENS, DEFAULT_DEDUP_THRESHOLD, DEFAULT_DEPTH,
    DEFAULT_MAX_STEPS, DEFAULT_MMR_LAMBDA, DEFAULT_PER_DOMAIN, DEFAULT_REFERENCE_YEAR,
    DEFAULT_RRF_K, DEFAULT_STALE_AFTER_YEARS, IdfMode, MAX_DEPTH, ResearchAngle, ResearchConfig,
    ResearchDocument, ResearchDossier, ResearchError, ResearchResult, ResearchRunMetrics,
    SourceKind,
};
pub use window::{
    CivilDate, DEFAULT_RESEARCH_SOURCES, DateMatch, DateRange, DurationSpec, DurationUnit,
    ResearchSource, TimeFilter, filter_strictly_before_date, is_strictly_before_iso_date,
};

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use bs_core::traits::{
        FetchRequest, FetchResponse, Fetcher, SearchHit, SearchProvider, SearchResult,
    };
    use bytes::Bytes;

    use super::*;

    struct MockFetcher;

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn fetch(&self, req: FetchRequest) -> bs_core::Result<FetchResponse> {
            let body = if req.url.contains("arxiv.org") {
                r#"<feed><entry><id>http://arxiv.org/abs/2501.00001</id><title>Rust Async Study</title><summary>Gateway latency measured 12ms under load in 2025.</summary><published>2025-01-15T00:00:00Z</published><author><name>Ada Lovelace</name></author></entry></feed>"#.to_string()
            } else if req.url.contains("openalex.org") {
                r#"{"results":[]}"#.to_string()
            } else if req.url.contains("europepmc") {
                r#"{"resultList":{"result":[]}}"#.to_string()
            } else {
                "<html><title>Mock</title><body><p>Empty</p></body></html>".to_string()
            };
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/plain".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from(body),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    struct MockSearch {
        seen_queries: Arc<Mutex<Vec<String>>>,
    }

    #[async_trait]
    impl SearchProvider for MockSearch {
        fn name(&self) -> &'static str {
            "mock"
        }

        async fn search(&self, query: &str, _limit: usize) -> bs_core::Result<SearchResult> {
            self.seen_queries
                .lock()
                .expect("lock")
                .push(query.to_string());
            let hits = vec![
                SearchHit {
                    title: "Gateway Bench 2026".to_string(),
                    url: "https://bench.example/a".to_string(),
                    snippet: "Gateway p99 latency measured 48ms under load for enterprise clusters in 2026.".to_string(),
                    engine: "mock".to_string(),
                    score: 0.9,
                },
                SearchHit {
                    title: "Same Domain 2".to_string(),
                    url: "https://bench.example/b".to_string(),
                    snippet: "Secondary Wasmtime benchmark report with throughput metrics.".to_string(),
                    engine: "mock".to_string(),
                    score: 0.8,
                },
                SearchHit {
                    title: "Same Domain 3 (capped)".to_string(),
                    url: "https://bench.example/c".to_string(),
                    snippet: "Third hit from bench.example should be capped.".to_string(),
                    engine: "mock".to_string(),
                    score: 0.7,
                },
                SearchHit {
                    title: "Legacy 2021 Note".to_string(),
                    url: "https://archive.example/2021-note".to_string(),
                    snippet: "Gateway p99 latency measured 12ms under load in 2021.".to_string(),
                    engine: "mock".to_string(),
                    score: 0.6,
                },
            ];
            Ok(SearchResult {
                query: query.to_string(),
                hits,
                ..Default::default()
            })
        }
    }

    #[tokio::test]
    async fn full_pipeline_decomposes_caps_domains_compresses_and_cites() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let config = ResearchConfig {
            depth: 2,
            per_domain: 2,
            budget_tokens: 400,
            max_steps: 7,
            include_academic: true,
            reference_year: 2026,
            stale_after_years: 2,
            ..Default::default()
        };
        let engine = ResearchEngine::with_search_provider(
            Arc::new(MockFetcher),
            Arc::new(MockSearch {
                seen_queries: Arc::clone(&seen),
            }),
            config,
        );

        let dossier = engine
            .research("gateway latency benchmark")
            .await
            .expect("dossier");

        assert_eq!(dossier.depth_reached, 2);
        assert!(dossier.angles.len() >= 5);
        assert!(dossier.angles.len() <= 7);
        assert!(dossier.tokens_used <= 400);
        assert!(
            dossier
                .citations
                .iter()
                .filter(|c| c.domain == "bench.example")
                .count()
                <= 2
        );
        assert!(dossier.citations.iter().any(|c| c.engine == "arxiv"));
        assert!(!dossier.stale_citations.is_empty());
        assert!(!dossier.conflicts.is_empty());
        assert!(dossier.summary_markdown.contains("## Key Findings"));
        assert!(dossier.summary_markdown.contains("## Sources"));
    }

    #[tokio::test]
    async fn offline_mode_skips_network_providers_and_emits_warning() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let config = ResearchConfig {
            offline: true,
            include_academic: true,
            budget_tokens: 200,
            ..Default::default()
        };
        let engine = ResearchEngine::with_search_provider(
            Arc::new(MockFetcher),
            Arc::new(MockSearch {
                seen_queries: Arc::clone(&seen),
            }),
            config,
        );

        let dossier = engine
            .research("offline cag crag test")
            .await
            .expect("dossier");
        assert!(seen.lock().expect("lock").is_empty());
        assert_eq!(dossier.selected_sources, 0);
        assert!(dossier.warnings.iter().any(|w| w.contains("offline mode")));
    }
}

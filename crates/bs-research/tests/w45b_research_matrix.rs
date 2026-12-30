#![forbid(unsafe_code)]
//! Deterministic offline test matrix for `bs-research` public contracts.
//!
//! Covers BM25F field weights & IDF modes, Markdown heading chunking & breadcrumbs,
//! `pack_passages_budget` & 40/30/30 excerpt fallback, `block_source_refs`,
//! publication date extraction, conflict & staleness detection, strict
//! `published_at < target_date` filtering, `decompose_query` & entity extraction,
//! `funnel_mix_u64` / MinHash / Shingle / RRF diversity, and offline `ResearchEngine`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use bs_core::traits::{
    FetchRequest, FetchResponse, Fetcher, SearchHit, SearchProvider, SearchResult,
};
use bs_research::bm25::HAPAX_QLOG_THRESHOLD;
use bs_research::{
    Bm25FieldWeights, CivilDate, CompressedPassage, FIELD_WEIGHT_BODY, FIELD_WEIGHT_HEADING,
    FIELD_WEIGHT_TITLE, FIELD_WEIGHT_URL_SLUG, IdfMode, MINHASH_PERMUTATIONS, RankedBatch,
    ResearchAngle, ResearchConfig, ResearchDocument, ResearchEngine, SHINGLE_WIDTH, SourceKind,
    block_source_refs, build_citations, build_citations_with_time_filter,
    chunk_markdown_by_heading, chunk_markdown_with_hierarchy, compress_passages_bm25,
    compress_passages_bm25_with_mode, compute_idf, decompose_query, derive_domain,
    detect_conflicts, estimate_hapax_density, estimate_tokens, exact_jaccard_5shingle,
    excerpt_head_middle_tail, extract_outbound_links, extract_publication_date,
    extract_url_slug_tokens, filter_strictly_before_date, format_breadcrumb, funnel_mix_u64,
    fuse_with_domain_cap, is_strictly_before_iso_date, looks_like_code_query, minhash_signature,
    minhash_similarity, normalize_doc_url, normalize_query, pack_passages_budget,
    pack_passages_with_excerpt_fallback, resolve_idf_mode, rrf_overlap_diagnostic,
    shingle_hashes_5, tokenize_significant,
};
use bytes::Bytes;

fn doc(
    url: &str,
    title: &str,
    snippet: &str,
    body: &str,
    published_date: Option<&str>,
    published_year: Option<u16>,
) -> ResearchDocument {
    ResearchDocument {
        url: url.to_string(),
        domain: derive_domain(url, SourceKind::Web),
        title: title.to_string(),
        snippet: snippet.to_string(),
        body: body.to_string(),
        source_kind: SourceKind::Web,
        engine: "mock".to_string(),
        published_year,
        published_date: published_date.map(str::to_string),
        rrf_score: 0.05,
        depth: 1,
        origin_angle: ResearchAngle::Overview,
        outbound_links: Vec::new(),
    }
}

fn passage(cit: usize, text: &str, bm25_score: f64, token_estimate: usize) -> CompressedPassage {
    CompressedPassage {
        citation_index: cit,
        source_url: format!("https://s{cit}.example/page"),
        domain: format!("s{cit}.example"),
        heading: None,
        heading_path: Vec::new(),
        breadcrumb: None,
        text: text.to_string(),
        bm25_score,
        token_estimate,
        source_kind: SourceKind::Web,
    }
}

struct CountingFetcher {
    calls: Arc<Mutex<usize>>,
}

#[async_trait]
impl Fetcher for CountingFetcher {
    async fn fetch(&self, req: FetchRequest) -> bs_core::Result<FetchResponse> {
        *self.calls.lock().expect("lock") += 1;
        Ok(FetchResponse {
            url: req.url,
            status: 200,
            content_type: "text/plain".to_string(),
            charset: Some("utf-8".to_string()),
            headers: Vec::new(),
            body: Bytes::from_static(b"unexpected"),
            title: None,
            text: None,
            elapsed_ms: 1,
        })
    }
}

struct CountingSearch {
    calls: Arc<Mutex<usize>>,
}

#[async_trait]
impl SearchProvider for CountingSearch {
    fn name(&self) -> &'static str {
        "counting"
    }

    async fn search(&self, query: &str, _limit: usize) -> bs_core::Result<SearchResult> {
        *self.calls.lock().expect("lock") += 1;
        Ok(SearchResult {
            query: query.to_string(),
            hits: vec![SearchHit {
                title: "Hit".to_string(),
                url: "https://hit.example".to_string(),
                snippet: "s".to_string(),
                engine: "counting".to_string(),
                score: 1.0,
            }],
            ..Default::default()
        })
    }
}

// ---------------------------------------------------------------------------
// 1. BM25F weights, token estimation, IDF modes
// ---------------------------------------------------------------------------

#[test]
fn bm25_default_field_weights_match_constants() {
    let w = Bm25FieldWeights::default();
    assert_eq!(w.title, FIELD_WEIGHT_TITLE);
    assert_eq!(w.heading, FIELD_WEIGHT_HEADING);
    assert_eq!(w.url_slug, FIELD_WEIGHT_URL_SLUG);
    assert_eq!(w.body, FIELD_WEIGHT_BODY);
    assert!(w.title > w.heading && w.heading > w.url_slug && w.url_slug > w.body);
}

#[test]
fn bm25_entity_graph_preset_boosts_title_and_heading() {
    let def = Bm25FieldWeights::default();
    let eg = Bm25FieldWeights::entity_graph();
    assert!(eg.title > def.title);
    assert!(eg.heading > def.heading);
    assert_eq!(eg.url_slug, def.url_slug);
    assert_eq!(eg.body, def.body);
}

#[test]
fn estimate_tokens_handles_empty_and_ceiling_division() {
    assert_eq!(estimate_tokens(""), 0);
    assert_eq!(estimate_tokens("a"), 1);
    assert_eq!(estimate_tokens("abcd"), 1);
    assert_eq!(estimate_tokens("abcde"), 2);
}

#[test]
fn estimate_hapax_density_handles_empty_and_all_hapax() {
    assert_eq!(estimate_hapax_density(&HashMap::new()), 0.0);
    let mut df = HashMap::new();
    df.insert("foo".to_string(), 1);
    df.insert("bar".to_string(), 1);
    assert!((estimate_hapax_density(&df) - 1.0).abs() < 1e-12);
    df.insert("baz".to_string(), 3);
    assert!((estimate_hapax_density(&df) - (2.0 / 3.0)).abs() < 1e-12);
}

#[test]
fn looks_like_code_query_detects_identifiers_and_rejects_prose() {
    assert!(looks_like_code_query("std::sync::Arc"));
    assert!(looks_like_code_query("parse_json_value"));
    assert!(looks_like_code_query("ErrorEnvelope"));
    assert!(!looks_like_code_query("best database for analytics"));
}

#[test]
fn resolve_idf_mode_honors_explicit_and_adaptive_rules() {
    assert_eq!(
        resolve_idf_mode(IdfMode::Standard, "std::sync::Arc", 1.0),
        IdfMode::Standard
    );
    assert_eq!(
        resolve_idf_mode(IdfMode::QLog, "plain prose", 0.0),
        IdfMode::QLog
    );
    assert_eq!(
        resolve_idf_mode(IdfMode::Adaptive, "std::sync::Arc", 0.1),
        IdfMode::QLog
    );
    assert_eq!(
        resolve_idf_mode(IdfMode::Adaptive, "plain prose", HAPAX_QLOG_THRESHOLD + 0.1),
        IdfMode::QLog
    );
    assert_eq!(
        resolve_idf_mode(IdfMode::Adaptive, "plain prose", 0.2),
        IdfMode::Standard
    );
}

#[test]
fn compute_idf_is_positive_and_monotonic_decreasing_with_df() {
    let rare = compute_idf(100.0, 1.0, IdfMode::Standard, 0.2);
    let common = compute_idf(100.0, 80.0, IdfMode::Standard, 0.2);
    assert!(rare > common);
    assert!(common > 0.0);

    let rare_q = compute_idf(100.0, 1.0, IdfMode::QLog, 0.8);
    let common_q = compute_idf(100.0, 80.0, IdfMode::QLog, 0.8);
    assert!(rare_q > common_q);
    assert!(common_q > 0.0);
}

#[test]
fn extract_url_slug_tokens_splits_separators() {
    let tokens = extract_url_slug_tokens("https://docs.example.org/rust-async/tokio_runtime.html");
    assert!(tokens.contains(&"rust".to_string()));
    assert!(tokens.contains(&"async".to_string()));
    assert!(tokens.contains(&"tokio".to_string()));
    assert!(tokens.contains(&"runtime".to_string()));
}

// ---------------------------------------------------------------------------
// 2. Markdown heading chunking & breadcrumbs
// ---------------------------------------------------------------------------

#[test]
fn format_breadcrumb_handles_title_and_heading_combinations() {
    assert_eq!(format_breadcrumb("", &[]), "");
    assert_eq!(format_breadcrumb("Doc", &[]), "[Doc]");
    assert_eq!(
        format_breadcrumb("", &["H1".to_string(), "H2".to_string()]),
        "[H1 > H2]"
    );
    assert_eq!(
        format_breadcrumb("Doc", &["H1".to_string(), "H2".to_string()]),
        "[Doc | H1 > H2]"
    );
}

#[test]
fn chunk_markdown_by_heading_splits_sections_and_tracks_headings() {
    let md = "# Intro\nFirst paragraph.\n\n## Details\nSecond paragraph.\n";
    let chunks = chunk_markdown_by_heading(md, 500);
    assert_eq!(chunks.len(), 2);
    assert_eq!(chunks[0].0.as_deref(), Some("Intro"));
    assert!(chunks[0].1.contains("First paragraph"));
    assert_eq!(chunks[1].0.as_deref(), Some("Details"));
    assert!(chunks[1].1.contains("Second paragraph"));
}

#[test]
fn chunk_markdown_by_heading_ignores_headings_inside_code_fences() {
    let md = "# Real\n```bash\n# not a heading\necho hi\n```\nAfter fence.\n";
    let chunks = chunk_markdown_by_heading(md, 500);
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].0.as_deref(), Some("Real"));
    assert!(chunks[0].1.contains("# not a heading"));
}

#[test]
fn chunk_markdown_with_hierarchy_builds_h1_h2_h3_breadcrumbs() {
    let md = "# Top\nAlpha.\n## Mid\nBeta.\n### Leaf\nGamma.\n## Sibling\nDelta.\n";
    let chunks = chunk_markdown_with_hierarchy("Guide", md, 500);
    let leaf = chunks
        .iter()
        .find(|c| c.heading.as_deref() == Some("Leaf"))
        .expect("leaf chunk");
    assert_eq!(leaf.heading_path, vec!["Top", "Mid", "Leaf"]);
    assert_eq!(leaf.breadcrumb, "[Guide | Top > Mid > Leaf]");
    assert!(leaf.prefixed_text.starts_with("[Guide | Top > Mid > Leaf]"));

    let sibling = chunks
        .iter()
        .find(|c| c.heading.as_deref() == Some("Sibling"))
        .expect("sibling chunk");
    assert_eq!(sibling.heading_path, vec!["Top", "Sibling"]);
}

#[test]
fn chunk_markdown_by_heading_empty_text_returns_empty() {
    assert!(chunk_markdown_by_heading("   \n\n  ", 500).is_empty());
}

// ---------------------------------------------------------------------------
// 3. BM25 compression, packing, 40/30/30 excerpt fallback, block_source_refs
// ---------------------------------------------------------------------------

#[test]
fn compress_passages_bm25_respects_budget_and_ranks_title_match_higher() {
    let docs = vec![
        doc(
            "https://a.example/other",
            "Unrelated Guide",
            "General networking notes.",
            "General networking notes without target term.",
            None,
            None,
        ),
        doc(
            "https://b.example/wasm",
            "Wasmtime Runtime Benchmark",
            "Wasmtime execution metrics.",
            "Wasmtime execution metrics measured carefully.",
            None,
            None,
        ),
    ];
    let (passages, used) = compress_passages_bm25("wasmtime runtime", &docs, 200);
    assert!(!passages.is_empty());
    assert!(used <= 200);
    assert_eq!(passages[0].domain, "b.example");
}

#[test]
fn compress_passages_bm25_with_mode_empty_docs_returns_empty() {
    let (passages, used) = compress_passages_bm25_with_mode("rust", &[], 500, IdfMode::QLog);
    assert!(passages.is_empty());
    assert_eq!(used, 0);
}

#[test]
fn excerpt_head_middle_tail_short_text_returned_verbatim() {
    let text = "Short sample paragraph.";
    assert_eq!(excerpt_head_middle_tail(text, 200), text);
}

#[test]
fn excerpt_head_middle_tail_long_text_preserves_head_middle_tail_and_cap() {
    let text = format!(
        "{} {} {}",
        "HEAD_MARKER ".repeat(30),
        "MIDDLE_MARKER ".repeat(30),
        "TAIL_MARKER ".repeat(30)
    );
    let excerpt = excerpt_head_middle_tail(&text, 200);
    assert!(excerpt.chars().count() <= 200);
    assert!(excerpt.contains("HEAD_MARKER"));
    assert!(excerpt.contains("TAIL_MARKER"));
}

#[test]
fn pack_passages_budget_zero_or_empty_returns_empty() {
    assert!(pack_passages_budget(&[], 100).0.is_empty());
    let p = vec![passage(1, "hello world", 1.0, 5)];
    let (out, used) = pack_passages_budget(&p, 0);
    assert!(out.is_empty());
    assert_eq!(used, 0);
}

#[test]
fn pack_passages_budget_pass1_prefers_distinct_citations_before_second_from_same() {
    let ps = vec![
        passage(1, "doc1 top", 10.0, 40),
        passage(1, "doc1 second", 9.0, 40),
        passage(2, "doc2 top", 5.0, 40),
    ];
    let (packed, used) = pack_passages_budget(&ps, 80);
    assert_eq!(packed.len(), 2);
    assert_eq!(used, 80);
    let refs = block_source_refs(&packed);
    assert_eq!(refs, vec![1, 2]);
}

#[test]
fn pack_passages_budget_pass2_fills_remaining_budget() {
    let ps = vec![
        passage(1, "doc1 top", 10.0, 30),
        passage(1, "doc1 second", 9.0, 30),
        passage(2, "doc2 top", 5.0, 30),
    ];
    let (packed, used) = pack_passages_budget(&ps, 100);
    assert_eq!(packed.len(), 3);
    assert_eq!(used, 90);
}

#[test]
fn pack_passages_with_excerpt_fallback_slices_oversized_top_passage() {
    let long_text = "word ".repeat(300);
    let ps = vec![passage(1, &long_text, 5.0, 500)];
    let (packed, used) = pack_passages_with_excerpt_fallback(&ps, 50, 200);
    assert_eq!(packed.len(), 1);
    assert!(used <= 50);
    assert!(packed[0].text.len() < long_text.len());
}

#[test]
fn pack_passages_with_excerpt_fallback_zero_excerpt_chars_returns_empty() {
    let ps = vec![passage(1, &"x".repeat(500), 5.0, 200)];
    let (packed, used) = pack_passages_with_excerpt_fallback(&ps, 50, 0);
    assert!(packed.is_empty());
    assert_eq!(used, 0);
}

#[test]
fn block_source_refs_sorts_and_deduplicates() {
    let ps = vec![
        passage(3, "a", 1.0, 1),
        passage(1, "b", 1.0, 1),
        passage(3, "c", 1.0, 1),
        passage(2, "d", 1.0, 1),
    ];
    assert_eq!(block_source_refs(&ps), vec![1, 2, 3]);
    assert!(block_source_refs(&[]).is_empty());
}

// ---------------------------------------------------------------------------
// 4. Publication dates, citations, staleness & conflicts
// ---------------------------------------------------------------------------

#[test]
fn extract_publication_date_prefers_iso_date_over_bare_year() {
    let (yr, s) = extract_publication_date("Published 2024 on 2025-03-14 update");
    assert_eq!(yr, Some(2025));
    assert_eq!(s.as_deref(), Some("2025-03-14"));
}

#[test]
fn extract_publication_date_falls_back_to_year() {
    let (yr, s) = extract_publication_date("Annual benchmark report 2023 edition");
    assert_eq!(yr, Some(2023));
    assert_eq!(s.as_deref(), Some("2023"));
}

#[test]
fn extract_publication_date_returns_none_when_absent() {
    assert_eq!(extract_publication_date("No dates here."), (None, None));
}

#[test]
fn build_citations_flags_stale_entries_before_cutoff() {
    let docs = vec![
        doc(
            "https://old.example",
            "Old 2021",
            "s",
            "",
            Some("2021-06-01"),
            Some(2021),
        ),
        doc(
            "https://new.example",
            "New 2025",
            "s",
            "",
            Some("2025-06-01"),
            Some(2025),
        ),
    ];
    let (citations, stale) = build_citations(&docs, 2026, 2);
    assert_eq!(stale, vec![1]);
    assert!(citations[0].stale);
    assert!(!citations[1].stale);
    assert!(!citations[0].undated);
}

#[test]
fn build_citations_with_time_filter_tags_undated_sources() {
    let docs = vec![doc(
        "https://undated.example",
        "No Date",
        "snip",
        "",
        None,
        None,
    )];
    let (citations, stale) = build_citations_with_time_filter(&docs, 2026, 2, true);
    assert!(stale.is_empty());
    assert!(citations[0].undated);
}

#[test]
fn detect_conflicts_identifies_disagreeing_numeric_metrics() {
    let ps = vec![
        passage(1, "Gateway latency measured 12ms under load.", 2.0, 10),
        passage(2, "Gateway latency measured 48ms under load.", 2.0, 10),
    ];
    let conflicts = detect_conflicts(&ps);
    assert!(!conflicts.is_empty());
}

#[test]
fn detect_conflicts_empty_for_single_source() {
    let ps = vec![passage(
        1,
        "Gateway latency measured 12ms under load.",
        2.0,
        10,
    )];
    assert!(detect_conflicts(&ps).is_empty());
}

// ---------------------------------------------------------------------------
// 5. Strict published_at < target_date filtering
// ---------------------------------------------------------------------------

#[test]
fn is_strictly_before_iso_date_strict_less_than() {
    let target = CivilDate::parse_ymd("2025-06-15").expect("valid date");
    assert!(is_strictly_before_iso_date(Some("2025-06-14"), target));
    assert!(is_strictly_before_iso_date(
        Some("2025-06-14T23:59:59Z"),
        target
    ));
    assert!(!is_strictly_before_iso_date(Some("2025-06-15"), target));
    assert!(!is_strictly_before_iso_date(Some("2025-06-16"), target));
}

#[test]
fn is_strictly_before_iso_date_rejects_none_and_malformed() {
    let target = CivilDate::parse_ymd("2025-06-15").expect("valid date");
    assert!(!is_strictly_before_iso_date(None, target));
    assert!(!is_strictly_before_iso_date(Some(""), target));
    assert!(!is_strictly_before_iso_date(Some("2024"), target));
    assert!(!is_strictly_before_iso_date(Some("June 1, 2024"), target));
}

#[test]
fn filter_strictly_before_date_retains_only_older_dated_docs() {
    let target = CivilDate::parse_ymd("2025-01-01").expect("valid date");
    let docs = vec![
        doc(
            "https://a.example",
            "Before",
            "s",
            "",
            Some("2024-12-31"),
            Some(2024),
        ),
        doc(
            "https://b.example",
            "Equal",
            "s",
            "",
            Some("2025-01-01"),
            Some(2025),
        ),
        doc(
            "https://c.example",
            "After",
            "s",
            "",
            Some("2025-02-01"),
            Some(2025),
        ),
        doc("https://d.example", "Undated", "s", "", None, None),
    ];
    let kept = filter_strictly_before_date(docs, target);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].title, "Before");
}

// ---------------------------------------------------------------------------
// 6. Query decomposition, normalization & outbound links
// ---------------------------------------------------------------------------

#[test]
fn decompose_query_emits_five_canonical_angles() {
    let angles = decompose_query("rust async runtime", 2026);
    assert_eq!(angles.len(), 5);
    let kinds: Vec<_> = angles.iter().map(|a| a.angle).collect();
    assert!(kinds.contains(&ResearchAngle::Overview));
    assert!(kinds.contains(&ResearchAngle::Benchmarks));
    assert!(kinds.contains(&ResearchAngle::Critiques));
    assert!(kinds.contains(&ResearchAngle::Papers));
    assert!(kinds.contains(&ResearchAngle::Recency));
    assert!(angles.iter().all(|a| a.depth == 1));
    assert!(
        angles
            .iter()
            .find(|a| a.angle == ResearchAngle::Recency)
            .unwrap()
            .query
            .contains("2026")
    );
}

#[test]
fn normalize_query_collapses_whitespace() {
    assert_eq!(
        normalize_query("  rust   async\t\nruntime  "),
        "rust async runtime"
    );
}

#[test]
fn tokenize_significant_drops_stop_words_and_short_tokens() {
    let tokens = tokenize_significant("The quick brown fox jumps over rust");
    assert!(tokens.contains(&"quick".to_string()));
    assert!(tokens.contains(&"rust".to_string()));
    assert!(!tokens.contains(&"the".to_string()));
}

#[test]
fn extract_outbound_links_respects_max_links_and_dedups() {
    let text = "See https://a.example/one and https://a.example/one and https://b.example/two and https://c.example/three.";
    let links = extract_outbound_links(text, 2);
    assert_eq!(links.len(), 2);
    assert!(links[0].contains("a.example"));
    assert!(links[1].contains("b.example"));
}

#[test]
fn extract_outbound_links_zero_max_returns_empty() {
    assert!(extract_outbound_links("https://a.example", 0).is_empty());
}

// ---------------------------------------------------------------------------
// 7. Rerank primitives: funnel_mix_u64, shingles, MinHash, domain cap
// ---------------------------------------------------------------------------

#[test]
fn funnel_mix_u64_is_deterministic_and_sensitive_to_inputs() {
    let a = funnel_mix_u64(1, 0, 13);
    let b = funnel_mix_u64(1, 0, 13);
    let c = funnel_mix_u64(1, 1 << 60, 13);
    let d = funnel_mix_u64(2, 0, 13);
    let e = funnel_mix_u64(1, 0, 17);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_ne!(a, d);
    assert_ne!(a, e);
}

#[test]
fn funnel_mix_u64_handles_boundary_values() {
    // Symmetric inputs (all 0s or all 1s) cancel under `funnel_shl ^ funnel_shr`.
    assert_eq!(funnel_mix_u64(0, 0, 0), 0);
    assert_eq!(funnel_mix_u64(u64::MAX, u64::MAX, 31), 0);
    assert_ne!(funnel_mix_u64(u64::MAX, 0, 31), 0);
}

#[test]
fn shingle_hashes_5_and_exact_jaccard_behave_properly() {
    assert_eq!(SHINGLE_WIDTH, 5);
    let a = "the quick brown fox jumps over the lazy dog";
    let b = "the quick brown fox jumps over the lazy dog";
    let c = "completely different words about quantum mechanics today";
    assert!(!shingle_hashes_5(a).is_empty());
    assert!((exact_jaccard_5shingle(a, b) - 1.0).abs() < 1e-12);
    assert!(exact_jaccard_5shingle(a, c) < 0.2);
}

#[test]
fn minhash_signature_identical_texts_have_unit_similarity() {
    let text = "deterministic minhash similarity verification across five word shingles";
    let s1 = minhash_signature(text);
    let s2 = minhash_signature(text);
    assert_eq!(s1.len(), MINHASH_PERMUTATIONS);
    assert!((minhash_similarity(&s1, &s2) - 1.0).abs() < 1e-12);
}

#[test]
fn normalize_doc_url_and_derive_domain_handle_local_and_web() {
    assert_eq!(
        normalize_doc_url("https://www.example.com/a?utm_source=x", SourceKind::Web),
        "https://www.example.com/a"
    );
    assert_eq!(
        derive_domain("https://www.Example.org/p", SourceKind::Web),
        "example.org"
    );
    assert_eq!(
        derive_domain("file:///tmp/readme.md", SourceKind::Local),
        "local"
    );
}

#[test]
fn fuse_with_domain_cap_enforces_per_domain_limit() {
    let batches = vec![RankedBatch {
        weight: 1.0,
        docs: vec![
            doc("https://dup.example/1", "1", "s", "", None, None),
            doc("https://dup.example/2", "2", "s", "", None, None),
            doc("https://dup.example/3", "3", "s", "", None, None),
            doc("https://other.example/1", "4", "s", "", None, None),
        ],
    }];
    let fused = fuse_with_domain_cap(&batches, 60.0, 2, 10);
    let dup_count = fused.iter().filter(|d| d.domain == "dup.example").count();
    assert_eq!(dup_count, 2);
    assert_eq!(fused.len(), 3);
}

#[test]
fn rrf_overlap_diagnostic_reports_disjoint_and_silent_on_overlap() {
    let disjoint = vec![
        RankedBatch {
            weight: 1.0,
            docs: vec![doc("https://a.example/1", "A", "s", "", None, None)],
        },
        RankedBatch {
            weight: 1.0,
            docs: vec![doc("https://b.example/1", "B", "s", "", None, None)],
        },
    ];
    assert!(rrf_overlap_diagnostic(&disjoint, 60.0).is_some());

    let overlapping = vec![
        RankedBatch {
            weight: 1.0,
            docs: vec![doc("https://shared.example/1", "A", "s", "", None, None)],
        },
        RankedBatch {
            weight: 1.0,
            docs: vec![doc("https://shared.example/1", "A", "s", "", None, None)],
        },
    ];
    assert!(rrf_overlap_diagnostic(&overlapping, 60.0).is_none());
}

// ---------------------------------------------------------------------------
// 8. CAG / CRAG --offline ResearchEngine behavior
// ---------------------------------------------------------------------------

#[tokio::test]
async fn research_engine_offline_skips_all_network_calls_and_warns() {
    let fetch_calls = Arc::new(Mutex::new(0usize));
    let search_calls = Arc::new(Mutex::new(0usize));
    let config = ResearchConfig {
        offline: true,
        include_academic: true,
        depth: 2,
        budget_tokens: 300,
        ..Default::default()
    };
    let engine = ResearchEngine::with_search_provider(
        Arc::new(CountingFetcher {
            calls: Arc::clone(&fetch_calls),
        }),
        Arc::new(CountingSearch {
            calls: Arc::clone(&search_calls),
        }),
        config,
    );
    let dossier = engine
        .research("cag crag offline verification")
        .await
        .expect("offline dossier");
    assert_eq!(*fetch_calls.lock().expect("lock"), 0);
    assert_eq!(*search_calls.lock().expect("lock"), 0);
    assert_eq!(dossier.selected_sources, 0);
    assert!(dossier.warnings.iter().any(|w| w.contains("offline mode")));
}

#[tokio::test]
async fn research_engine_rejects_empty_query() {
    let engine = ResearchEngine::with_search_provider(
        Arc::new(CountingFetcher {
            calls: Arc::new(Mutex::new(0)),
        }),
        Arc::new(CountingSearch {
            calls: Arc::new(Mutex::new(0)),
        }),
        ResearchConfig {
            offline: true,
            ..Default::default()
        },
    );
    assert!(engine.research("   ").await.is_err());
}

#[test]
fn research_angle_labels_and_weights_are_positive_and_distinct() {
    let angles = [
        ResearchAngle::Overview,
        ResearchAngle::Benchmarks,
        ResearchAngle::Critiques,
        ResearchAngle::Papers,
        ResearchAngle::Recency,
        ResearchAngle::Expansion,
    ];
    let mut labels = std::collections::HashSet::new();
    for a in angles {
        assert!(!a.as_str().is_empty());
        assert!(labels.insert(a.as_str()));
        assert!(a.rrf_weight() > 0.0);
    }
}

#[test]
fn source_kind_labels_are_stable() {
    assert_eq!(SourceKind::Web.as_str(), "web");
    assert_eq!(SourceKind::Academic.as_str(), "academic");
    assert_eq!(SourceKind::Local.as_str(), "local");
}

#[test]
fn research_config_defaults_match_constants() {
    let cfg = ResearchConfig::default();
    assert_eq!(cfg.budget_tokens, bs_research::DEFAULT_BUDGET_TOKENS);
    assert_eq!(cfg.per_domain, bs_research::DEFAULT_PER_DOMAIN);
    assert_eq!(cfg.depth, bs_research::DEFAULT_DEPTH);
    assert_eq!(cfg.max_steps, bs_research::DEFAULT_MAX_STEPS);
    assert_eq!(cfg.reference_year, bs_research::DEFAULT_REFERENCE_YEAR);
    assert_eq!(
        cfg.stale_after_years,
        bs_research::DEFAULT_STALE_AFTER_YEARS
    );
}

#[test]
fn compress_passages_bm25_empty_query_returns_empty_or_bounded() {
    let docs = vec![doc(
        "https://a.example",
        "Title",
        "Some snippet body text.",
        "Some snippet body text.",
        None,
        None,
    )];
    let (_, used) = compress_passages_bm25("", &docs, 100);
    assert!(used <= 100);
}

#[test]
fn chunk_markdown_with_hierarchy_enforces_min_200_limit() {
    let body = "a ".repeat(150);
    let chunks = chunk_markdown_with_hierarchy("T", &body, 10);
    assert!(!chunks.is_empty());
}

#[test]
fn build_citations_extracts_date_from_url_when_missing_on_doc() {
    let docs = vec![doc(
        "https://blog.example/2024-05-10/release-notes",
        "Release Notes",
        "Update",
        "",
        None,
        None,
    )];
    let (citations, _) = build_citations(&docs, 2026, 2);
    assert_eq!(citations[0].published_year, Some(2024));
    assert_eq!(citations[0].published_date.as_deref(), Some("2024-05-10"));
}

#[test]
fn civil_date_parse_ymd_accepts_iso_timestamp_and_rejects_invalid_day() {
    let d = CivilDate::parse_ymd("2024-02-29T12:00:00Z").expect("leap day");
    assert_eq!(d.year, 2024);
    assert_eq!(d.month, 2);
    assert_eq!(d.day, 29);
    assert!(CivilDate::parse_ymd("2023-02-29").is_none());
    assert!(CivilDate::parse_ymd("2024-13-01").is_none());
}

#[test]
fn exact_jaccard_5shingle_empty_inputs_return_zero_or_one_safely() {
    let j = exact_jaccard_5shingle("", "");
    assert!(j.is_finite());
    assert_eq!(exact_jaccard_5shingle("short", "other"), 0.0);
}

#[test]
fn minhash_similarity_disjoint_texts_is_low() {
    let a = minhash_signature("alpha beta gamma delta epsilon zeta eta theta");
    let b = minhash_signature("one two three four five six seven eight nine");
    assert!(minhash_similarity(&a, &b) < 0.3);
}

#[test]
fn fuse_with_domain_cap_zero_cap_clamps_to_one() {
    let batches = vec![RankedBatch {
        weight: 1.0,
        docs: vec![
            doc("https://a.example/1", "1", "s", "", None, None),
            doc("https://a.example/2", "2", "s", "", None, None),
        ],
    }];
    let fused = fuse_with_domain_cap(&batches, 60.0, 0, 10);
    assert_eq!(fused.len(), 1);
}

#[test]
fn detect_conflicts_identifies_year_disagreement() {
    let ps = vec![
        passage(
            1,
            "Kubernetes container runtime launched widely in 2014.",
            2.0,
            10,
        ),
        passage(
            2,
            "Kubernetes container runtime launched widely in 2019.",
            2.0,
            10,
        ),
    ];
    let conflicts = detect_conflicts(&ps);
    assert!(!conflicts.is_empty());
}

#[test]
fn tokenize_significant_lowercases_and_strips_punctuation() {
    let tokens = tokenize_significant("Rust's zero-cost abstractions, async/await!");
    assert!(tokens.contains(&"rust".to_string()));
    assert!(tokens.contains(&"abstractions".to_string()));
}

#[test]
fn decompose_query_handles_trimmed_input() {
    let angles = decompose_query("  sqlite fts5  ", 2026);
    assert!(angles.iter().all(|a| a.query.contains("sqlite fts5")));
}

#[test]
fn excerpt_head_middle_tail_zero_max_chars_returns_empty() {
    assert_eq!(excerpt_head_middle_tail("some text here", 0), "");
}

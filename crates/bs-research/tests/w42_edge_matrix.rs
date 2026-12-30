#![forbid(unsafe_code)]
//! W42 Layer 0 edge-case matrix for `bs-research`.

use bs_research::bm25::{
    Bm25FieldWeights, FIELD_WEIGHT_BODY, FIELD_WEIGHT_HEADING, FIELD_WEIGHT_TITLE,
    chunk_markdown_by_heading, compute_idf, estimate_tokens, excerpt_head_middle_tail,
    extract_url_slug_tokens, looks_like_code_query, pack_passages_budget, resolve_idf_mode,
};
use bs_research::cite::extract_publication_date;
use bs_research::decompose::{decompose_query, normalize_query, tokenize_significant};
use bs_research::rerank::{
    derive_domain, exact_jaccard_5shingle, funnel_mix_u64, minhash_signature, minhash_similarity,
    normalize_doc_url,
};
use bs_research::router::{
    ResearchCategory, ResearchIntent, classify_categories, domain_authority_prior,
    evaluate_confidence_gate, normalize_country_code, parse_freshness, parse_research_category,
    recency_decay_multiplier, route_query,
};
use bs_research::types::{CompressedPassage, IdfMode, ResearchAngle, ResearchDocument, SourceKind};
use bs_research::window::{CivilDate, filter_strictly_before_date, is_strictly_before_iso_date};

fn passage(cit: usize, text: &str, score: f64, tokens: usize) -> CompressedPassage {
    CompressedPassage {
        citation_index: cit,
        source_url: format!("https://site{cit}.example/page"),
        domain: format!("site{cit}.example"),
        heading: Some("Section".to_string()),
        heading_path: vec!["Root".to_string()],
        breadcrumb: Some("[Root]".to_string()),
        text: text.to_string(),
        bm25_score: score,
        token_estimate: tokens,
        source_kind: SourceKind::Web,
    }
}

// --- bm25 ---

#[test]
fn bm25_default_field_weights_prioritize_title_over_heading_over_body() {
    let w = Bm25FieldWeights::default();
    assert_eq!(w.title, FIELD_WEIGHT_TITLE);
    assert_eq!(w.heading, FIELD_WEIGHT_HEADING);
    assert_eq!(w.body, FIELD_WEIGHT_BODY);
    assert!(w.title >= w.heading);
    assert!(w.heading >= w.body);
}

#[test]
fn bm25_chunk_markdown_by_heading_splits_sections() {
    let md = "# Intro\nFirst paragraph.\n## Details\nSecond paragraph.\n";
    let chunks = chunk_markdown_by_heading(md, 400);
    assert!(chunks.len() >= 2);
}

#[test]
fn bm25_extract_url_slug_tokens_splits_path_words() {
    let tokens = extract_url_slug_tokens("https://example.com/2026/rust-async-runtime-bench");
    assert!(tokens.iter().any(|t| t == "rust"));
    assert!(tokens.iter().any(|t| t == "async"));
    assert!(tokens.iter().any(|t| t == "runtime"));
}

#[test]
fn bm25_looks_like_code_query_detects_identifiers() {
    assert!(looks_like_code_query("tokio::sync::RwLock"));
    assert!(looks_like_code_query("parse_url_norm"));
    assert!(!looks_like_code_query("best restaurants in tokyo"));
}

#[test]
fn bm25_compute_idf_and_mode_resolution() {
    assert!(
        compute_idf(100.0, 1.0, IdfMode::Standard, 0.5)
            > compute_idf(100.0, 50.0, IdfMode::Standard, 0.5)
    );
    let resolved = resolve_idf_mode(IdfMode::Adaptive, "rust async runtime", 0.5);
    assert!(matches!(
        resolved,
        IdfMode::Standard | IdfMode::QLog | IdfMode::Adaptive
    ));
}

#[test]
fn bm25_pack_passages_budget_zero_returns_empty() {
    let p = vec![passage(1, "hello", 5.0, 10)];
    let (packed, used) = pack_passages_budget(&p, 0);
    assert!(packed.is_empty());
    assert_eq!(used, 0);
}

#[test]
fn bm25_pack_passages_budget_prefers_distinct_citations_first() {
    let p = vec![
        passage(1, "top from 1", 10.0, 20),
        passage(1, "second from 1", 9.0, 20),
        passage(2, "top from 2", 8.0, 20),
    ];
    let (packed, used) = pack_passages_budget(&p, 40);
    assert_eq!(used, 40);
    assert_eq!(packed.len(), 2);
    let cits: Vec<usize> = packed.iter().map(|x| x.citation_index).collect();
    assert!(cits.contains(&1) && cits.contains(&2));
}

#[test]
fn bm25_excerpt_head_middle_tail_respects_budget_and_preserves_ends() {
    let text = format!(
        "HEAD_SENTENCE. {} MIDDLE_SENTENCE. {} TAIL_SENTENCE.",
        "filler ".repeat(80),
        "more ".repeat(80)
    );
    let excerpt = excerpt_head_middle_tail(&text, 60);
    assert!(estimate_tokens(&excerpt) <= 80);
    assert!(excerpt.contains("HEAD_SENTENCE"));
    assert!(excerpt.contains("TAIL_SENTENCE"));
}

// --- window (published_at < target_date) ---

#[test]
fn window_strictly_before_iso_date_boundary() {
    let target = CivilDate::parse_ymd("2025-06-01").unwrap();
    assert!(is_strictly_before_iso_date(Some("2025-05-31"), target));
    assert!(!is_strictly_before_iso_date(Some("2025-06-01"), target));
    assert!(!is_strictly_before_iso_date(Some("2025-06-02"), target));
    assert!(!is_strictly_before_iso_date(None, target));
    assert!(!is_strictly_before_iso_date(Some("not-a-date"), target));
}

#[test]
fn window_filter_strictly_before_date_drops_undated_and_future() {
    let make_doc = |url: &str, date: Option<&str>| ResearchDocument {
        url: url.to_string(),
        domain: "example.com".to_string(),
        title: "t".to_string(),
        snippet: "snip".to_string(),
        body: "body".to_string(),
        source_kind: SourceKind::Web,
        engine: "test".to_string(),
        published_year: date.and_then(|d| d.get(..4)?.parse().ok()),
        published_date: date.map(str::to_string),
        rrf_score: 1.0,
        depth: 0,
        origin_angle: ResearchAngle::Overview,
        outbound_links: Vec::new(),
    };
    let docs = vec![
        make_doc("https://e.com/old", Some("2024-12-31")),
        make_doc("https://e.com/eq", Some("2025-01-01")),
        make_doc("https://e.com/new", Some("2025-02-01")),
        make_doc("https://e.com/none", None),
    ];
    let target = CivilDate::parse_ymd("2025-01-01").unwrap();
    let kept = filter_strictly_before_date(docs, target);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].url, "https://e.com/old");
}

#[test]
fn cite_extract_publication_date_parses_iso() {
    let (year, date) = extract_publication_date("Published on 2025-03-14 in Rust Blog");
    assert_eq!(year, Some(2025));
    assert_eq!(date.as_deref(), Some("2025-03-14"));
}

// --- rerank ---

#[test]
fn rerank_funnel_mix_u64_is_deterministic_and_non_trivial() {
    let a = funnel_mix_u64(0x1234_5678, 0x9abc_def0, 7);
    let b = funnel_mix_u64(0x1234_5678, 0x9abc_def0, 7);
    let c = funnel_mix_u64(0x1234_5678, 0x9abc_def0, 8);
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn rerank_minhash_and_exact_jaccard_agree_on_identical_docs() {
    let s = "deterministic zero llm research engine with citation tracking and compression";
    assert!((exact_jaccard_5shingle(s, s) - 1.0).abs() < 1e-9);
    let sig = minhash_signature(s);
    assert!((minhash_similarity(&sig, &sig) - 1.0).abs() < 1e-9);
}

#[test]
fn rerank_normalize_url_and_derive_domain() {
    assert_eq!(
        derive_domain("https://www.Docs.RS/tokio/latest", SourceKind::Web),
        "docs.rs"
    );
    assert!(
        normalize_doc_url("https://Example.COM/a/?utm_source=x#top", SourceKind::Web)
            .contains("example.com/a")
    );
}

// --- decompose ---

#[test]
fn decompose_normalize_and_tokenize_significant() {
    assert_eq!(normalize_query("  Hello   WORLD  "), "Hello WORLD");
    let toks = tokenize_significant("the quick brown fox and rust");
    assert!(toks.contains(&"rust".to_string()));
    assert!(!toks.contains(&"the".to_string()));
}

#[test]
fn decompose_query_produces_multi_angle_queries() {
    let angles = decompose_query("rust async runtime performance", 2026);
    assert!(!angles.is_empty());
}

// --- router (CAG/CRAG offline gate) ---

#[test]
fn router_confidence_gate_triggers_fallback_on_empty_candidates() {
    let meta = evaluate_confidence_gate("obscure query", ResearchIntent::Scientific, &[], 0.5);
    assert!(!meta.gaps.is_empty() || !meta.warnings.is_empty());
}

#[test]
fn router_parse_freshness_and_country_code() {
    assert!(parse_freshness("7d").is_some());
    assert!(parse_freshness("bogus").is_none());
    assert_eq!(normalize_country_code("us"), Some("US".to_string()));
    assert_eq!(normalize_country_code("zz_invalid"), None);
}

#[test]
fn router_parse_category_and_classify() {
    assert_eq!(
        parse_research_category("academic"),
        Ok(ResearchCategory::Academic)
    );
    let (cats, _matched) = classify_categories("arxiv paper benchmarks for transformers");
    assert!(!cats.is_empty());
}

#[test]
fn router_domain_authority_and_recency_decay() {
    assert!(domain_authority_prior("arxiv.org") >= domain_authority_prior("randomblog.invalid"));
    assert!(recency_decay_multiplier(1.0, 30.0) >= recency_decay_multiplier(180.0, 30.0));
}

#[test]
fn router_route_query_is_deterministic_offline() {
    let d = route_query("best rust http client benchmarks");
    assert!(!d.backends.is_empty());
}

#[test]
fn bm25_chunk_markdown_by_heading_handles_empty_string() {
    assert!(chunk_markdown_by_heading("", 400).is_empty());
    assert!(chunk_markdown_by_heading("   \n\n  ", 400).is_empty());
}

#[test]
fn bm25_estimate_tokens_scales_monotonically() {
    assert_eq!(estimate_tokens(""), 0);
    assert!(estimate_tokens("one two three four five") > estimate_tokens("one"));
}

#[test]
fn bm25_extract_url_slug_tokens_ignores_query_and_fragment() {
    let toks = extract_url_slug_tokens("https://example.com/rust-guide?utm_source=x#top");
    assert!(toks.iter().any(|t| t == "rust"));
    assert!(!toks.iter().any(|t| t == "utm"));
    assert!(!toks.iter().any(|t| t == "top"));
}

#[test]
fn window_civil_date_rejects_invalid_calendar_dates() {
    assert!(CivilDate::parse_ymd("2025-13-01").is_none());
    assert!(CivilDate::parse_ymd("2025-02-30").is_none());
    assert!(CivilDate::parse_ymd("2024-02-29").is_some()); // leap year
    assert!(CivilDate::parse_ymd("2025-02-29").is_none()); // non-leap year
}

#[test]
fn cite_extract_publication_date_returns_none_without_date() {
    assert_eq!(
        extract_publication_date("No calendar date here at all."),
        (None, None)
    );
}

#[test]
fn rerank_derive_domain_handles_uppercase_and_subdomains() {
    assert_eq!(
        derive_domain("HTTPS://BLOG.RUST-LANG.ORG/2026/", SourceKind::Web),
        "blog.rust-lang.org"
    );
}

#[test]
fn router_domain_authority_empty_domain_returns_neutral() {
    assert!((domain_authority_prior("") - 1.0).abs() < 1e-9);
    assert!((recency_decay_multiplier(0.0, 30.0) - 1.0).abs() < 1e-9);
}

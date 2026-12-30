#![forbid(unsafe_code)]
//! W42 Layer 0 edge-case matrix for `bs-search`.

use bs_core::local_runtime::fallback_embedder;
use bs_core::traits::SearchHit;
use bs_search::format::{
    build_summary_card, clean_snippet, normalize_country_code, validate_query,
};
use bs_search::rrf::{EngineBatch, fuse_rrf, hybrid_rrf_fuse, rrf_overlap_warning};
use bs_search::similar::build_similar_queries;
use bs_search::url_norm::{
    extract_site_filters, filter_results_by_domains, matches_domain_rule, strip_tracker_params,
};

fn hit(url: &str, title: &str, snippet: &str) -> SearchHit {
    SearchHit {
        title: title.to_string(),
        url: url.to_string(),
        snippet: snippet.to_string(),
        engine: "test".to_string(),
        score: 0.0,
    }
}

// --- rrf ---

#[test]
fn rrf_fuse_empty_batches_returns_empty() {
    assert!(fuse_rrf(&[], 60.0).is_empty());
}

#[test]
fn rrf_fuse_dedups_canonical_urls_and_boosts_consensus() {
    let b1 = EngineBatch {
        engine: "a",
        weight: 1.0,
        hits: vec![
            hit("https://example.com/shared", "Shared", "First snippet"),
            hit("https://example.com/only-a", "Only A", "A snippet"),
        ],
    };
    let b2 = EngineBatch {
        engine: "b",
        weight: 1.0,
        hits: vec![
            hit(
                "https://EXAMPLE.COM/shared?utm_source=x",
                "Shared",
                "Second snippet",
            ),
            hit("https://example.com/only-b", "Only B", "B snippet"),
        ],
    };
    let fused = fuse_rrf(&[b1, b2], 60.0);
    assert_eq!(fused.len(), 3);
    assert!(fused[0].url.contains("shared"));
    assert!(fused[0].score > fused[1].score);
}

#[test]
fn rrf_fuse_handles_non_finite_and_zero_k_gracefully() {
    let b = EngineBatch {
        engine: "a",
        weight: 1.0,
        hits: vec![hit("https://example.com/1", "One", "Snippet")],
    };
    let f_nan = fuse_rrf(std::slice::from_ref(&b), f64::NAN);
    let f_zero = fuse_rrf(std::slice::from_ref(&b), 0.0);
    assert!((f_nan[0].score - f_zero[0].score).abs() < 1e-12);
    assert!(f_nan[0].score.is_finite());
}

#[test]
fn rrf_fuse_ignores_duplicate_url_within_same_engine() {
    let b = EngineBatch {
        engine: "a",
        weight: 1.0,
        hits: vec![
            hit("https://example.com/dup", "Dup", "Rank 1"),
            hit("https://example.com/dup", "Dup", "Rank 2"),
        ],
    };
    let fused = fuse_rrf(&[b], 60.0);
    assert_eq!(fused.len(), 1);
    let expected = 1.0 / 61.0;
    assert!((fused[0].score - expected).abs() < 1e-12);
}

#[test]
fn rrf_hybrid_none_embedder_falls_back_to_lexical_order() {
    let hits = vec![
        hit("https://example.com/first", "First", "alpha"),
        hit("https://example.com/second", "Second", "beta"),
    ];
    let fused = hybrid_rrf_fuse("alpha", hits, None, 60.0);
    assert_eq!(fused.len(), 2);
    assert!(fused[0].url.contains("first"));
    assert!((fused[0].score - 1.0 / 61.0).abs() < 1e-12);
    assert!((fused[1].score - 1.0 / 62.0).abs() < 1e-12);
}

#[test]
fn rrf_hybrid_with_fallback_embedder_scores_all_hits() {
    let embedder = fallback_embedder();
    let hits = vec![
        hit(
            "https://example.com/a",
            "Rust",
            "Systems programming in Rust",
        ),
        hit(
            "https://example.com/b",
            "Pasta",
            "Italian tomato basil recipe",
        ),
    ];
    let fused = hybrid_rrf_fuse("Rust programming", hits, Some(embedder), 60.0);
    assert_eq!(fused.len(), 2);
    assert!(fused[0].score > 0.0 && fused[1].score > 0.0);
}

#[test]
fn rrf_hybrid_empty_hits_and_empty_query() {
    assert!(hybrid_rrf_fuse("q", Vec::new(), None, 60.0).is_empty());
    let hits = vec![hit("https://example.com/a", "A", "text")];
    let out = hybrid_rrf_fuse("   ", hits, Some(fallback_embedder()), 60.0);
    assert_eq!(out.len(), 1);
}

#[test]
fn rrf_overlap_warning_detects_disjoint_vs_overlapping() {
    let a = EngineBatch {
        engine: "a",
        weight: 1.0,
        hits: vec![hit("https://a.example/1", "1", "")],
    };
    let b = EngineBatch {
        engine: "b",
        weight: 1.0,
        hits: vec![hit("https://b.example/2", "2", "")],
    };
    let a_dup = EngineBatch {
        engine: "b",
        weight: 1.0,
        hits: vec![hit("https://a.example/1", "1", "")],
    };
    assert!(rrf_overlap_warning(&[a.clone(), b]).is_some());
    assert!(rrf_overlap_warning(&[a, a_dup]).is_none());
}

// --- format ---

#[test]
fn format_validate_query_rejects_empty_and_whitespace() {
    assert!(validate_query("").is_err());
    assert!(validate_query("   \t\n  ").is_err());
    assert_eq!(validate_query("  rust async  ").unwrap(), "rust async");
}

#[test]
fn format_normalize_country_code_validates_iso2() {
    assert_eq!(normalize_country_code("us").unwrap(), "US");
    assert_eq!(normalize_country_code("IN").unwrap(), "IN");
    assert!(normalize_country_code("invalid").is_err());
    assert!(normalize_country_code("1").is_err());
}

#[test]
fn format_clean_snippet_collapses_whitespace_and_truncates() {
    let dirty = "  hello\n\n\tworld   foo   bar  ";
    assert_eq!(clean_snippet(dirty), "hello world foo bar");
    assert!(!clean_snippet(&"word ".repeat(100)).is_empty());
}

#[test]
fn format_build_summary_card_handles_empty_hits() {
    let res = bs_core::traits::SearchResult {
        query: "test".to_string(),
        hits: Vec::new(),
        answers: Vec::new(),
        infoboxes: Vec::new(),
        unresponsive_engines: Vec::new(),
        elapsed_ms: 0,
    };
    assert!(build_summary_card(&res).is_none());
}

// --- url_norm & domain filters ---

#[test]
fn search_url_norm_strips_tracking_params() {
    let out = strip_tracker_params("https://example.com/post?id=1&utm_source=x&gclid=y");
    assert!(out.contains("id=1"));
    assert!(!out.contains("utm_source"));
    assert!(!out.contains("gclid"));
}

#[test]
fn search_url_norm_extract_site_filters_parses_operator() {
    let filters = extract_site_filters("site:docs.rs tokio spawn");
    assert!(!filters.is_empty());
}

#[test]
fn search_url_norm_matches_domain_rule_subdomains() {
    assert!(matches_domain_rule(
        "https://sub.example.com/page",
        "example.com"
    ));
    assert!(!matches_domain_rule(
        "https://notexample.com/page",
        "example.com"
    ));
}

#[test]
fn search_url_norm_filter_results_by_domains_applies_include_exclude() {
    let hits = vec![
        hit("https://docs.rs/tokio", "Tokio", ""),
        hit("https://spam.example/x", "Spam", ""),
        hit("https://rust-lang.org/", "Rust", ""),
    ];
    let filtered = filter_results_by_domains(
        &hits,
        &["docs.rs".to_string(), "rust-lang.org".to_string()],
        &["spam.example".to_string()],
    );
    assert_eq!(filtered.len(), 2);
}

// --- similar ---

#[test]
fn similar_build_queries_handles_plain_and_empty_input() {
    let headings = ["Overview", "Benchmarks"];
    let q = build_similar_queries(
        "https://example.com/rust",
        "Beast Search Rust",
        &headings,
        3,
    );
    assert!(!q.is_empty());
    assert!(q.len() <= 3);
    let empty_headings: [&str; 0] = [];
    assert!(build_similar_queries("", "   ", &empty_headings, 3).is_empty());
}

#[test]
fn rrf_fuse_respects_relative_batch_weights() {
    let heavy = EngineBatch {
        engine: "heavy",
        weight: 3.0,
        hits: vec![hit("https://a.example/item", "A", "from heavy")],
    };
    let light = EngineBatch {
        engine: "light",
        weight: 1.0,
        hits: vec![hit("https://b.example/item", "B", "from light")],
    };
    let fused = fuse_rrf(&[light, heavy], 60.0);
    assert_eq!(fused.len(), 2);
    assert!(fused[0].url.contains("a.example"));
    assert!(fused[0].score > fused[1].score);
}

#[test]
fn rrf_fuse_skips_hits_with_invalid_urls() {
    let b = EngineBatch {
        engine: "a",
        weight: 1.0,
        hits: vec![
            hit("not-a-url", "Bad", "bad"),
            hit("https://good.example/page", "Good", "good"),
        ],
    };
    let fused = fuse_rrf(&[b], 60.0);
    assert_eq!(fused.len(), 1);
    assert!(fused[0].url.contains("good.example"));
}

#[test]
fn rrf_hybrid_preserves_item_count_with_single_hit() {
    let hits = vec![hit("https://solo.example/1", "Solo", "single hit")];
    let fused = hybrid_rrf_fuse("solo", hits, Some(fallback_embedder()), 60.0);
    assert_eq!(fused.len(), 1);
    assert!(fused[0].score.is_finite() && fused[0].score > 0.0);
}

#[test]
fn format_validate_query_trims_and_preserves_unicode() {
    let q = validate_query("  日本語 検索 🦀  ").unwrap();
    assert_eq!(q, "日本語 検索 🦀");
}

#[test]
fn format_clean_snippet_handles_empty_input() {
    assert_eq!(clean_snippet(""), "");
    assert_eq!(clean_snippet("   \n\t  "), "");
}

#[test]
fn search_url_norm_extract_site_filters_without_operator() {
    let filters = extract_site_filters("rust error handling");
    assert!(filters.is_empty());
}

#[test]
fn search_url_norm_filter_results_empty_include_allows_all_except_excluded() {
    let hits = vec![
        hit("https://good.example/1", "Good", ""),
        hit("https://bad.example/2", "Bad", ""),
    ];
    let out = filter_results_by_domains(&hits, &[], &["bad.example".to_string()]);
    assert_eq!(out.len(), 1);
    assert!(out[0].url.contains("good.example"));
}

#[test]
fn similar_build_queries_limit_zero_returns_empty() {
    let headings = ["Overview"];
    assert!(build_similar_queries("https://example.com/", "rust async", &headings, 0).is_empty());
}

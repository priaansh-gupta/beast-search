#![forbid(unsafe_code)]
//! Deterministic offline test matrix for `bs-search` public contracts.
//!
//! Covers query validation, bang rejection, ISO-3166 country normalization,
//! site filters, domain rules, URL canonicalization, tracker stripping,
//! snippet cleaning, summary cards, RRF fusion & overlap warnings,
//! similar-query generation, and hybrid rerank/fallback behavior.

use bs_core::BeastError;
use bs_core::local_runtime::embed::fallback_embedder;
use bs_core::traits::{SearchHit, SearchInfobox, SearchResult};
use bs_search::format::{MAX_SUMMARY_CARD_CHARS, build_summary_card};
use bs_search::rrf::{EngineBatch, fuse_rrf};
use bs_search::url_norm::{
    canonicalize_url, extract_site_filters, matches_any_site_filter, matches_site_filter,
    normalized_host, unwrap_tracking_url,
};
use bs_search::{
    DEFAULT_LIMIT, MAX_LIMIT, MAX_SNIPPET, SearchQuery, build_similar_queries, clean_snippet,
    filter_results_by_domains, format_search_result, hybrid_rerank_static_embed,
    hybrid_rerank_with_embedder, hybrid_rrf_fuse, matches_domain_rule, normalize_country_code,
    rrf_overlap_warning, strip_tracker_params, validate_query,
};

fn hit(title: &str, url: &str, snippet: &str, engine: &str, score: f64) -> SearchHit {
    SearchHit {
        title: title.to_string(),
        url: url.to_string(),
        snippet: snippet.to_string(),
        engine: engine.to_string(),
        score,
    }
}

// ---------------------------------------------------------------------------
// 1. Query validation & bang rejection
// ---------------------------------------------------------------------------

#[test]
fn validate_query_trims_surrounding_whitespace() {
    assert_eq!(validate_query("  rust async  ").unwrap(), "rust async");
}

#[test]
fn validate_query_preserves_internal_text_and_unicode() {
    assert_eq!(validate_query("日本語 検索").unwrap(), "日本語 検索");
}

#[test]
fn validate_query_rejects_empty_string() {
    assert!(matches!(
        validate_query(""),
        Err(BeastError::SearchEmptyQuery)
    ));
}

#[test]
fn validate_query_rejects_whitespace_only() {
    assert!(matches!(
        validate_query("   \t\n  "),
        Err(BeastError::SearchEmptyQuery)
    ));
}

#[test]
fn validate_query_rejects_double_bang_prefix() {
    assert!(matches!(
        validate_query("!! rust"),
        Err(BeastError::SearchBangUnsupported)
    ));
}

#[test]
fn validate_query_rejects_double_bang_inline() {
    assert!(matches!(
        validate_query("rust !! cargo"),
        Err(BeastError::SearchBangUnsupported)
    ));
}

#[test]
fn validate_query_allows_single_exclamation_mark() {
    assert_eq!(validate_query("rust!").unwrap(), "rust!");
    assert_eq!(validate_query("!g rust").unwrap(), "!g rust");
}

// ---------------------------------------------------------------------------
// 2. Country code normalization & SearchQuery builder
// ---------------------------------------------------------------------------

#[test]
fn normalize_country_code_uppercases_and_trims() {
    assert_eq!(normalize_country_code(" us ").unwrap(), "US");
    assert_eq!(normalize_country_code("gb").unwrap(), "GB");
    assert_eq!(normalize_country_code("In\t").unwrap(), "IN");
    assert_eq!(normalize_country_code("de").unwrap(), "DE");
    assert_eq!(normalize_country_code("jp").unwrap(), "JP");
}

#[test]
fn normalize_country_code_rejects_wrong_length() {
    assert!(normalize_country_code("").is_err());
    assert!(normalize_country_code("U").is_err());
    assert!(normalize_country_code("USA").is_err());
}

#[test]
fn normalize_country_code_rejects_non_alpha() {
    assert!(normalize_country_code("12").is_err());
    assert!(normalize_country_code("U1").is_err());
    assert!(normalize_country_code("U-").is_err());
}

#[test]
fn normalize_country_code_rejects_unknown_alpha2() {
    assert!(normalize_country_code("ZZ").is_err());
    assert!(normalize_country_code("QQ").is_err());
}

#[test]
fn search_query_defaults_and_with_country() {
    let q = SearchQuery::default();
    assert!(q.query.is_empty());
    assert_eq!(q.limit, DEFAULT_LIMIT);
    assert!(q.country.is_none());
    assert!(q.include_domains.is_empty());
    assert!(q.exclude_domains.is_empty());

    let q2 = SearchQuery::new("rust")
        .with_country("fr")
        .expect("valid country");
    assert_eq!(q2.query, "rust");
    assert_eq!(q2.country.as_deref(), Some("FR"));
}

#[test]
fn search_query_with_country_rejects_invalid() {
    assert!(SearchQuery::new("rust").with_country("ZZ").is_err());
}

// ---------------------------------------------------------------------------
// 3. Site filters
// ---------------------------------------------------------------------------

#[test]
fn extract_site_filters_parses_domain_and_path() {
    let filters = extract_site_filters("site:docs.rs/tokio async runtime");
    assert_eq!(filters.len(), 1);
    assert_eq!(filters[0].domain, "docs.rs");
    assert_eq!(filters[0].path_prefix.as_deref(), Some("/tokio"));
}

#[test]
fn extract_site_filters_ignores_negated_site() {
    let filters = extract_site_filters("rust -site:pinterest.com");
    assert!(filters.is_empty());
}

#[test]
fn extract_site_filters_strips_scheme_www_and_trailing_dot() {
    let filters = extract_site_filters("SITE:https://www.Example.org./guide/");
    assert_eq!(filters.len(), 1);
    assert_eq!(filters[0].domain, "example.org");
    assert_eq!(filters[0].path_prefix.as_deref(), Some("/guide"));
}

#[test]
fn extract_site_filters_strips_query_and_fragment_from_path() {
    let filters = extract_site_filters("site:example.com/api/v1?foo=bar#sec");
    assert_eq!(filters.len(), 1);
    assert_eq!(filters[0].path_prefix.as_deref(), Some("/api/v1"));
}

#[test]
fn extract_site_filters_trims_surrounding_punctuation() {
    let filters = extract_site_filters("(site:rust-lang.org,) \"site:crates.io\"");
    assert_eq!(filters.len(), 2);
    assert_eq!(filters[0].domain, "rust-lang.org");
    assert_eq!(filters[1].domain, "crates.io");
}

#[test]
fn extract_site_filters_skips_empty_domain() {
    assert!(extract_site_filters("site: site:///path").is_empty());
}

#[test]
fn matches_site_filter_matches_apex_and_subdomains() {
    let filters = extract_site_filters("site:example.com");
    assert!(matches_site_filter("https://example.com/page", &filters[0]));
    assert!(matches_site_filter(
        "https://www.example.com/page",
        &filters[0]
    ));
    assert!(matches_site_filter(
        "https://docs.example.com/page",
        &filters[0]
    ));
    assert!(!matches_site_filter(
        "https://notexample.com/page",
        &filters[0]
    ));
}

#[test]
fn matches_site_filter_enforces_path_segment_boundary() {
    let filters = extract_site_filters("site:example.com/docs");
    assert!(matches_site_filter("https://example.com/docs", &filters[0]));
    assert!(matches_site_filter(
        "https://example.com/docs/intro",
        &filters[0]
    ));
    assert!(!matches_site_filter(
        "https://example.com/docs2/intro",
        &filters[0]
    ));
}

#[test]
fn matches_site_filter_rejects_non_http_and_invalid_url() {
    let filters = extract_site_filters("site:example.com");
    assert!(!matches_site_filter("ftp://example.com/a", &filters[0]));
    assert!(!matches_site_filter("not a url", &filters[0]));
}

#[test]
fn matches_any_site_filter_allows_all_when_empty() {
    assert!(matches_any_site_filter("https://anything.example", &[]));
}

#[test]
fn matches_any_site_filter_matches_second_rule() {
    let filters = extract_site_filters("site:a.example site:b.example");
    assert!(matches_any_site_filter("https://b.example/x", &filters));
    assert!(!matches_any_site_filter("https://c.example/x", &filters));
}

// ---------------------------------------------------------------------------
// 4. Domain rules & filtering
// ---------------------------------------------------------------------------

#[test]
fn matches_domain_rule_plain_matches_apex_and_subdomain() {
    assert!(matches_domain_rule("https://example.com/a", "example.com"));
    assert!(matches_domain_rule(
        "https://www.example.com/a",
        "example.com"
    ));
    assert!(matches_domain_rule(
        "https://sub.example.com/a",
        "example.com"
    ));
    assert!(!matches_domain_rule(
        "https://badexample.com/a",
        "example.com"
    ));
}

#[test]
fn matches_domain_rule_wildcard_excludes_bare_apex() {
    assert!(!matches_domain_rule(
        "https://example.com/a",
        "*.example.com"
    ));
    assert!(matches_domain_rule(
        "https://api.example.com/a",
        "*.example.com"
    ));
    assert!(matches_domain_rule(
        "https://v2.api.example.com/a",
        "*.example.com"
    ));
}

#[test]
fn matches_domain_rule_supports_path_prefix_and_case_folding() {
    assert!(matches_domain_rule(
        "https://Docs.Example.com/API/v1/items",
        "*.example.com/api/v1"
    ));
    assert!(!matches_domain_rule(
        "https://docs.example.com/api/v10/items",
        "*.example.com/api/v1"
    ));
}

#[test]
fn matches_domain_rule_rejects_empty_rule_and_non_http() {
    assert!(!matches_domain_rule("https://example.com", ""));
    assert!(!matches_domain_rule("https://example.com", "   "));
    assert!(!matches_domain_rule("javascript:alert(1)", "example.com"));
}

#[test]
fn filter_results_by_domains_exclude_wins_over_include() {
    let hits = vec![
        hit("A", "https://docs.example.com/1", "s", "e", 1.0),
        hit("B", "https://spam.example.com/2", "s", "e", 0.9),
        hit("C", "https://other.org/3", "s", "e", 0.8),
    ];
    let out = filter_results_by_domains(&hits, &["example.com"], &["spam.example.com"]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].title, "A");
}

#[test]
fn filter_results_by_domains_blank_includes_pass_all_except_excluded() {
    let hits = vec![
        hit("A", "https://a.example/1", "s", "e", 1.0),
        hit("B", "https://b.example/2", "s", "e", 0.9),
    ];
    let out = filter_results_by_domains(&hits, &["  "], &["b.example"]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].title, "A");
}

// ---------------------------------------------------------------------------
// 5. URL normalization, tracker stripping, unwrap_tracking_url
// ---------------------------------------------------------------------------

#[test]
fn strip_tracker_params_removes_utm_and_keeps_real_params() {
    let cleaned =
        strip_tracker_params("https://example.com/p?utm_source=x&id=42&utm_campaign=y&fbclid=z");
    assert_eq!(cleaned, "https://example.com/p?id=42");
}

#[test]
fn strip_tracker_params_drops_trailing_question_mark_when_all_removed() {
    let cleaned = strip_tracker_params("https://example.com/p?utm_source=x&gclid=123");
    assert_eq!(cleaned, "https://example.com/p");
}

#[test]
fn canonicalize_url_normalizes_host_and_strips_trackers() {
    let c = canonicalize_url("https://Example.COM/path/?utm_medium=email&ref=abc#frag");
    assert!(c.is_some());
    let s = c.unwrap();
    assert!(s.starts_with("https://example.com/path"));
    assert!(!s.contains("utm_medium"));
}

#[test]
fn canonicalize_url_rejects_non_http_schemes() {
    assert!(canonicalize_url("mailto:a@b.com").is_none());
    assert!(canonicalize_url("not-a-url").is_none());
}

#[test]
fn normalized_host_lowercases_and_strips_www() {
    assert_eq!(
        normalized_host("https://WWW.Rust-Lang.org/learn").as_deref(),
        Some("rust-lang.org")
    );
    assert_eq!(normalized_host("invalid"), None);
}

#[test]
fn unwrap_tracking_url_unwraps_ddg_uddg_param() {
    let raw = "https://duckduckgo.com/l/?uddg=https%3A%2F%2Frust-lang.org%2F&rut=abc";
    let unwrapped = unwrap_tracking_url(raw, "https://duckduckgo.com");
    assert_eq!(unwrapped.as_deref(), Some("https://rust-lang.org/"));
}

#[test]
fn unwrap_tracking_url_returns_none_for_invalid_relative_garbage() {
    assert_eq!(
        unwrap_tracking_url("javascript:void(0)", "https://a.com"),
        None
    );
}

// ---------------------------------------------------------------------------
// 6. Snippet cleaning & formatting & summary card
// ---------------------------------------------------------------------------

#[test]
fn clean_snippet_collapses_whitespace_runs() {
    assert_eq!(clean_snippet("  hello \n\t  world  "), "hello world");
}

#[test]
fn clean_snippet_empty_input() {
    assert_eq!(clean_snippet("   \n\t "), "");
}

#[test]
fn clean_snippet_exact_max_len_does_not_truncate() {
    let s = "a".repeat(MAX_SNIPPET);
    let cleaned = clean_snippet(&s);
    assert_eq!(cleaned.chars().count(), MAX_SNIPPET);
    assert!(!cleaned.ends_with('…'));
}

#[test]
fn clean_snippet_over_max_len_appends_ellipsis() {
    let s = "b".repeat(MAX_SNIPPET + 25);
    let cleaned = clean_snippet(&s);
    assert_eq!(cleaned.chars().count(), MAX_SNIPPET + 1);
    assert!(cleaned.ends_with('…'));
}

#[test]
fn clean_snippet_counts_unicode_chars_not_bytes() {
    let s = "é".repeat(MAX_SNIPPET + 3);
    let cleaned = clean_snippet(&s);
    assert_eq!(cleaned.chars().count(), MAX_SNIPPET + 1);
    assert!(cleaned.ends_with('…'));
}

#[test]
fn format_search_result_empty_shows_no_results() {
    let res = SearchResult::default();
    let out = format_search_result(&res, 8);
    assert!(out.contains("No results found"));
}

#[test]
fn format_search_result_includes_unresponsive_engines_when_empty() {
    let res = SearchResult {
        unresponsive_engines: vec![("bing".to_string(), "timeout".to_string())],
        ..Default::default()
    };
    let out = format_search_result(&res, 8);
    assert!(out.contains("No results found"));
    assert!(out.contains("bing"));
}

#[test]
fn format_search_result_respects_limit_clamp_to_max_limit() {
    let hits: Vec<_> = (0..25)
        .map(|i| {
            hit(
                &format!("Title {i}"),
                &format!("https://ex.com/{i}"),
                "s",
                "e",
                1.0,
            )
        })
        .collect();
    let res = SearchResult {
        query: "q".to_string(),
        hits,
        ..Default::default()
    };
    let out = format_search_result(&res, 999);
    assert!(out.contains(&format!("{MAX_LIMIT}. ")));
    assert!(!out.contains(&format!("{}. ", MAX_LIMIT + 1)));
}

#[test]
fn build_summary_card_returns_none_when_empty() {
    assert!(build_summary_card(&SearchResult::default()).is_none());
}

#[test]
fn build_summary_card_prefers_infobox_over_answer_and_hit() {
    let res = SearchResult {
        query: "rust".to_string(),
        answers: vec!["Direct answer text".to_string()],
        infoboxes: vec![SearchInfobox {
            title: "Rust Language".to_string(),
            content: "x".repeat(MAX_SUMMARY_CARD_CHARS + 50),
        }],
        hits: vec![hit("Hit", "https://hit.example", "snip", "ddg", 1.0)],
        ..Default::default()
    };
    let card = build_summary_card(&res).expect("card");
    assert_eq!(card.entity, "Rust Language");
    assert!(card.summary.chars().count() <= MAX_SUMMARY_CARD_CHARS + 1);
    assert_eq!(card.source_url.as_deref(), Some("https://hit.example"));
    assert!(card.to_header_line().starts_with("Summary: Rust Language"));
}

#[test]
fn build_summary_card_falls_back_to_answer_then_hit() {
    let res_ans = SearchResult {
        query: "q".to_string(),
        answers: vec!["42 is the answer".to_string()],
        hits: vec![hit("Hit", "https://hit.example", "snip", "ddg", 1.0)],
        ..Default::default()
    };
    let card = build_summary_card(&res_ans).expect("card");
    assert!(card.summary.contains("42 is the answer"));

    let res_hit = SearchResult {
        query: "q".to_string(),
        hits: vec![hit(
            "Top Hit",
            "https://top.example",
            "top snippet",
            "brave",
            1.0,
        )],
        ..Default::default()
    };
    let card2 = build_summary_card(&res_hit).expect("card2");
    assert_eq!(card2.entity, "Top Hit");
    assert_eq!(card2.top_hits, 1);
    assert_eq!(card2.engines, vec!["brave".to_string()]);
}

// ---------------------------------------------------------------------------
// 7. RRF fusion & overlap warnings
// ---------------------------------------------------------------------------

#[test]
fn fuse_rrf_boosts_consensus_url_above_single_engine_top() {
    let batches = vec![
        EngineBatch {
            engine: "ddg",
            weight: 1.0,
            hits: vec![
                hit("Only DDG", "https://only-ddg.example/1", "s", "ddg", 0.0),
                hit("Shared", "https://shared.example/page", "short", "ddg", 0.0),
            ],
        },
        EngineBatch {
            engine: "brave",
            weight: 1.0,
            hits: vec![
                hit(
                    "Only Brave",
                    "https://only-brave.example/1",
                    "s",
                    "brave",
                    0.0,
                ),
                hit(
                    "Shared Better Title",
                    "https://shared.example/page?utm_source=x",
                    "A much longer informative snippet here",
                    "brave",
                    0.0,
                ),
            ],
        },
    ];
    let fused = fuse_rrf(&batches, 60.0);
    assert_eq!(fused[0].url, "https://shared.example/page");
    assert!(fused[0].snippet.contains("much longer"));
    assert_eq!(fused.len(), 3);
}

#[test]
fn fuse_rrf_dedups_duplicate_canonical_url_within_same_engine() {
    let batches = vec![EngineBatch {
        engine: "ddg",
        weight: 1.0,
        hits: vec![
            hit("First", "https://dup.example/a", "s1", "ddg", 0.0),
            hit(
                "Second",
                "https://dup.example/a?utm_source=x",
                "s2",
                "ddg",
                0.0,
            ),
        ],
    }];
    let fused = fuse_rrf(&batches, 60.0);
    assert_eq!(fused.len(), 1);
    let expected = 1.0 / 61.0;
    assert!((fused[0].score - expected).abs() < 1e-12);
}

#[test]
fn fuse_rrf_defaults_invalid_k_to_60() {
    let batches = vec![EngineBatch {
        engine: "ddg",
        weight: 1.0,
        hits: vec![hit("A", "https://a.example", "s", "ddg", 0.0)],
    }];
    let f_zero = fuse_rrf(&batches, 0.0);
    let f_nan = fuse_rrf(&batches, f64::NAN);
    let f_neg = fuse_rrf(&batches, -10.0);
    let expected = 1.0 / 61.0;
    assert!((f_zero[0].score - expected).abs() < 1e-12);
    assert!((f_nan[0].score - expected).abs() < 1e-12);
    assert!((f_neg[0].score - expected).abs() < 1e-12);
}

#[test]
fn fuse_rrf_higher_weight_engine_owns_label() {
    let batches = vec![
        EngineBatch {
            engine: "minor",
            weight: 0.5,
            hits: vec![hit("Shared", "https://shared.example", "s", "minor", 0.0)],
        },
        EngineBatch {
            engine: "major",
            weight: 2.0,
            hits: vec![hit("Shared", "https://shared.example", "s", "major", 0.0)],
        },
    ];
    let fused = fuse_rrf(&batches, 60.0);
    assert_eq!(fused[0].engine, "major");
    assert!((fused[0].score - (2.5 / 61.0)).abs() < 1e-12);
}

#[test]
fn rrf_overlap_warning_warns_when_disjoint_engines() {
    let batches = vec![
        EngineBatch {
            engine: "ddg",
            weight: 1.0,
            hits: vec![hit("A", "https://a.example", "s", "ddg", 0.0)],
        },
        EngineBatch {
            engine: "brave",
            weight: 1.0,
            hits: vec![hit("B", "https://b.example", "s", "brave", 0.0)],
        },
    ];
    let warn = rrf_overlap_warning(&batches);
    assert!(warn.is_some());
}

#[test]
fn rrf_overlap_warning_none_when_engines_overlap() {
    let batches = vec![
        EngineBatch {
            engine: "ddg",
            weight: 1.0,
            hits: vec![hit("A", "https://shared.example", "s", "ddg", 0.0)],
        },
        EngineBatch {
            engine: "brave",
            weight: 1.0,
            hits: vec![hit(
                "A",
                "https://shared.example?utm_source=z",
                "s",
                "brave",
                0.0,
            )],
        },
    ];
    assert!(rrf_overlap_warning(&batches).is_none());
}

#[test]
fn rrf_overlap_warning_none_with_single_non_empty_engine() {
    let batches = vec![
        EngineBatch {
            engine: "ddg",
            weight: 1.0,
            hits: vec![hit("A", "https://a.example", "s", "ddg", 0.0)],
        },
        EngineBatch {
            engine: "brave",
            weight: 1.0,
            hits: Vec::new(),
        },
    ];
    assert!(rrf_overlap_warning(&batches).is_none());
}

#[test]
fn rrf_overlap_warning_none_when_all_empty() {
    let batches: Vec<EngineBatch> = Vec::new();
    assert!(rrf_overlap_warning(&batches).is_none());
}

// ---------------------------------------------------------------------------
// 8. Similar queries
// ---------------------------------------------------------------------------

#[test]
fn build_similar_queries_zero_max_returns_empty() {
    let out = build_similar_queries(
        "https://docs.example.org/a",
        "Async Runtime",
        &["Scheduler"],
        0,
    );
    assert!(out.is_empty());
}

#[test]
fn build_similar_queries_excludes_source_host() {
    let out = build_similar_queries(
        "https://docs.example.org/guides/async-runtime-internals",
        "Async Runtime Internals in Rust",
        &["Work-Stealing Scheduler", "Task Polling and Wakers"],
        3,
    );
    assert!(!out.is_empty());
    assert!(out.len() <= 3);
    assert!(out[0].contains("-site:docs.example.org"));
}

#[test]
fn build_similar_queries_respects_max_queries_cap() {
    let out = build_similar_queries(
        "https://blog.example.com/post",
        "Database Indexing BTree LSM Storage",
        &[
            "Write Amplification",
            "Compaction Strategy",
            "Bloom Filters",
            "SSTable Layout",
        ],
        2,
    );
    assert!(out.len() <= 2);
}

#[test]
fn build_similar_queries_handles_empty_title_and_headings() {
    let empty: &[&str] = &[];
    let out = build_similar_queries("https://example.com/", "", empty, 3);
    assert!(out.is_empty());
}

// ---------------------------------------------------------------------------
// 9. Hybrid rerank & hybrid RRF fallback
// ---------------------------------------------------------------------------

#[test]
fn hybrid_rerank_static_embed_empty_hits_returns_empty() {
    assert!(hybrid_rerank_static_embed("rust", Vec::new(), 0.7).is_empty());
}

#[test]
fn hybrid_rerank_static_embed_blank_query_preserves_order() {
    let hits = vec![
        hit("First", "https://a.example", "s", "e", 0.5),
        hit("Second", "https://b.example", "s", "e", 1.0),
    ];
    let out = hybrid_rerank_static_embed("   ", hits, 0.7);
    assert_eq!(out[0].title, "First");
    assert_eq!(out[1].title, "Second");
}

#[test]
fn hybrid_rerank_with_embedder_clamps_alpha_and_handles_nan() {
    let hits = vec![
        hit("Alpha", "https://a.example", "rust async tokio", "e", 0.8),
        hit("Beta", "https://b.example", "cooking pasta sauce", "e", 0.8),
    ];
    let out_nan =
        hybrid_rerank_with_embedder("rust async", hits.clone(), f64::NAN, fallback_embedder());
    assert_eq!(out_nan.len(), 2);
    assert!(out_nan[0].score.is_finite());

    let out_over =
        hybrid_rerank_with_embedder("rust async", hits.clone(), 5.0, fallback_embedder());
    assert!(out_over[0].score <= 1.0 + 1e-12);

    let out_under = hybrid_rerank_with_embedder("rust async", hits, -2.0, fallback_embedder());
    assert!(out_under[0].score >= 0.0);
}

#[test]
fn hybrid_rerank_pure_lexical_alpha_one_orders_by_score() {
    let hits = vec![
        hit("Low", "https://a.example", "rust", "e", 0.2),
        hit("High", "https://b.example", "unrelated", "e", 1.0),
    ];
    let out = hybrid_rerank_static_embed("rust", hits, 1.0);
    assert_eq!(out[0].title, "High");
    assert!((out[0].score - 1.0).abs() < 1e-12);
    assert!((out[1].score - 0.2).abs() < 1e-12);
}

#[test]
fn hybrid_rrf_fuse_empty_hits_returns_empty() {
    assert!(hybrid_rrf_fuse("rust", Vec::new(), None, 60.0).is_empty());
}

#[test]
fn hybrid_rrf_fuse_none_embedder_falls_back_to_lexical_rrf() {
    let hits = vec![
        hit("First", "https://a.example", "one", "e", 99.0),
        hit("Second", "https://b.example", "two", "e", 50.0),
    ];
    let out = hybrid_rrf_fuse("rust", hits, None, 60.0);
    assert_eq!(out[0].title, "First");
    assert!((out[0].score - (1.0 / 61.0)).abs() < 1e-12);
    assert!((out[1].score - (1.0 / 62.0)).abs() < 1e-12);
}

#[test]
fn hybrid_rrf_fuse_blank_query_falls_back_to_lexical_rrf() {
    let hits = vec![hit("Only", "https://a.example", "s", "e", 0.0)];
    let out = hybrid_rrf_fuse("", hits, Some(fallback_embedder()), 60.0);
    assert!((out[0].score - (1.0 / 61.0)).abs() < 1e-12);
}

#[test]
fn hybrid_rrf_fuse_with_embedder_sums_two_arms() {
    let hits = vec![
        hit(
            "Rust Async",
            "https://a.example",
            "tokio futures runtime",
            "e",
            0.0,
        ),
        hit(
            "Other",
            "https://b.example",
            "garden flowers soil",
            "e",
            0.0,
        ),
    ];
    let out = hybrid_rrf_fuse("rust async tokio", hits, Some(fallback_embedder()), 60.0);
    assert_eq!(out.len(), 2);
    // Max possible two-arm score at k=60 is 1/61 + 1/61
    assert!(out[0].score > 1.0 / 61.0);
    assert!(out[0].score <= 2.0 / 61.0 + 1e-12);
}

#[test]
fn hybrid_rrf_fuse_defaults_non_positive_k_to_60() {
    let hits = vec![hit("Only", "https://a.example", "s", "e", 0.0)];
    let out = hybrid_rrf_fuse("q", hits, None, 0.0);
    assert!((out[0].score - (1.0 / 61.0)).abs() < 1e-12);
}

#[test]
fn hybrid_rerank_unscored_hits_use_rank_prior() {
    let hits = vec![
        hit("First", "https://a.example", "a", "e", 0.0),
        hit("Second", "https://b.example", "b", "e", f64::NAN),
    ];
    let out = hybrid_rerank_static_embed("q", hits, 1.0);
    assert_eq!(out[0].title, "First");
    assert!(out[0].score > out[1].score);
}

#[test]
fn strip_tracker_params_handles_invalid_url_gracefully() {
    assert_eq!(strip_tracker_params("not a valid url"), "not a valid url");
}

#[test]
fn format_search_result_numbers_hits_starting_at_one() {
    let res = SearchResult {
        query: "q".to_string(),
        hits: vec![
            hit("One", "https://one.example", "first", "ddg", 1.0),
            hit("Two", "https://two.example", "second", "brave", 0.5),
        ],
        ..Default::default()
    };
    let out = format_search_result(&res, 8);
    assert!(out.contains("1. One\n   https://one.example\n   first"));
    assert!(out.contains("2. Two\n   https://two.example\n   second"));
}

#[test]
fn format_search_result_clamps_zero_limit_to_one() {
    let res = SearchResult {
        query: "q".to_string(),
        hits: vec![
            hit("One", "https://one.example", "first", "ddg", 1.0),
            hit("Two", "https://two.example", "second", "brave", 0.5),
        ],
        ..Default::default()
    };
    let out = format_search_result(&res, 0);
    assert!(out.contains("1. One"));
    assert!(!out.contains("2. Two"));
}

#[test]
fn fuse_rrf_empty_batches_returns_empty() {
    assert!(fuse_rrf(&[], 60.0).is_empty());
}

#[test]
fn fuse_rrf_skips_invalid_urls() {
    let batches = vec![EngineBatch {
        engine: "ddg",
        weight: 1.0,
        hits: vec![
            hit("Bad", "javascript:alert(1)", "s", "ddg", 0.0),
            hit("Good", "https://good.example", "s", "ddg", 0.0),
        ],
    }];
    let fused = fuse_rrf(&batches, 60.0);
    assert_eq!(fused.len(), 1);
    assert_eq!(fused[0].title, "Good");
}

#[test]
fn matches_domain_rule_handles_rule_with_scheme_and_www() {
    assert!(matches_domain_rule(
        "https://docs.example.org/a",
        "https://www.example.org"
    ));
}

#[test]
fn extract_site_filters_handles_multiple_sites_mixed_with_negations() {
    let filters = extract_site_filters("site:a.org -site:b.org site:c.org/docs rust");
    assert_eq!(filters.len(), 2);
    assert_eq!(filters[0].domain, "a.org");
    assert_eq!(filters[1].domain, "c.org");
    assert_eq!(filters[1].path_prefix.as_deref(), Some("/docs"));
}

#[test]
fn normalize_country_code_accepts_all_common_markets() {
    for code in ["US", "GB", "CA", "AU", "IN", "DE", "FR", "JP", "SG", "BR"] {
        assert_eq!(normalize_country_code(code).unwrap(), code);
    }
}

#[test]
fn hybrid_rerank_static_embed_preserves_all_hits_count() {
    let hits: Vec<_> = (0..5)
        .map(|i| {
            hit(
                &format!("Doc {i}"),
                &format!("https://d.example/{i}"),
                "text",
                "e",
                0.5,
            )
        })
        .collect();
    let out = hybrid_rerank_static_embed("text", hits, 0.5);
    assert_eq!(out.len(), 5);
}

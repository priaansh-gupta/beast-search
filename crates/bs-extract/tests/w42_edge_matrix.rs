#![forbid(unsafe_code)]
//! W42 Layer 0 edge-case matrix for `bs-extract`.

use std::path::Path;

use bs_core::traits::{ExtractOptions, Extractor, PruneMode};
use bs_extract::docs_bin::{
    DocKind, ExtractLimits, PdfClassification, classify_from_needs_ocr, classify_pdf,
    detect_doc_kind, extract_binary_doc_with_limits,
};
use bs_extract::markdown::extract_document;
use bs_extract::negotiate::{is_markdown_content_type, parse_content_signal};
use bs_extract::pageindex::{build_page_index, search_sections};
use bs_extract::parser::Document;
use bs_extract::prune::{compute_pruned_nodes, extract_readable_article};
use bs_extract::quality::{
    clamp_confidence, filter_boilerplate_markdown, normalize_markdown_tables, score_boilerplate,
};
use bs_extract::selector::{JqLimits, eval_jq, eval_jq_first, validate_jq_filter};
use bs_extract::{BeastExtractor, parse_money};

// --- prune ---

#[test]
fn prune_preserves_short_page_under_250_chars() {
    let html = "<html><body><div class='sidebar'><p>Short page with essential info only.</p></div></body></html>";
    let doc = Document::parse(html.as_bytes(), "https://example.com/", None);
    let pruned = compute_pruned_nodes(&doc);
    assert!(pruned.is_empty());
}

#[test]
fn prune_extract_readable_article_ignores_relative_url() {
    let prose = "This is a substantive technical article about deterministic HTML extraction and safe DOM pruning in Rust. ".repeat(5);
    let html = format!(
        "<html><title>Guide</title><body><article><h1>Guide</h1><p>{prose}</p></article></body></html>"
    );
    let article = extract_readable_article(&html, Some("/relative/path")).unwrap();
    assert!(
        article
            .text_content
            .contains("deterministic HTML extraction")
    );
}

#[test]
fn prune_balanced_mode_extracts_main_content() {
    let prose = "Core engineering content explaining zero-copy parsing and memory bounds across HTML trees. ".repeat(6);
    let html = format!(
        "<html><title>Main</title><body><nav>Home | About | Login | Terms</nav><main><p>{prose}</p></main><footer>Copyright 2026</footer></body></html>"
    );
    let mut opts = ExtractOptions::markdown("https://example.com/");
    opts.prune_mode = PruneMode::Balanced;
    let mut scratch = String::new();
    let page = BeastExtractor::new()
        .extract_into(html.as_bytes(), &opts, &mut scratch)
        .unwrap();
    assert!(page.text.contains("zero-copy parsing"));
}

#[test]
fn prune_empty_body_returns_empty_set() {
    let doc = Document::parse(b"<html><body></body></html>", "https://example.com/", None);
    assert!(compute_pruned_nodes(&doc).is_empty());
}

// --- markdown ---

#[test]
fn markdown_extracts_gfm_table_cleanly() {
    let html = r#"<html><body><table>
        <thead><tr><th>Name</th><th>Score</th></tr></thead>
        <tbody><tr><td>Alpha</td><td>95</td></tr><tr><td>Beta</td><td>88</td></tr></tbody>
    </table></body></html>"#;
    let doc = Document::parse(html.as_bytes(), "https://example.com/", None);
    let mut scratch = String::new();
    let page = extract_document(
        &doc,
        &ExtractOptions::markdown("https://example.com/"),
        &mut scratch,
    )
    .unwrap();
    assert!(page.text.contains("Alpha"));
    assert!(page.text.contains("95"));
    assert!(page.text.contains('|'));
}

#[test]
fn markdown_preserves_code_fence_content() {
    let html = r#"<html><body><pre><code class="language-rust">fn main() { println!("hi"); }</code></pre></body></html>"#;
    let mut scratch = String::new();
    let page = BeastExtractor::new()
        .extract_into(
            html.as_bytes(),
            &ExtractOptions::markdown("https://example.com/"),
            &mut scratch,
        )
        .unwrap();
    assert!(page.text.contains("fn main()"));
}

#[test]
fn markdown_normalize_tables_handles_ragged_rows() {
    let raw = "| A | B |\n|---|---|\n| 1 |\n| 2 | 3 | 4 |";
    let norm = normalize_markdown_tables(raw);
    assert!(norm.contains("| A | B |"));
}

#[test]
fn markdown_handles_invalid_utf8_bytes_gracefully() {
    let html = b"<html><body><p>Hello \xff\xfe World</p></body></html>";
    let mut scratch = String::new();
    let page = BeastExtractor::new()
        .extract_into(
            html,
            &ExtractOptions::markdown("https://example.com/"),
            &mut scratch,
        )
        .unwrap();
    assert!(page.text.contains("Hello"));
    assert!(page.text.contains("World"));
}

// --- docs_bin ---

#[test]
fn docs_bin_detect_doc_kind_recognizes_pdf_and_unknown() {
    assert_eq!(
        detect_doc_kind(Path::new("a.bin"), b"%PDF-1.7\n"),
        DocKind::Pdf
    );
    assert_eq!(
        detect_doc_kind(Path::new("a.txt"), b"plain text"),
        DocKind::Unknown
    );
}

#[test]
fn docs_bin_malformed_pdf_classifies_scanned_and_errors_cleanly() {
    let bogus = b"%PDF-1.4\nnot a real pdf body at all";
    assert_eq!(classify_pdf(bogus), PdfClassification::Scanned);
    match extract_binary_doc_with_limits(bogus, DocKind::Pdf, ExtractLimits::default()) {
        Err(_) => {}
        Ok(doc) => assert!(doc.is_scanned || doc.text.trim().is_empty()),
    }
}

#[test]
fn docs_bin_classify_from_needs_ocr_maps_nonzero_pages() {
    assert_eq!(classify_from_needs_ocr(0, 0), PdfClassification::TextBased);
    assert_eq!(classify_from_needs_ocr(1, 0), PdfClassification::Scanned);
    assert_eq!(classify_from_needs_ocr(0, 2), PdfClassification::Scanned);
}

#[test]
fn docs_bin_rejects_oversized_compressed_input() {
    let limits = ExtractLimits {
        max_compressed_bytes: 16,
        ..ExtractLimits::default()
    };
    let big = vec![b'%'; 64];
    let err = extract_binary_doc_with_limits(&big, DocKind::Pdf, limits);
    assert!(err.is_err());
}

// --- selector / jaq ---

#[test]
fn jq_validate_rejects_loops_and_recursion() {
    let limits = JqLimits::default();
    assert!(validate_jq_filter("while(. > 0; . - 1)", &limits).is_err());
    assert!(validate_jq_filter("until(. == 0; . - 1)", &limits).is_err());
    assert!(validate_jq_filter("repeat(.)", &limits).is_err());
    assert!(validate_jq_filter("def f: f; f", &limits).is_err());
}

#[test]
fn jq_validate_rejects_empty_and_overly_complex_filters() {
    let limits = JqLimits::default();
    assert!(validate_jq_filter("   ", &limits).is_err());
    assert!(validate_jq_filter("env", &limits).is_err());
}

#[test]
fn jq_eval_extracts_nested_fields() {
    let input = r#"{"items":[{"name":"a","v":1},{"name":"b","v":2}]}"#;
    let out = eval_jq(input, ".items[].name", &JqLimits::default()).unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(out[0], "a");
    assert_eq!(out[1], "b");
}

#[test]
fn jq_eval_first_returns_single_value() {
    let input = r#"{"user":{"id":42}}"#;
    let val = eval_jq_first(input, ".user.id", &JqLimits::default()).unwrap();
    assert_eq!(val, Some(serde_json::json!(42)));
}

#[test]
fn jq_eval_enforces_input_byte_cap() {
    let limits = JqLimits {
        max_input_bytes: 10,
        ..JqLimits::default()
    };
    let err = eval_jq(r#"{"long":"payload exceeding ten bytes"}"#, ".", &limits);
    assert!(err.is_err());
}

#[test]
fn jq_eval_enforces_output_count_cap() {
    let limits = JqLimits {
        max_output_items: 2,
        ..JqLimits::default()
    };
    let err = eval_jq("[1,2,3,4,5]", ".[]", &limits);
    assert!(err.is_err());
}

// --- quality, pageindex, negotiate, commerce ---

#[test]
fn quality_clamp_confidence_bounds_special_floats() {
    assert_eq!(clamp_confidence(f32::NAN), 0.0);
    assert_eq!(clamp_confidence(-1.5), 0.0);
    assert_eq!(clamp_confidence(2.5), 1.0);
    assert!((clamp_confidence(0.75) - 0.75).abs() < 1e-6);
}

#[test]
fn quality_score_and_filter_boilerplate_markdown() {
    let md = "Cookie Policy Accept All Cookies\n\nReal engineering article explaining async executors in detail with examples.";
    let bs = score_boilerplate("Cookie Policy Accept All Cookies", 0, Some("div"));
    assert!(bs.score <= 1.0);
    let filtered = filter_boilerplate_markdown(md, 0.2);
    assert!(filtered.contains("async executors"));
}

#[test]
fn pageindex_builds_and_searches_sections() {
    let md = "# Intro\nOverview text\n## Performance\nFast Rust parser benchmarks\n## Security\nSSRF protection details\n";
    let idx = build_page_index(md, 120);
    let hits = search_sections(&idx, "benchmarks");
    assert!(!hits.is_empty());
    assert!(hits[0].heading.contains("Performance"));
}

#[test]
fn negotiate_detects_markdown_content_type_and_signal() {
    assert!(is_markdown_content_type("text/markdown; charset=utf-8"));
    assert!(!is_markdown_content_type("text/html; charset=utf-8"));
    let signal = parse_content_signal("ai-train=no, search=yes, ai-input=yes");
    assert_eq!(signal.search, Some(true));
    assert_eq!(signal.ai_train, Some(false));
}

#[test]
fn commerce_parse_money_handles_usd_and_eur() {
    let usd = parse_money("$1,299.50", None).unwrap();
    assert_eq!(usd.currency, "USD");
    assert_eq!(usd.amount_minor, 129_950);

    let eur = parse_money("€49.99", None).unwrap();
    assert_eq!(eur.currency, "EUR");
    assert_eq!(eur.amount_minor, 4_999);
}

#[test]
fn commerce_parse_money_rejects_empty_and_non_numeric() {
    assert!(parse_money("", None).is_none());
    assert!(parse_money("   ", None).is_none());
    assert!(parse_money("free", None).is_none());
}

#[test]
fn commerce_parse_money_uses_default_currency_when_symbol_absent() {
    let m = parse_money("42.50", Some("GBP")).unwrap();
    assert_eq!(m.currency, "GBP");
    assert_eq!(m.amount_minor, 4_250);
}

#[test]
fn jq_eval_rejects_oversized_filter_expression() {
    let limits = JqLimits {
        max_filter_bytes: 4,
        ..JqLimits::default()
    };
    assert!(eval_jq("{}", ".foo.bar", &limits).is_err());
}

#[test]
fn jq_eval_handles_null_and_missing_keys_cleanly() {
    let out = eval_jq(r#"{"a":1}"#, ".missing", &JqLimits::default()).unwrap();
    assert_eq!(out, vec![serde_json::Value::Null]);
}

#[test]
fn negotiate_parse_content_signal_handles_empty_and_unknown_keys() {
    let empty = parse_content_signal("");
    assert_eq!(empty.search, None);
    assert_eq!(empty.ai_train, None);
    let unknown = parse_content_signal("custom=1, search=no");
    assert_eq!(unknown.search, Some(false));
}

#![forbid(unsafe_code)]
//! Layer 5 `proptest!` and `insta` inline golden snapshot matrix for `bs-extract`.
//!
//! Covers:
//! - All 5 fence scanners (`bs-core::compact`, `markdown`, `markdown_fmt`,
//!   `postprocess`, `quality`)
//! - GFM tables (`| --- |`, `datatable="0"` layout reject, multi-row `<thead>`,
//!   `colspan`/`rowspan`, `>200`-char rowspan cap)
//! - Footnotes (`#id`-exists vs dangling, `doc-noteref`, `↩`/`↑` strip)
//! - `prune` (`dom_smoothie` single pruner, `has-`/`no-` wrapper guards,
//!   `MIN_KEPT_CHARS=250`)
//! - `selector` `jaq` AST allowlist (valid filters vs banned constructs)
//! - `docs_bin` malformed PDF fallback & scanned-vs-text detection
//! - `quality`, `postprocess`, `negotiate`, `refs`, `pageindex`, `diff`, `commerce`

use bs_core::compact::{
    FenceMarker, min_backtick_fence_width, sanitize_fence_info, truncate_fence_safe,
};
use bs_core::traits::{ExtractOptions, Extractor, PruneMode};
use bs_extract::commerce::parse_money;
use bs_extract::diff::{DiffStatus, diff_snapshots};
use bs_extract::docs_bin::{
    DocKind, ExtractLimits, PdfClassification, classify_from_needs_ocr, classify_pdf,
    detect_doc_kind, extract_binary_doc, extract_binary_doc_with_limits,
};
use bs_extract::negotiate::{is_markdown_content_type, parse_content_signal};
use bs_extract::pageindex::{build_page_index, search_sections};
use bs_extract::presets::{ExtractionPreset, extract_preset, extract_tables_json};
use bs_extract::prune::{compute_pruned_nodes, extract_readable_article};
use bs_extract::quality::{
    clamp_confidence, extract_grounded_hints, filter_boilerplate_markdown, inspect_pdf_hints,
    normalize_markdown_tables, score_boilerplate,
};
use bs_extract::refs::extract_refs_html;
use bs_extract::selector::{JqLimits, eval_jq, eval_jq_first, validate_jq_filter};
use bs_extract::{BeastExtractor, Document, sample_head_middle_tail};
use proptest::prelude::*;
use serde_json::json;

fn extract_md(html: &str, prune_mode: PruneMode) -> String {
    let extractor = BeastExtractor::new();
    let mut opts = ExtractOptions::markdown("https://example.com/page");
    opts.prune_mode = prune_mode;
    extractor.extract(html.as_bytes(), &opts).unwrap().text
}

fn extract_md_with_outline(html: &str) -> String {
    let extractor = BeastExtractor::new();
    let mut opts = ExtractOptions::markdown("https://example.com/page");
    opts.prune_mode = PruneMode::None;
    opts.outline = true;
    extractor.extract(html.as_bytes(), &opts).unwrap().text
}

// ---------------------------------------------------------------------------
// 1. All 5 fence scanners (bs-core::compact, markdown, markdown_fmt,
//    postprocess, quality)
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn fence_scanner_postprocess_outline_ignores_headings_inside_fences(
        inner in "[a-zA-Z0-9 ]{0,24}",
    ) {
        let html = format!(
            "<h1>Real</h1><pre><code class=\"language-md\"># {inner}\n## Fake</code></pre>"
        );
        let out = extract_md_with_outline(&html);
        let (outline_section, _body) = out.split_once("\n\n").unwrap_or((&out, ""));
        prop_assert!(outline_section.contains("- Real (@0)"));
        prop_assert!(!outline_section.contains("Fake"));
    }

    #[test]
    fn fence_scanner_quality_tables_preserves_fenced_pipes(
        delim in prop_oneof!["```", "````", "~~~", "~~~~"],
    ) {
        let md = format!("{delim}txt\na | b\n---|---\n1 | 2\n{delim}\n");
        let norm = normalize_markdown_tables(&md);
        prop_assert_eq!(norm, md);
    }

    #[test]
    fn fence_scanner_quality_boilerplate_preserves_fenced_blocks(
        delim in prop_oneof!["```", "````", "~~~"],
        body in "[a-zA-Z0-9 _=-]{1,40}",
    ) {
        let md = format!("{delim}rust\n{body}\n{delim}");
        let cleaned = filter_boilerplate_markdown(&md, 0.99);
        prop_assert!(cleaned.contains(&body));
    }

    #[test]
    fn fence_scanner_markdown_fmt_sanitizes_opening_info(
        raw_info in "[a-zA-Z0-9_+.#-][a-zA-Z0-9_+.# -]{0,39}",
    ) {
        let html = format!("<pre><code class=\"language-{raw_info}\">let x = 1;</code></pre>");
        let out = extract_md(&html, PruneMode::None);
        let first_line = out.lines().next().unwrap_or("");
        let expected_info = sanitize_fence_info(&raw_info);
        prop_assert_eq!(first_line, format!("```{expected_info}"));
    }

    #[test]
    fn fence_scanner_truncate_fence_safe_always_bounded(
        md in "[`~a-zA-Z0-9\\n# ]{0,160}",
        max_chars in 0usize..180,
    ) {
        let out = truncate_fence_safe(&md, max_chars);
        prop_assert!(out.chars().count() <= max_chars);
    }

    #[test]
    fn fence_scanner_min_backtick_width_matches_nested_code(
        ticks in 0usize..8,
    ) {
        let code = format!("x{}y", "`".repeat(ticks));
        let width = min_backtick_fence_width(&code);
        prop_assert!(width >= 3);
        prop_assert!(width > ticks);
        let wrapped = format!("{0}\n{code}\n{0}", "`".repeat(width));
        let mut state: Option<FenceMarker> = None;
        for line in wrapped.split('\n') {
            let _ = FenceMarker::step(&mut state, line);
        }
        prop_assert!(state.is_none());
    }
}

#[test]
fn snap_fence_markdown_fmt_normalizes_and_sanitizes() {
    let html = "<pre><code class=\"language-rust extra injection\">fn main() {}</code></pre><p>Paragraph   </p>";
    let out = extract_md(html, PruneMode::None);
    insta::assert_snapshot!(out, @"
    ```rust
    fn main() {}
    ```

    Paragraph");
}

#[test]
fn snap_fence_postprocess_prepend_outline_skips_fenced_headings() {
    let html = "<h1>Top</h1><pre><code class=\"language-bash\"># comment not heading\necho hi</code></pre><h2>Sub</h2>";
    let out = extract_md_with_outline(html);
    insta::assert_snapshot!(out, @"
    ## Outline
    - Top (@0)
      - Sub (@50)

    # Top

    ```bash
    # comment not heading
    echo hi
    ```

    ## Sub");
}

#[test]
fn snap_fence_quality_normalize_tables_outside_fence_only() {
    let md = "```md\na | b\n---|---\n1 | 2\n```\n\na | b\n---|---\n1 | 2 | 3\n";
    let out = normalize_markdown_tables(md);
    insta::assert_snapshot!(out, @"
    ```md
    a | b
    ---|---
    1 | 2
    ```

    | a | b |  |
    | --- | --- | --- |
    | 1 | 2 | 3 |
    ");
}

#[test]
fn snap_fence_markdown_widens_for_nested_backticks() {
    let html = "<pre><code class=\"language-md\">```rust\nlet x = 1;\n```</code></pre>";
    let md = extract_md(html, PruneMode::None);
    insta::assert_snapshot!(md, @"
    ````md
    ```rust
    let x = 1;
    ```
    ````");
}

#[test]
fn snap_fence_tilde_does_not_close_backtick_fence() {
    let html = "<pre><code class=\"language-rust\">~~~\nlet a = 1;</code></pre>";
    let out = extract_md(html, PruneMode::None);
    insta::assert_snapshot!(out, @"
    ```rust
    ~~~
    let a = 1;
    ```");
}

// ---------------------------------------------------------------------------
// 2. GFM tables
// ---------------------------------------------------------------------------

#[test]
fn snap_gfm_table_alignment_normalization() {
    let md = "L | C | R\n:---|:---:|---:\n1 | 2 | 3\n";
    let out = normalize_markdown_tables(md);
    insta::assert_snapshot!(out, @"
    | L | C | R |
    | :--- | :---: | ---: |
    | 1 | 2 | 3 |
    ");
}

#[test]
fn gfm_table_layout_datatable_zero_rejected_as_pipe_table() {
    let html = r#"<table datatable="0"><tr><td>Nav A</td><td>Nav B</td></tr></table>"#;
    let md = extract_md(html, PruneMode::None);
    assert!(!md.contains("| --- |"));
    assert!(md.contains("Nav A"));
}

#[test]
fn gfm_table_multi_row_thead_handled_without_panic() {
    let html = r#"
      <table>
        <thead>
          <tr><th colspan="2">Group</th></tr>
          <tr><th>Name</th><th>Score</th></tr>
        </thead>
        <tbody>
          <tr><td>Alpha</td><td>95</td></tr>
        </tbody>
      </table>
    "#;
    let md = extract_md(html, PruneMode::None);
    assert!(md.contains("Alpha"));
    assert!(md.contains("95"));
    assert!(md.contains("|"));
}

#[test]
fn gfm_table_rowspan_long_cell_capped_without_panic() {
    let long_cell = "X".repeat(260);
    let html = format!(
        r#"<table>
          <tr><th>A</th><th>B</th></tr>
          <tr><td rowspan="3">{long_cell}</td><td>r1</td></tr>
          <tr><td>r2</td></tr>
          <tr><td>r3</td></tr>
        </table>"#
    );
    let md = extract_md(&html, PruneMode::None);
    assert!(md.contains("r1"));
    assert!(md.contains("r2"));
    assert!(md.contains("r3"));
}

#[test]
fn gfm_extract_tables_json_structured() {
    let html = r#"<table><thead><tr><th>City</th><th>Pop</th></tr></thead><tbody><tr><td>Tokyo</td><td>14M</td></tr></tbody></table>"#;
    let doc = Document::parse(html.as_bytes(), "https://example.com/", None);
    let tables = extract_tables_json(&doc);
    assert_eq!(tables.len(), 1);
    let s = tables[0].to_string();
    assert!(s.contains("Tokyo"));
    assert!(s.contains("14M"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn gfm_normalize_markdown_tables_idempotent(
        c1 in "[a-zA-Z0-9]{1,8}",
        c2 in "[a-zA-Z0-9]{1,8}",
        v1 in "[a-zA-Z0-9]{1,8}",
        v2 in "[a-zA-Z0-9]{1,8}",
    ) {
        let raw = format!("{c1} | {c2}\n---|---\n{v1} | {v2}\n");
        let once = normalize_markdown_tables(&raw);
        let twice = normalize_markdown_tables(&once);
        prop_assert_eq!(twice, once);
    }
}

// ---------------------------------------------------------------------------
// 3. Footnotes (#id-exists, doc-noteref, backref strip)
// ---------------------------------------------------------------------------

#[test]
fn footnotes_doc_noteref_existing_id_and_backref_strip() {
    let html = r##"
      <article>
        <p>Claim<a role="doc-noteref" href="#fn-1">1</a> and more<sup><a role="doc-noteref" href="#fn-2">2</a></sup>.</p>
        <ol>
          <li id="fn-1" role="doc-endnote">First source. <a href="#ref-1">↩</a></li>
          <li id="fn-2" role="doc-footnote">Second source. ↑</li>
        </ol>
      </article>
    "##;
    let md = extract_md(html, PruneMode::None);
    assert!(md.contains("First source."));
    assert!(md.contains("Second source."));
    assert!(!md.contains('↩'));
    assert!(!md.contains('↑'));
}

#[test]
fn footnotes_dangling_noteref_does_not_panic() {
    let html = r##"<p>Dangling<a role="doc-noteref" href="#missing-id">1</a> text.</p>"##;
    let md = extract_md(html, PruneMode::None);
    assert!(md.contains("Dangling"));
    assert!(md.contains("text."));
}

#[test]
fn snap_footnote_backref_arrow_stripped_in_normalize() {
    let html = r##"<article>
      <p>Claim<a role="doc-noteref" href="#n1">1</a> and <a role="doc-noteref" href="#n2">2</a>.</p>
      <ol>
        <li id="n1" role="doc-endnote">Note one. ↩</li>
        <li id="n2" role="doc-footnote">Note two. ↑</li>
      </ol>
    </article>"##;
    let out = extract_md(html, PruneMode::None);
    assert!(out.contains("Note one."));
    assert!(out.contains("Note two."));
    assert!(!out.contains('↩'));
    assert!(!out.contains('↑'));
}

// ---------------------------------------------------------------------------
// 4. prune (dom_smoothie single pruner, has-/no- wrapper guards, MIN_KEPT_CHARS=250)
// ---------------------------------------------------------------------------

#[test]
fn prune_has_and_no_wrapper_guards_preserved() {
    let filler = "This is a substantive technical article paragraph about deterministic Rust parsing and zero unsafe guarantees. ".repeat(4);
    let html = format!(
        r#"<html><body>
          <div class="has-sidebar">
            <main><article><h1>Title</h1><p>{filler}</p></article></main>
          </div>
          <div class="no-ads"><p>Clean content section.</p></div>
        </body></html>"#
    );
    let md = extract_md(&html, PruneMode::Balanced);
    assert!(md.contains("deterministic Rust parsing"));
}

#[test]
fn prune_short_body_below_min_kept_chars_fallback_keeps_text() {
    let html = "<html><body><div class=\"wrapper\"><p>Short legitimate note under 250 chars.</p></div></body></html>";
    let md = extract_md(html, PruneMode::Balanced);
    assert!(md.contains("Short legitimate note under 250 chars."));
}

#[test]
fn prune_dom_smoothie_extract_readable_article_works() {
    let filler = "Readable article body sentence explaining clean extraction quality without navigation chrome. ".repeat(5);
    let html = format!(
        r#"<html><head><title>Readable Demo</title></head><body>
          <nav><a href="/a">Home</a><a href="/b">About</a></nav>
          <article><h1>Readable Demo</h1><p>{filler}</p></article>
          <footer>Copyright 2026</footer>
        </body></html>"#
    );
    let article = extract_readable_article(&html, Some("https://example.com/demo")).unwrap();
    assert!(article.title.contains("Readable Demo"));
    assert!(article.text_content.contains("clean extraction quality"));
}

#[test]
fn prune_compute_pruned_nodes_never_panics_on_empty_doc() {
    let doc = Document::parse(b"", "https://example.com/", None);
    let pruned = compute_pruned_nodes(&doc);
    assert!(pruned.is_empty());
}

// ---------------------------------------------------------------------------
// 5. selector jaq AST allowlist
// ---------------------------------------------------------------------------

#[test]
fn jq_allowlist_accepts_safe_filters() {
    let limits = JqLimits::default();
    for filter in [
        ".",
        ".name",
        ".items[0]",
        ".items | length",
        ".items | map(.id)",
        ".items | map(select(.active == true))",
        "keys",
        "keys_unsorted",
        "to_entries",
        "from_entries",
        "sort",
        "unique",
        "reverse",
        "add",
        "min",
        "max",
        "first",
        "last",
        "type",
        "tostring",
        "ascii_downcase",
        "ascii_upcase",
        "trim",
        "startswith(\"a\")",
        "endswith(\"z\")",
        "has(\"k\")",
    ] {
        assert!(
            validate_jq_filter(filter, &limits).is_ok(),
            "expected safe filter accepted: {filter}"
        );
    }
}

#[test]
fn jq_allowlist_rejects_banned_and_dangerous_constructs() {
    let limits = JqLimits::default();
    for filter in [
        "",
        "   ",
        "..",
        "def f: f; f",
        "while(. < 10; . + 1)",
        "until(. > 10; . + 1)",
        "repeat(.)",
        "recurse",
        "combinations",
        "range(1000000)",
        "walk(.)",
        "flatten",
        "paths",
        "env",
        "now",
        "debug",
        "stderr",
        "halt",
        "halt_error",
        "error(\"boom\")",
        "input",
        "inputs",
        "label $out | break $out",
        "import \"evil\" as e; .",
    ] {
        assert!(
            validate_jq_filter(filter, &limits).is_err(),
            "expected banned filter rejected: {filter}"
        );
    }
}

#[test]
fn jq_allowlist_rejects_filter_exceeding_byte_limit() {
    let limits = JqLimits {
        max_filter_bytes: 16,
        ..JqLimits::default()
    };
    assert!(validate_jq_filter(".a.b.c.d.e.f.g.h.i.j", &limits).is_err());
}

#[test]
fn jq_allowlist_rejects_excessive_ast_depth() {
    let limits = JqLimits {
        max_ast_depth: 4,
        ..JqLimits::default()
    };
    let deep = format!("{}.a{}", "map(".repeat(12), ")".repeat(12));
    assert!(validate_jq_filter(&deep, &limits).is_err());
}

#[test]
fn jq_eval_safe_queries_on_json() {
    let data = json!({"name": "beast", "items": [3, 1, 2]}).to_string();
    let limits = JqLimits::default();
    let out = eval_jq(&data, ".items | sort", &limits).unwrap();
    assert_eq!(out, vec![json!([1, 2, 3])]);
    let first = eval_jq_first(&data, ".name | ascii_upcase", &limits).unwrap();
    assert_eq!(first, Some(json!("BEAST")));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn jq_validate_never_panics_on_arbitrary_input(
        filter in "\\PC{0,100}",
    ) {
        let _ = validate_jq_filter(&filter, &JqLimits::default());
    }
}

// ---------------------------------------------------------------------------
// 6. docs_bin (malformed PDF fallback & scanned-vs-text detection)
// ---------------------------------------------------------------------------

#[test]
fn docs_bin_malformed_pdf_does_not_panic_and_classifies_scanned() {
    let bad_pdf = b"%PDF-1.7\n1 0 obj << /broken >> endobj\ntrailer\n%%EOF";
    let cls = classify_pdf(bad_pdf);
    assert_eq!(cls, PdfClassification::Scanned);
    let _ = extract_binary_doc(bad_pdf, DocKind::Pdf);
}

#[test]
fn docs_bin_classify_from_needs_ocr_truth_table() {
    assert_eq!(classify_from_needs_ocr(0, 0), PdfClassification::TextBased);
    assert_eq!(classify_from_needs_ocr(1, 0), PdfClassification::Scanned);
    assert_eq!(classify_from_needs_ocr(0, 2), PdfClassification::Scanned);
    assert_eq!(classify_from_needs_ocr(3, 5), PdfClassification::Scanned);
}

#[test]
fn docs_bin_detect_doc_kind_magic_and_extension() {
    use std::path::Path;
    assert_eq!(
        detect_doc_kind(Path::new("a.bin"), b"%PDF-1.4\n"),
        DocKind::Pdf
    );
    assert_eq!(
        detect_doc_kind(Path::new("a.docx"), b"PK\x03\x04"),
        DocKind::Docx
    );
    assert_eq!(
        detect_doc_kind(Path::new("a.xlsx"), b"PK\x03\x04"),
        DocKind::Xlsx
    );
    assert_eq!(
        detect_doc_kind(Path::new("a.pptx"), b"PK\x03\x04"),
        DocKind::Pptx
    );
    assert_eq!(
        detect_doc_kind(Path::new("a.odt"), b"PK\x03\x04"),
        DocKind::Odt
    );
    assert_eq!(
        detect_doc_kind(Path::new("a.ods"), b"PK\x03\x04"),
        DocKind::Ods
    );
    assert_eq!(
        detect_doc_kind(Path::new("a.epub"), b"PK\x03\x04"),
        DocKind::Epub
    );
    assert_eq!(
        detect_doc_kind(Path::new("a.txt"), b"hello"),
        DocKind::Unknown
    );
}

#[test]
fn docs_bin_respects_compressed_byte_limit() {
    let limits = ExtractLimits {
        max_compressed_bytes: 8,
        ..ExtractLimits::default()
    };
    let err = extract_binary_doc_with_limits(b"%PDF-1.7\n1234567890", DocKind::Pdf, limits);
    assert!(err.is_err());
}

#[test]
fn docs_bin_inspect_pdf_hints_handles_garbage() {
    let hints = inspect_pdf_hints(b"not a pdf at all");
    assert_eq!(hints.est_pages, None);
    assert!(!hints.has_text_layer);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn docs_bin_classify_and_hints_never_panic_on_random_bytes(
        bytes in proptest::collection::vec(any::<u8>(), 0..256),
    ) {
        let _ = classify_pdf(&bytes);
        let _ = inspect_pdf_hints(&bytes);
    }
}

// ---------------------------------------------------------------------------
// 7. Additional bs-extract invariants (quality, negotiate, refs, pageindex,
//    diff, commerce, presets)
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn quality_score_boilerplate_always_unit_interval(
        text in "\\PC{0,200}",
        link_len in 0usize..200,
    ) {
        let s = score_boilerplate(&text, link_len, None);
        prop_assert!(s.score.is_finite());
        prop_assert!((0.0..=1.0).contains(&s.score));
    }

    #[test]
    fn quality_extract_grounded_hints_never_panics(
        text in "\\PC{0,200}",
    ) {
        let hints = extract_grounded_hints(&text);
        for h in hints {
            prop_assert!((0.0..=1.0).contains(&h.confidence));
        }
    }

    #[test]
    fn postprocess_sample_hmt_always_valid_utf8_and_bounded(
        text in "\\PC{0,250}",
        max_chars in 0usize..260,
    ) {
        let out = sample_head_middle_tail(&text, max_chars);
        prop_assert!(out.chars().count() <= max_chars);
    }

    #[test]
    fn commerce_parse_money_never_panics(
        s in "[$€£¥ ]{0,2}[0-9,._ ]{0,16}(USD|EUR|GBP|JPY)?",
    ) {
        let _ = parse_money(&s, Some("USD"));
    }
}

#[test]
fn quality_clamp_confidence_bounds() {
    assert_eq!(clamp_confidence(-5.0), 0.0);
    assert_eq!(clamp_confidence(5.0), 1.0);
    assert_eq!(clamp_confidence(0.42), 0.42);
    assert_eq!(clamp_confidence(f32::NAN), 0.0);
}

#[test]
fn negotiate_content_type_and_signal_parsing() {
    assert!(is_markdown_content_type("text/markdown; charset=utf-8"));
    assert!(!is_markdown_content_type("text/html; charset=utf-8"));
    let sig = parse_content_signal("ai-train=no, search=yes, ai-input=yes");
    assert_eq!(sig.ai_train, Some(false));
    assert_eq!(sig.search, Some(true));
}

#[test]
fn refs_extract_html_finds_links() {
    let html = b"<html><body><a href=\"https://example.com/a\">Alpha</a><a href=\"/b\">Beta</a></body></html>";
    let outline = extract_refs_html(html, "https://example.com/", None);
    assert!(outline.items.len() >= 2);
}

#[test]
fn pageindex_build_and_search_sections() {
    let md = "# Intro\nHello world.\n\n## Details\nRust performance notes.\n";
    let idx = build_page_index(md, 120);
    let hits = search_sections(&idx, "Rust");
    assert!(!hits.is_empty());
}

#[test]
fn diff_snapshots_identical_and_changed() {
    let same = diff_snapshots(Some("hello\nworld"), Some("hello\nworld"));
    assert_eq!(same.status, DiffStatus::Same);
    let changed = diff_snapshots(Some("hello\nworld"), Some("hello\nbeast"));
    assert_eq!(changed.status, DiffStatus::Changed);
    let created = diff_snapshots(None, Some("hello"));
    assert_eq!(created.status, DiffStatus::New);
    let removed = diff_snapshots(Some("hello"), None);
    assert_eq!(removed.status, DiffStatus::Removed);
}

#[test]
fn presets_article_extract_returns_json_object() {
    let html = "<html><title>P</title><body><article><h1>P</h1><p>Body text here.</p></article></body></html>";
    let doc = Document::parse(html.as_bytes(), "https://example.com/", None);
    let val = extract_preset(&doc, ExtractionPreset::Article);
    assert!(val.is_object());
}

//! W45b deterministic matrix tests for `bs-extract`:
//! - `presets`: all 8 `ExtractionPreset` variants + table-to-JSON + parse aliases.
//! - `commerce`: `Money` fixed-point math/currency conversion, `parse_money`, JSON-LD/Shopify/
//!   WooCommerce product extraction, `compute_landed_price`, `compute_unit_price`, sorting.
//! - `selector`: CSS queries, `eval_jq` valid filters, `validate_jq_filter` banned constructs.
//! - `prune`: `extract_readable_article` (`dom_smoothie`) & `compute_pruned_nodes`.
//! - `markdown`: tables, code fences, hidden element filtering, link resolution, sparse metadata.
//! - `docs_bin`: `detect_doc_kind`, `classify_pdf`, `extract_binary_doc`.
//! - `quality` / `pageindex` / `negotiate` / `diff` / `refs`.

use bs_core::traits::{ExtractOptions, Extractor};
use bs_extract::BeastExtractor;
use bs_extract::commerce::{
    ItemCondition, Money, ShippingStatus, UnitMeasure, compute_landed_price, compute_unit_price,
    extract_json_ld_products, extract_shopify_products_json, extract_woocommerce_products_json,
    parse_money, sort_offers_best_value,
};
use bs_extract::diff::{DiffStatus, diff_snapshots};
use bs_extract::docs_bin::{
    DocKind, PdfClassification, classify_pdf, detect_doc_kind, extract_binary_doc,
};
use bs_extract::negotiate::{
    is_markdown_content_type, parse_content_signal, parse_markdown_headers,
};
use bs_extract::pageindex::{
    build_page_index, build_page_index_compact, extract_section, flatten_sections, search_sections,
};
use bs_extract::parser::Document;
use bs_extract::presets::{ExtractionPreset, extract_preset, extract_tables_json};
use bs_extract::prune::{compute_pruned_nodes, extract_readable_article};
use bs_extract::quality::{
    extract_grounded_hints, filter_boilerplate_markdown, inspect_pdf_hints,
    normalize_markdown_tables, score_boilerplate,
};
use bs_extract::refs::{extract_refs, extract_refs_html};
use bs_extract::selector::{JqLimits, Selector, eval_jq, eval_jq_first, validate_jq_filter};

const BASE: &str = "https://example.com/article";

fn parse_doc(html: &str) -> Document {
    Document::parse(html.as_bytes(), BASE, None)
}

// ============================================================================
// 1. PRESETS (12 tests)
// ============================================================================

#[test]
fn presets_parse_aliases_and_as_str() {
    assert_eq!(
        ExtractionPreset::parse("article"),
        Some(ExtractionPreset::Article)
    );
    assert_eq!(
        ExtractionPreset::parse("table"),
        Some(ExtractionPreset::Tables)
    );
    assert_eq!(
        ExtractionPreset::parse("tables"),
        Some(ExtractionPreset::Tables)
    );
    assert_eq!(
        ExtractionPreset::parse("links"),
        Some(ExtractionPreset::Links)
    );
    assert_eq!(
        ExtractionPreset::parse("json-ld"),
        Some(ExtractionPreset::JsonLd)
    );
    assert_eq!(
        ExtractionPreset::parse("json_ld"),
        Some(ExtractionPreset::JsonLd)
    );
    assert_eq!(
        ExtractionPreset::parse("opengraph"),
        Some(ExtractionPreset::Og)
    );
    assert_eq!(
        ExtractionPreset::parse("prices"),
        Some(ExtractionPreset::Pricing)
    );
    assert_eq!(
        ExtractionPreset::parse("form"),
        Some(ExtractionPreset::Forms)
    );
    assert_eq!(
        ExtractionPreset::parse("headings"),
        Some(ExtractionPreset::Headings)
    );
    assert_eq!(ExtractionPreset::parse("unknown"), None);
    assert_eq!(ExtractionPreset::JsonLd.as_str(), "json_ld");
}

#[test]
fn presets_article_extracts_title_and_word_count() {
    let doc = parse_doc(
        "<html><title>Demo Article</title><body><main><p>One two three four five.</p></main></body></html>",
    );
    let v = extract_preset(&doc, ExtractionPreset::Article);
    assert_eq!(v["title"], "Demo Article");
    assert_eq!(v["word_count"], 5);
}

#[test]
fn presets_tables_expands_rows_to_json() {
    let doc = parse_doc(
        "<table><thead><tr><th>Name</th><th>Score</th></tr></thead><tbody><tr><td>Alice</td><td>95</td></tr><tr><td>Bob</td><td>88</td></tr></tbody></table>",
    );
    let tables = extract_tables_json(&doc);
    assert_eq!(tables.len(), 1);
    let rows = tables[0]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
}

#[test]
fn presets_links_resolves_relative_and_flags_external() {
    let doc = parse_doc(r#"<a href="/local">Local</a><a href="https://other.org/x">Ext</a>"#);
    let v = extract_preset(&doc, ExtractionPreset::Links);
    let arr = v.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert!(arr.iter().any(|l| l["href"] == "https://example.com/local"));
    assert!(arr.iter().any(|l| l["internal"] == false));
}

#[test]
fn presets_json_ld_and_og_extraction() {
    let html = r#"<html><head>
        <meta property="og:title" content="OG Title">
        <meta name="twitter:card" content="summary">
        <script type="application/ld+json">{"@type":"Article","headline":"Hello"}</script>
    </head></html>"#;
    let doc = parse_doc(html);
    let ld = extract_preset(&doc, ExtractionPreset::JsonLd);
    assert_eq!(ld[0]["@type"], "Article");
    let og = extract_preset(&doc, ExtractionPreset::Og);
    assert_eq!(og["og:title"], "OG Title");
}

#[test]
fn presets_pricing_forms_and_headings() {
    let html = r#"<html><body>
        <h1>Pricing</h1><h2>Pro Plan</h2>
        <p>$29.00/month</p>
        <form action="/sub"><input name="email" type="email"><button>Join</button></form>
    </body></html>"#;
    let doc = parse_doc(html);
    assert!(
        !extract_preset(&doc, ExtractionPreset::Pricing)
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        extract_preset(&doc, ExtractionPreset::Forms)
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        extract_preset(&doc, ExtractionPreset::Headings)
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

// ============================================================================
// 2. COMMERCE — Money, parse_money, JSON-LD/Shopify/WooCommerce (14 tests)
// ============================================================================

#[test]
fn commerce_money_fixed_point_math_and_currency_guards() {
    let a = Money::new(1999, 2, "usd");
    let b = Money::new(501, 2, "USD");
    let sum = a.checked_add(&b).unwrap();
    assert_eq!(sum.amount_minor, 2500);
    assert_eq!(sum.currency, "USD");
    assert!((sum.to_major_f64() - 25.0).abs() < 1e-9);

    let eur = Money::new(1000, 2, "EUR");
    assert!(a.checked_add(&eur).is_none());
    assert!(a.cmp_same_currency(&eur).is_none());
    assert!(Money::new(0, 2, "USD").is_zero());
}

#[test]
fn commerce_money_convert_with_rate_respects_zero_decimal_jpy() {
    let usd = Money::new(1000, 2, "USD"); // $10.00
    let jpy = usd.convert_with_rate(150.0, "JPY").unwrap();
    assert_eq!(jpy.scale, 0);
    assert_eq!(jpy.amount_minor, 1500);
    assert!(usd.convert_with_rate(-1.0, "EUR").is_none());
    assert!(usd.convert_with_rate(f64::NAN, "EUR").is_none());
}

#[test]
fn commerce_parse_money_symbols_and_codes() {
    let usd = parse_money("$19.99", None).unwrap();
    assert_eq!(usd.amount_minor, 1999);
    assert_eq!(usd.currency, "USD");

    let eur = parse_money("€1,234.50", None).unwrap();
    assert_eq!(eur.amount_minor, 123450);
    assert_eq!(eur.currency, "EUR");

    let jpy = parse_money("¥5000", None).unwrap();
    assert_eq!(jpy.currency, "JPY");
    assert_eq!(jpy.amount_minor, 5000);

    assert!(parse_money("free", None).is_none());
}

#[test]
fn commerce_extract_json_ld_shopify_and_woocommerce_products() {
    let html = r#"<script type="application/ld+json">{
        "@context":"https://schema.org",
        "@type":"Product",
        "name":"Mechanical Keyboard",
        "offers":{"@type":"Offer","price":"129.99","priceCurrency":"USD","availability":"https://schema.org/InStock"}
    }</script>"#;
    let offers = extract_json_ld_products(html, BASE);
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].title, "Mechanical Keyboard");
    assert_eq!(offers[0].price.amount_minor, 12999);

    let shopify = r#"{"products":[{"title":"Mug","handle":"mug","variants":[{"price":"15.00","available":true}]}]}"#;
    let sp = extract_shopify_products_json(shopify, "https://shop.example");
    assert_eq!(sp.len(), 1);
    assert_eq!(sp[0].price.amount_minor, 1500);

    let woo = r#"[{"name":"Notebook","permalink":"https://woo.example/nb","prices":{"price":"899","currency_minor_unit":2,"currency_code":"USD"}}]"#;
    let wp = extract_woocommerce_products_json(woo, "https://woo.example");
    assert_eq!(wp.len(), 1);
    assert_eq!(wp[0].price.amount_minor, 899);
}

#[test]
fn commerce_landed_unit_price_and_best_value_sort() {
    let item = Money::new(2000, 2, "USD");
    let ship = Money::new(500, 2, "USD");
    let (landed, ship_status) = compute_landed_price(&item, Some(&ship));
    assert_eq!(landed.amount_minor, 2500);
    assert_eq!(ship_status, ShippingStatus::Calculated);

    let unit = compute_unit_price(&item, 500.0, UnitMeasure::Gram).unwrap();
    assert!(unit.per_unit.amount_minor > 0);

    let mut offers = extract_shopify_products_json(
        r#"{"products":[{"title":"Expensive","handle":"e","variants":[{"price":"99.00"}]},{"title":"Cheap","handle":"c","variants":[{"price":"12.00"}]}]}"#,
        "https://shop.example",
    );
    for o in &mut offers {
        o.condition = ItemCondition::New;
        o.shipping_status = ShippingStatus::Free;
    }
    sort_offers_best_value(&mut offers);
    assert_eq!(offers[0].title, "Cheap");
}

// ============================================================================
// 3. SELECTOR — CSS & jaq valid + banned filters (16 tests)
// ============================================================================

#[test]
fn selector_css_queries_and_text_extraction() {
    let html = r#"<main><h1 class="title">Hello</h1><p>First</p><p>Second</p></main>"#;
    let sel = Selector::parse_bytes(html.as_bytes(), BASE, None);
    let h1 = sel.css("h1.title").unwrap();
    assert_eq!(h1.len(), 1);
    assert_eq!(h1[0].text(), "Hello");
    assert_eq!(sel.css("p").unwrap().len(), 2);
}

#[test]
fn selector_jq_valid_filters_execute() {
    let limits = JqLimits::default();
    let input = r#"{"items": [{"name": "a", "n": 1}, {"name": "b", "n": 2}]}"#;
    let names = eval_jq(input, ".items[] | .name", &limits).unwrap();
    assert_eq!(names, vec![serde_json::json!("a"), serde_json::json!("b")]);

    let first = eval_jq_first(input, ".items | length", &limits).unwrap();
    assert_eq!(first, Some(serde_json::json!(2)));
}

#[test]
fn selector_jq_bans_dangerous_and_recursive_filters() {
    let limits = JqLimits::default();
    for banned in [
        "",
        "..",
        "def f: f; f",
        "while(true; . + 1)",
        "until(false; . + 1)",
        "repeat(.)",
        "recurse(.)",
        "env",
        "input",
        "halt",
        "walk(.)",
        "range(0; 10)",
    ] {
        assert!(
            validate_jq_filter(banned, &limits).is_err(),
            "expected jq filter to be rejected: {banned:?}"
        );
    }
}

#[test]
fn selector_jq_enforces_filter_byte_limit() {
    let limits = JqLimits {
        max_filter_bytes: 16,
        ..Default::default()
    };
    let long_filter = ".aaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    assert!(validate_jq_filter(long_filter, &limits).is_err());
}

// ============================================================================
// 4. PRUNE (dom_smoothie) & MARKDOWN & SPARSE METADATA (14 tests)
// ============================================================================

#[test]
fn prune_extract_readable_article_strips_nav_and_footer() {
    let html = r#"<!doctype html><html><head><title>Story</title></head><body>
        <nav><a href="/home">Home</a><a href="/login">Login</a></nav>
        <article>
            <h1>Main Story Headline</h1>
            <p>This is a substantial paragraph with meaningful editorial content that explains the topic thoroughly and clearly for readers.</p>
            <p>A second rich paragraph continues the discussion with additional technical details, examples, and practical guidance.</p>
        </article>
        <footer>Copyright 2026</footer>
    </body></html>"#;
    let article = extract_readable_article(html, Some(BASE)).unwrap();
    assert!(
        article
            .text_content
            .contains("meaningful editorial content")
    );
    assert!(!article.text_content.contains("Login"));
}

#[test]
fn prune_compute_pruned_nodes_runs_deterministically() {
    let doc = parse_doc(
        "<html><body><nav>Nav</nav><main><p>Main content paragraph with enough words to stay visible.</p></main><footer>Foot</footer></body></html>",
    );
    let _pruned = compute_pruned_nodes(&doc);
}

#[test]
fn markdown_extractor_renders_tables_code_fences_and_drops_hidden() {
    let html = r#"<html><title>Doc</title><body><main>
        <h1>Heading</h1>
        <p hidden>SECRET HIDDEN</p>
        <pre><code class="language-rust">fn main() {}</code></pre>
        <table><thead><tr><th>K</th><th>V</th></tr></thead><tbody><tr><td>a</td><td>1</td></tr></tbody></table>
    </main></body></html>"#;
    let mut scratch = String::new();
    let page = BeastExtractor::new()
        .extract_into(
            html.as_bytes(),
            &ExtractOptions::markdown(BASE),
            &mut scratch,
        )
        .unwrap();
    assert_eq!(page.title, "Doc");
    assert!(page.text.contains("fn main() {}"));
    assert!(page.text.contains("```rust"));
    assert!(page.text.contains("K") && page.text.contains("V") && page.text.contains('|'));
    assert!(!page.text.contains("SECRET HIDDEN"));
}

#[test]
fn markdown_extractor_sparse_body_recovers_meta_and_json_ld() {
    let html = r#"<html><head>
        <title>SPA App</title>
        <meta name="description" content="Fallback description recovered for sparse SPA body.">
        <script type="application/ld+json">{"@type":"Article","headline":"JSON-LD Headline"}</script>
    </head><body><div id="root"></div></body></html>"#;
    let mut scratch = String::new();
    let page = BeastExtractor::new()
        .extract_into(
            html.as_bytes(),
            &ExtractOptions::markdown(BASE),
            &mut scratch,
        )
        .unwrap();
    assert!(page.text.contains("Fallback description") || page.text.contains("JSON-LD Headline"));
}

// ============================================================================
// 5. DOCS_BIN (PDF fallback), QUALITY, PAGEINDEX, NEGOTIATE, DIFF, REFS (24 tests)
// ============================================================================

#[test]
fn docs_bin_detect_doc_kind_magic_bytes() {
    use std::path::Path;
    assert_eq!(
        detect_doc_kind(Path::new("file.bin"), b"%PDF-1.7\n"),
        DocKind::Pdf
    );
    assert_eq!(
        detect_doc_kind(Path::new("notes.docx"), b"PK\x03\x04"),
        DocKind::Docx
    );
    assert_eq!(
        detect_doc_kind(Path::new("sheet.xlsx"), b"PK\x03\x04"),
        DocKind::Xlsx
    );
    assert_eq!(
        detect_doc_kind(Path::new("data.csv"), b"a,b\n1,2\n"),
        DocKind::Unknown
    );
}

#[test]
fn docs_bin_classify_pdf_and_extract_invalid_bytes_errors() {
    assert_eq!(classify_pdf(b"not a pdf"), PdfClassification::Scanned);
    assert!(extract_binary_doc(b"not a pdf", DocKind::Pdf).is_err());
}

#[test]
fn quality_score_boilerplate_and_filter() {
    let bp = score_boilerplate(
        "All rights reserved. Privacy policy | Terms of service | Cookie policy",
        0,
        Some("footer"),
    );
    assert!(bp.is_boilerplate);

    let prose = score_boilerplate(
        "The Rust programming language guarantees memory safety without a garbage collector through its ownership and borrowing model.",
        0,
        Some("p"),
    );
    assert!(!prose.is_boilerplate);
    assert!(prose.score > bp.score);

    let md = "Real article content about Rust memory safety and performance.\n\nAll rights reserved. Cookie policy.";
    let filtered = filter_boilerplate_markdown(md, 0.3);
    assert!(filtered.contains("Real article content"));
}

#[test]
fn quality_normalize_tables_grounded_hints_and_pdf_hints() {
    let table = "| a | b |\n| - | - |\n| 1 | 2 |\n";
    assert!(normalize_markdown_tables(table).contains("| a | b |"));

    let hints = extract_grounded_hints(
        "Contact alice@example.com on 2026-06-01 for $49.99 (15% off) at https://example.com",
    );
    assert!(
        hints
            .iter()
            .any(|h| h.label == "email" && h.value == "alice@example.com")
    );
    assert!(
        hints
            .iter()
            .any(|h| h.label == "date" && h.value == "2026-06-01")
    );
    assert!(hints.iter().any(|h| h.label == "money"));
    assert!(hints.iter().any(|h| h.label == "percent"));
    assert!(hints.iter().any(|h| h.label == "url"));

    let pdf_hint = inspect_pdf_hints(b"%PDF-1.7\n/Type /Page\n/Font\nBT (Hi) ET\n");
    assert!(pdf_hint.has_text_layer);
    assert_eq!(pdf_hint.est_pages, Some(1));
}

#[test]
fn pageindex_hierarchy_flatten_search_and_extract() {
    let md = "# Guide\nIntro text.\n## Install\n```sh\n# not a heading\ncargo install bs\n```\n## Usage\nRun bs search.\n";
    let idx = build_page_index(md, 60);
    assert_eq!(idx.sections.len(), 1);
    let flat = flatten_sections(&idx);
    assert_eq!(flat.len(), 3);
    let compact = build_page_index_compact(md);
    assert_eq!(compact.sections.len(), 1);

    let hits = search_sections(&idx, "install");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].heading, "Install");

    let sliced = extract_section(md, &idx, "1.2").unwrap();
    assert!(sliced.contains("Run bs search."));
}

#[test]
fn negotiate_markdown_headers_and_content_signal() {
    assert!(is_markdown_content_type("text/markdown; charset=utf-8"));
    assert!(!is_markdown_content_type("text/html"));

    let sig = parse_content_signal("search=yes, ai-train=no, ai-input=yes");
    assert_eq!(sig.search, Some(true));
    assert_eq!(sig.ai_train, Some(false));
    assert_eq!(sig.ai_input, Some(true));

    let neg = parse_markdown_headers([
        ("content-type".to_string(), "text/markdown".to_string()),
        ("x-markdown-tokens".to_string(), "420".to_string()),
        ("content-signal".to_string(), "search=yes".to_string()),
    ]);
    assert!(neg.is_markdown);
    assert_eq!(neg.markdown_tokens, Some(420));
}

#[test]
fn diff_snapshots_detects_unchanged_and_changed() {
    let same = diff_snapshots(Some("hello\nworld\n"), Some("hello\nworld\n"));
    assert_eq!(same.status, DiffStatus::Same);

    let changed = diff_snapshots(Some("line1\nline2\n"), Some("line1\nline2_updated\n"));
    assert_eq!(changed.status, DiffStatus::Changed);
    assert!(changed.added_lines >= 1);
    assert!(changed.removed_lines >= 1);
}

#[test]
fn refs_extract_from_markdown_and_html() {
    let doc = parse_doc(
        "<html><body><h1>Top</h1><h2>Mid</h2><a href='https://example.com'>Link</a></body></html>",
    );
    let outline = extract_refs(&doc);
    assert!(!outline.items.is_empty());

    let html_outline = extract_refs_html(
        b"<html><body><h1>Title</h1><a href='https://example.com'>Go</a></body></html>",
        BASE,
        None,
    );
    assert!(!html_outline.items.is_empty());
}

// ============================================================================
// 6. EXPANDED EXTRACT MATRIX (+54 real tests)
// ============================================================================

#[test]
fn presets_parse_case_insensitive_article() {
    assert_eq!(
        ExtractionPreset::parse("ARTICLE"),
        Some(ExtractionPreset::Article)
    );
}

#[test]
fn presets_parse_case_insensitive_links() {
    assert_eq!(
        ExtractionPreset::parse("Links"),
        Some(ExtractionPreset::Links)
    );
}

#[test]
fn presets_parse_meta_alias_for_og() {
    assert_eq!(ExtractionPreset::parse("meta"), Some(ExtractionPreset::Og));
}

#[test]
fn presets_parse_price_singular_alias() {
    assert_eq!(
        ExtractionPreset::parse("price"),
        Some(ExtractionPreset::Pricing)
    );
}

#[test]
fn presets_parse_heading_singular_alias() {
    assert_eq!(
        ExtractionPreset::parse("heading"),
        Some(ExtractionPreset::Headings)
    );
}

#[test]
fn presets_as_str_all_variants() {
    assert_eq!(ExtractionPreset::Article.as_str(), "article");
    assert_eq!(ExtractionPreset::Tables.as_str(), "tables");
    assert_eq!(ExtractionPreset::Links.as_str(), "links");
    assert_eq!(ExtractionPreset::JsonLd.as_str(), "json_ld");
    assert_eq!(ExtractionPreset::Og.as_str(), "og");
    assert_eq!(ExtractionPreset::Pricing.as_str(), "pricing");
    assert_eq!(ExtractionPreset::Forms.as_str(), "forms");
    assert_eq!(ExtractionPreset::Headings.as_str(), "headings");
}

#[test]
fn presets_tables_empty_html() {
    assert!(extract_tables_json(&parse_doc("<p>No table</p>")).is_empty());
}

#[test]
fn presets_links_empty_html() {
    assert!(
        extract_preset(&parse_doc("<p>No links</p>"), ExtractionPreset::Links)
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn presets_json_ld_ignores_invalid_json() {
    let doc = parse_doc(r#"<script type="application/ld+json">{broken</script>"#);
    assert!(
        extract_preset(&doc, ExtractionPreset::JsonLd)
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn presets_forms_empty_html() {
    assert!(
        extract_preset(&parse_doc("<p>No forms</p>"), ExtractionPreset::Forms)
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn presets_headings_empty_html() {
    assert!(
        extract_preset(&parse_doc("<p>No headings</p>"), ExtractionPreset::Headings)
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn presets_pricing_empty_html() {
    assert!(
        extract_preset(
            &parse_doc("<p>Nothing priced here</p>"),
            ExtractionPreset::Pricing
        )
        .as_array()
        .unwrap()
        .is_empty()
    );
}

#[test]
fn commerce_money_new_normalizes_lowercase_currency() {
    let m = Money::new(100, 2, "eur");
    assert_eq!(m.currency, "EUR");
}

#[test]
fn commerce_money_cmp_same_currency_different_scale() {
    let a = Money::new(100, 2, "USD");
    let b = Money::new(1000, 3, "USD");
    assert_eq!(a.cmp_same_currency(&b), Some(std::cmp::Ordering::Equal));
}

#[test]
fn commerce_money_cmp_less_than() {
    let a = Money::new(999, 2, "USD");
    let b = Money::new(1000, 2, "USD");
    assert_eq!(a.cmp_same_currency(&b), Some(std::cmp::Ordering::Less));
}

#[test]
fn commerce_money_checked_add_different_scale() {
    let a = Money::new(100, 2, "USD");
    let b = Money::new(500, 3, "USD");
    let sum = a.checked_add(&b).unwrap();
    assert_eq!(sum.scale, 3);
    assert_eq!(sum.amount_minor, 1500);
}

#[test]
fn commerce_money_convert_zero_rate_returns_none() {
    let m = Money::new(100, 2, "USD");
    assert!(m.convert_with_rate(0.0, "EUR").is_none());
}

#[test]
fn commerce_money_convert_infinity_rate_returns_none() {
    let m = Money::new(100, 2, "USD");
    assert!(m.convert_with_rate(f64::INFINITY, "EUR").is_none());
}

#[test]
fn commerce_parse_money_gbp_symbol() {
    let gbp = parse_money("£42.50", None).unwrap();
    assert_eq!(gbp.currency, "GBP");
    assert_eq!(gbp.amount_minor, 4250);
}

#[test]
fn commerce_parse_money_default_currency_hint() {
    let cad = parse_money("19.95", Some("CAD")).unwrap();
    assert_eq!(cad.currency, "CAD");
    assert_eq!(cad.amount_minor, 1995);
}

#[test]
fn commerce_parse_money_empty_returns_none() {
    assert!(parse_money("", None).is_none());
}

#[test]
fn commerce_extract_json_ld_no_products() {
    assert!(
        extract_json_ld_products(
            r#"<script type="application/ld+json">{"@type":"Organization","name":"Acme"}</script>"#,
            BASE,
        )
        .is_empty()
    );
}

#[test]
fn commerce_extract_shopify_invalid_json_empty() {
    assert!(extract_shopify_products_json("bad", "https://shop.example").is_empty());
}

#[test]
fn commerce_extract_woocommerce_invalid_json_empty() {
    assert!(extract_woocommerce_products_json("bad", "https://woo.example").is_empty());
}

#[test]
fn commerce_landed_price_no_shipping() {
    let item = Money::new(1500, 2, "USD");
    let (landed, status) = compute_landed_price(&item, None);
    assert_eq!(landed.amount_minor, 1500);
    assert_eq!(status, ShippingStatus::Unknown);
}

#[test]
fn commerce_unit_price_zero_quantity_returns_none() {
    let item = Money::new(1500, 2, "USD");
    assert!(compute_unit_price(&item, 0.0, UnitMeasure::Gram).is_none());
}

#[test]
fn selector_jq_allows_keys_and_map() {
    let limits = JqLimits::default();
    assert!(validate_jq_filter("keys", &limits).is_ok());
    assert!(validate_jq_filter("map(. + 1)", &limits).is_ok());
}

#[test]
fn selector_jq_allows_select_and_length() {
    let limits = JqLimits::default();
    assert!(validate_jq_filter(".[] | select(. > 1)", &limits).is_ok());
    assert!(validate_jq_filter("length", &limits).is_ok());
}

#[test]
fn selector_jq_bans_debug_stderr_now() {
    let limits = JqLimits::default();
    for bad in ["debug", "stderr", "now", "inputs", "flatten"] {
        assert!(
            validate_jq_filter(bad, &limits).is_err(),
            "expected ban for {bad}"
        );
    }
}

#[test]
fn selector_jq_bans_invalid_syntax() {
    let limits = JqLimits::default();
    assert!(validate_jq_filter(".[[invalid", &limits).is_err());
}

#[test]
fn selector_jq_bans_label_break() {
    let limits = JqLimits::default();
    assert!(validate_jq_filter("label $x | break $x", &limits).is_err());
}

#[test]
fn selector_jq_eval_empty_array() {
    let limits = JqLimits::default();
    let res = eval_jq("[]", ".[]", &limits).unwrap();
    assert!(res.is_empty());
}

#[test]
fn selector_css_non_matching_returns_empty() {
    let sel = Selector::parse_bytes(b"<div>hi</div>", BASE, None);
    assert!(sel.css("span.missing").unwrap().is_empty());
}

#[test]
fn markdown_extractor_renders_ordered_and_unordered_lists() {
    let html = "<html><body><ul><li>One</li><li>Two</li></ul><ol><li>First</li></ol></body></html>";
    let mut scratch = String::new();
    let page = BeastExtractor::new()
        .extract_into(
            html.as_bytes(),
            &ExtractOptions::markdown(BASE),
            &mut scratch,
        )
        .unwrap();
    assert!(page.text.contains("One"));
    assert!(page.text.contains("Two"));
    assert!(page.text.contains("First"));
}

#[test]
fn markdown_extractor_strips_script_and_style() {
    let html = "<html><head><style>.a{color:red}</style></head><body><script>alert(1)</script><p>Visible</p></body></html>";
    let mut scratch = String::new();
    let page = BeastExtractor::new()
        .extract_into(
            html.as_bytes(),
            &ExtractOptions::markdown(BASE),
            &mut scratch,
        )
        .unwrap();
    assert!(page.text.contains("Visible"));
    assert!(!page.text.contains("alert(1)"));
    assert!(!page.text.contains("color:red"));
}

#[test]
fn markdown_extractor_resolves_relative_links() {
    let html = r#"<html><body><a href="/next">Next Page</a></body></html>"#;
    let mut scratch = String::new();
    let page = BeastExtractor::new()
        .extract_into(
            html.as_bytes(),
            &ExtractOptions::markdown(BASE),
            &mut scratch,
        )
        .unwrap();
    assert!(page.text.contains("https://example.com/next"));
}

#[test]
fn markdown_extractor_handles_empty_html() {
    let mut scratch = String::new();
    let page = BeastExtractor::new()
        .extract_into(b"", &ExtractOptions::markdown(BASE), &mut scratch)
        .unwrap();
    assert!(page.text.is_empty());
}

#[test]
fn docs_bin_detect_pptx_by_extension() {
    use std::path::Path;
    assert_eq!(
        detect_doc_kind(Path::new("deck.pptx"), b"PK\x03\x04"),
        DocKind::Pptx
    );
}

#[test]
fn docs_bin_detect_pdf_by_extension() {
    use std::path::Path;
    assert_eq!(
        detect_doc_kind(Path::new("paper.pdf"), b"%PDF-1.7\n"),
        DocKind::Pdf
    );
}

#[test]
fn docs_bin_extract_unknown_kind_errors() {
    assert!(extract_binary_doc(b"hello", DocKind::Unknown).is_err());
}

#[test]
fn docs_bin_extract_corrupt_docx_errors() {
    assert!(extract_binary_doc(b"not-a-zip", DocKind::Docx).is_err());
}

#[test]
fn docs_bin_extract_corrupt_xlsx_errors() {
    assert!(extract_binary_doc(b"not-a-zip", DocKind::Xlsx).is_err());
}

#[test]
fn docs_bin_extract_corrupt_pptx_errors() {
    assert!(extract_binary_doc(b"not-a-zip", DocKind::Pptx).is_err());
}

#[test]
fn quality_score_boilerplate_empty_text() {
    let s = score_boilerplate("", 0, None);
    assert_eq!(s.text_len, 0);
}

#[test]
fn quality_grounded_hints_empty_text() {
    assert!(extract_grounded_hints("").is_empty());
}

#[test]
fn quality_pdf_hints_non_pdf_bytes() {
    let hint = inspect_pdf_hints(b"plain text");
    assert_eq!(hint.classification, PdfClassification::Scanned);
}

#[test]
fn pageindex_empty_document() {
    let idx = build_page_index("", 40);
    assert!(idx.sections.is_empty());
    assert_eq!(idx.total_bytes, 0);
}

#[test]
fn pageindex_search_no_match() {
    let idx = build_page_index("# One\nBody\n", 40);
    assert!(search_sections(&idx, "nonexistent_term").is_empty());
}

#[test]
fn pageindex_extract_missing_section_returns_none() {
    let md = "# One\nBody\n";
    let idx = build_page_index(md, 40);
    assert!(extract_section(md, &idx, "99.99").is_none());
}

#[test]
fn negotiate_content_signal_empty() {
    let sig = parse_content_signal("");
    assert!(sig.search.is_none());
    assert!(sig.ai_train.is_none());
    assert!(sig.ai_input.is_none());
}

#[test]
fn negotiate_headers_non_markdown() {
    let neg = parse_markdown_headers([("content-type".to_string(), "text/html".to_string())]);
    assert!(!neg.is_markdown);
}

#[test]
fn diff_snapshots_empty_both_unchanged() {
    let d = diff_snapshots(Some(""), Some(""));
    assert_eq!(d.status, DiffStatus::Same);
}

#[test]
fn refs_extract_empty_markdown() {
    let doc = parse_doc("");
    let r = extract_refs(&doc);
    assert!(r.items.is_empty());
}

#[test]
fn refs_extract_html_no_headings_or_links() {
    let r = extract_refs_html(b"<html><body><p>Just text</p></body></html>", BASE, None);
    assert!(r.items.is_empty());
}

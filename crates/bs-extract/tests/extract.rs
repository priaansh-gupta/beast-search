#![forbid(unsafe_code)]
//! Integration tests for `bs-extract`: Markdown parity, React SSR hydration,
//! charset decoding, selectors, adaptive `redb` relocation, and `proptest` fuzzing.

use std::path::PathBuf;

use bs_core::traits::{ExtractFormat, ExtractOptions, Extractor};
use bs_extract::BeastExtractor;
use bs_extract::adaptive::{ElementSignature, similarity_score};
use bs_extract::markdown::resolve_url;
use bs_extract::parser::Document;
use bs_extract::selector::{RegexSearchOptions, Selector, TextSearchOptions};
use proptest::prelude::*;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct MarkdownCase {
    name: String,
    html: String,
    base_url: String,
    charset_encoding: Option<String>,
    assert_mode: String,
    expected_contains: Option<String>,
    expected_text: Option<String>,
    expected_title: Option<String>,
}

fn fixture_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("testdata")
        .join(rel)
}

#[test]
fn markdown_cases_parity_8_of_8() {
    let raw = std::fs::read_to_string(fixture_path("markdown_cases.json"))
        .expect("read testdata/markdown_cases.json");
    let cases: Vec<MarkdownCase> = serde_json::from_str(&raw).expect("parse markdown_cases.json");
    assert_eq!(cases.len(), 8, "expected 8 Markdown fixture cases");

    let extractor = BeastExtractor::new();
    let mut scratch = String::new();

    for case in cases {
        let mut opts = ExtractOptions::markdown(&case.base_url);
        opts.charset = case.charset_encoding.clone();

        let page = extractor
            .extract_into(case.html.as_bytes(), &opts, &mut scratch)
            .unwrap_or_else(|e| panic!("case '{}' failed: {e}", case.name));

        match case.assert_mode.as_str() {
            "contains" => {
                let needle = case.expected_contains.as_deref().unwrap();
                assert!(
                    page.text.contains(needle),
                    "case '{}' missing {:?} in {:?}",
                    case.name,
                    needle,
                    page.text
                );
            }
            "exact_text" => {
                let expected = case.expected_text.as_deref().unwrap();
                assert_eq!(page.text, expected, "case '{}' text mismatch", case.name);
            }
            "exact_tuple" => {
                let expected_title = case.expected_title.as_deref().unwrap();
                let expected_text = case.expected_text.as_deref().unwrap();
                assert_eq!(
                    page.title, expected_title,
                    "case '{}' title mismatch",
                    case.name
                );
                assert_eq!(
                    page.text, expected_text,
                    "case '{}' text mismatch",
                    case.name
                );
            }
            other => panic!("unknown assert_mode: {other}"),
        }
    }
}

#[test]
fn react_streamed_nested_boundaries_and_rs() {
    let html = concat!(
        r#"<html><body><main>"#,
        r#"<!--$?--><template id="B:0"></template>"#,
        r#"<!--$--><template id="B:1"></template><p>Inner loading</p><!--/$-->"#,
        r#"<p>Outer loading</p><!--/$-->"#,
        r#"<div id="P:0"><span>Old</span></div>"#,
        r#"</main></body></html>"#,
        r#"<div hidden id="S:0"><p>Outer hydrated</p></div>"#,
        r#"<div hidden id="S:1"><p>Segment hydrated</p></div>"#,
        r#"<script>$RC("B:0","S:0");$RS("S:1","P:0");</script>"#,
    );
    let extractor = BeastExtractor::new();
    let page = extractor
        .extract(
            html.as_bytes(),
            &ExtractOptions::markdown("https://site.test/"),
        )
        .unwrap();
    assert_eq!(page.text, "Outer hydrated\n\nSegment hydrated");
}

#[test]
fn charset_decoding_variants() {
    let win1252 = b"<html><head><meta charset=\"windows-1252\"></head><body><p>Caf\xe9 \x80</p></body></html>";
    let extractor = BeastExtractor::new();
    let page = extractor
        .extract(win1252, &ExtractOptions::markdown("https://site.test/"))
        .unwrap();
    assert_eq!(page.text, "Café €");

    // Truncated trailing UTF-8 byte sequence should still decode cleanly.
    let mut truncated = "<html><body><p>Hello ✓".as_bytes().to_vec();
    truncated.push(0xE2);
    let page2 = extractor
        .extract(&truncated, &ExtractOptions::markdown("https://site.test/"))
        .unwrap();
    assert!(page2.text.contains("Hello ✓"));
}

#[test]
fn link_count_and_extract_formats() {
    let html = br##"<html><body><a href="/a">A</a><a href="#top">Top</a><a href=" ">None</a><a>None</a><a href="mailto:a@site.test">Mail</a><a href="javascript:void(0)">JS</a></body></html>"##;
    let doc = Document::parse(html, "https://site.test/", Some("utf-8"));
    assert_eq!(doc.link_count(), 1);

    let extractor = BeastExtractor::new();
    let mut opts = ExtractOptions::markdown("https://site.test/");
    opts.format = ExtractFormat::Text;
    opts.css_selector = Some("a".to_owned());
    let text_page = extractor.extract(html, &opts).unwrap();
    assert!(text_page.text.contains('A'));
    assert_eq!(text_page.link_count, 1);

    opts.format = ExtractFormat::Html;
    opts.css_selector = None;
    let html_page = extractor.extract(html, &opts).unwrap();
    assert!(html_page.text.contains("<a href=\"/a\">A</a>"));
}

#[test]
fn selector_css_text_regex_and_similar() {
    let html = r#"
    <html><body>
      <ul class="products">
        <li class="card featured" data-sku="1"><a href="/p/1">First Item</a></li>
        <li class="card" data-sku="2"><a href="/p/2">Second   Item</a></li>
        <li class="card" data-sku="3"><a href="/p/3">Third Product</a></li>
      </ul>
    </body></html>"#;

    let root = Selector::parse(html, "https://shop.test/");
    let sel = root.css(".card").unwrap();
    assert_eq!(sel.len(), 3);
    assert!(sel[0].has_class("featured"));
    let by_text = root.find_by_text(
        "second item",
        TextSearchOptions {
            first_match: true,
            ..Default::default()
        },
    );
    assert_eq!(by_text.len(), 1);
    assert_eq!(by_text[0].attr("href"), Some("/p/2"));

    let by_re = root
        .find_by_regex(
            r"\bitem$",
            RegexSearchOptions {
                first_match: false,
                case_sensitive: false,
                clean_match: true,
            },
        )
        .unwrap();
    assert_eq!(by_re.len(), 2);

    let first_li = root.css("li[data-sku=\"1\"]").unwrap()[0];
    let similar = root.find_similar(first_li, 0.2, &["data-sku"]);
    assert_eq!(similar.len(), 2);

    let sig: ElementSignature = first_li.signature().unwrap();
    assert_eq!(similarity_score(&sig, &sig), 100.0);
    let relocated = root.relocate(&sig, 80.0);
    assert_eq!(relocated.len(), 1);
    assert_eq!(relocated[0].attr("data-sku"), Some("1"));
}

#[cfg(feature = "adaptive")]
#[test]
fn adaptive_redb_save_and_relocate() {
    use bs_extract::adaptive::RedbAdaptiveStore;
    use std::sync::Arc;

    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("adaptive.redb");
    let store = Arc::new(RedbAdaptiveStore::open(&db_path).unwrap());

    let old_html = r#"<html><body><section class="hero"><h2 class="price-tag" id="main-price">$42.00</h2><p>In stock</p></section></body></html>"#;
    let sel_old = Selector::parse(old_html, "https://shop.test/item/1")
        .with_adaptive_store(Arc::clone(&store));
    let found = sel_old
        .css_adaptive(".price-tag", Some("product_price"), true, 40.0)
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].text(), "$42.00");

    // Redesign changes class/id, but structure & text remain similar.
    let new_html = r#"<html><body><section class="hero-v2"><h2 class="amount-label">$42.00</h2><p>In stock</p></section></body></html>"#;
    let sel_new = Selector::parse(new_html, "https://shop.test/item/1")
        .with_adaptive_store(Arc::clone(&store));
    let relocated = sel_new
        .css_adaptive(".price-tag", Some("product_price"), false, 40.0)
        .unwrap();
    assert_eq!(relocated.len(), 1);
    assert_eq!(relocated[0].tag(), "h2");
    assert_eq!(relocated[0].text(), "$42.00");

    let sig: ElementSignature = relocated[0].signature().unwrap();
    assert!(similarity_score(&sig, &sig) > 99.0);
}

#[test]
fn prune_mode_balanced_differential_and_options() {
    use bs_extract::PruneMode;

    let html = concat!(
        r#"<html><body>"#,
        r#"<header><h1>Site Banner</h1><a href="/home">Home</a></header>"#,
        r#"<div class="sidebar-links"><a href="/a">Link A</a> <a href="/b">Link B</a> <a href="/c">Link C</a> <a href="/d">Link D</a> <a href="/e">Link E</a></div>"#,
        r#"<div class="content">"#,
        r#"<h2>Main Story</h2>"#,
        r#"<p>This is a substantial paragraph of real editorial content explaining the architecture and performance characteristics of the system in detail, with clear benchmarks and reproducible findings.</p>"#,
        r#"<p>Read the <a href="/docs">documentation</a> for more details.</p>"#,
        r#"<pre><code>let x = 1;\nlet y = 2;\nlet z = 3;</code></pre>"#,
        r#"</div>"#,
        r#"<div class="cookie-banner"><p>Accept cookies now</p></div>"#,
        r#"</body></html>"#,
    );

    let extractor = BeastExtractor::new();
    let none_page = extractor
        .extract(
            html.as_bytes(),
            &ExtractOptions::markdown("https://site.test/"),
        )
        .unwrap();
    assert!(none_page.text.contains("Site Banner"));
    assert!(none_page.text.contains("Accept cookies now"));

    let mut balanced_opts = ExtractOptions::markdown("https://site.test/");
    balanced_opts.prune_mode = PruneMode::Balanced;
    let balanced_page = extractor.extract(html.as_bytes(), &balanced_opts).unwrap();
    assert!(!balanced_page.text.contains("Site Banner"));
    assert!(!balanced_page.text.contains("Accept cookies now"));
    assert!(!balanced_page.text.contains("Link A"));
    assert!(balanced_page.text.contains("substantial paragraph"));
    assert!(
        balanced_page
            .text
            .contains("[documentation](https://site.test/docs)")
    );

    let mut no_links_opts = balanced_opts.clone();
    no_links_opts.no_links = true;
    let no_links_page = extractor.extract(html.as_bytes(), &no_links_opts).unwrap();
    assert!(
        no_links_page
            .text
            .contains("Read the documentation for more details.")
    );
    assert!(!no_links_page.text.contains("](https://site.test/docs)"));

    let mut outline_opts = balanced_opts.clone();
    outline_opts.outline = true;
    let outlined = extractor.extract(html.as_bytes(), &outline_opts).unwrap();
    assert!(
        outlined
            .text
            .starts_with("## Outline\n  - Main Story (@0)\n\n")
    );

    let mut capped_opts = balanced_opts;
    capped_opts.max_chars = Some(215);
    let capped = extractor.extract(html.as_bytes(), &capped_opts).unwrap();
    assert!(capped.text.chars().count() <= 215);
    let fence_count = capped.text.lines().filter(|l| l.trim() == "```").count();
    assert_eq!(fence_count % 2, 0);
}

#[test]
fn single_pass_extract_markdown_and_links() {
    let html = concat!(
        r#"<html><body>"#,
        r#"<nav><a href="/nav1">Nav</a></nav>"#,
        r#"<main><p>See <a href="/docs">Docs</a> and <a href="https://ext.test/x">Ext</a> and <a href="/docs">Dup</a>.</p>"#,
        r#"<map name="m"><area href="/map-target" alt="Map"></map>"#,
        r##"<a href="mailto:hi@site.test">Mail</a><a href="#frag">Frag</a>"##,
        r#"</main></body></html>"#,
    );
    let doc = Document::parse(html.as_bytes(), "https://site.test/base", Some("utf-8"));
    let mut scratch = String::new();
    let (page, links) = doc
        .extract_markdown_and_links(
            &ExtractOptions::markdown("https://site.test/base"),
            &mut scratch,
        )
        .unwrap();

    assert!(page.text.contains("[Docs](https://site.test/docs)"));
    assert_eq!(
        links,
        vec![
            "https://site.test/nav1".to_string(),
            "https://site.test/docs".to_string(),
            "https://ext.test/x".to_string(),
            "https://site.test/map-target".to_string(),
        ]
    );
}

proptest! {
    #[test]
    fn fuzz_html_extraction_never_panics(
        html in ".*{0,512}",
        base in "https?://[a-z]{1,12}\\.[a-z]{2,4}/[a-z0-9/]{0,20}"
    ) {
        let extractor = BeastExtractor::new();
        let mut scratch = String::new();
        let res = extractor.extract_into(html.as_bytes(), &ExtractOptions::markdown(&base), &mut scratch);
        prop_assert!(res.is_ok());
    }

    #[test]
    fn fuzz_url_resolution_never_panics(
        base in "https://[a-z]{1,10}\\.example/[a-z]{0,10}",
        rel in "[a-zA-Z0-9_./?#&=:-]{0,120}"
    ) {
        let parsed = url::Url::parse(&base).ok();
        let resolved = resolve_url(&base, parsed.as_ref(), &rel);
        if let Some(u) = resolved {
            prop_assert!(!u.is_empty());
        }
    }
}

#![forbid(unsafe_code)]
//! `proptest` property tests for `bs-extract` (`sample_head_middle_tail`,
//! `clamp_confidence`, HTML pruning, and Markdown extraction).

use bs_core::traits::{ExtractOptions, Extractor, PruneMode};
use bs_extract::prune::compute_pruned_nodes;
use bs_extract::quality::clamp_confidence;
use bs_extract::{BeastExtractor, Document, sample_head_middle_tail};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn sample_head_middle_tail_respects_budget_and_utf8_boundaries(
        text in "\\PC{0,300}",
        max_chars in 0usize..320,
    ) {
        let out = sample_head_middle_tail(&text, max_chars);
        let input_chars = text.chars().count();
        let out_chars = out.chars().count();

        prop_assert!(out_chars <= max_chars);
        if input_chars <= max_chars {
            prop_assert_eq!(out, text);
        } else if max_chars == 0 {
            prop_assert!(out.is_empty());
        } else {
            prop_assert_eq!(out_chars, max_chars);
        }
    }

    #[test]
    fn clamp_confidence_always_in_unit_interval_and_never_nan(
        x in proptest::num::f32::ANY,
    ) {
        let c = clamp_confidence(x);
        prop_assert!(!c.is_nan());
        prop_assert!(c.is_finite());
        prop_assert!((0.0..=1.0).contains(&c));
        // Idempotence.
        prop_assert_eq!(clamp_confidence(c), c);
    }

    #[test]
    fn clamp_confidence_is_monotonic_on_non_nan(
        a in proptest::num::f32::NORMAL.prop_union(proptest::num::f32::SUBNORMAL),
        b in proptest::num::f32::NORMAL.prop_union(proptest::num::f32::SUBNORMAL),
    ) {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(clamp_confidence(lo) <= clamp_confidence(hi));
    }

    #[test]
    fn html_pruning_and_markdown_extraction_never_panic_on_malformed_html(
        depth in 0usize..64,
        snippet in "[<>/a-zA-Z0-9=\"' \\n\\t日本語🚀]{0,160}",
    ) {
        let mut html = String::with_capacity(depth * 10 + snippet.len() + 64);
        html.push_str("<html><body>");
        for i in 0..depth {
            let tag = match i % 5 {
                0 => "div",
                1 => "section",
                2 => "p",
                3 => "span",
                _ => "article",
            };
            html.push('<');
            html.push_str(tag);
            html.push('>');
        }
        html.push_str(&snippet);
        // Deliberately leave some tags unclosed to exercise malformed HTML recovery.
        for _ in 0..(depth / 2) {
            html.push_str("</div>");
        }

        let doc = Document::parse(html.as_bytes(), "https://example.com/", None);
        let _pruned = compute_pruned_nodes(&doc);

        let extractor = BeastExtractor::new();
        for prune_mode in [PruneMode::None, PruneMode::Balanced] {
            let mut opts = ExtractOptions::markdown("https://example.com/");
            opts.prune_mode = prune_mode;
            let _ = extractor.extract(html.as_bytes(), &opts);
        }
    }
}

#[test]
fn html_extraction_handles_deep_nesting_and_invalid_utf8() {
    let extractor = BeastExtractor::new();
    let depth = 250usize;
    let mut deep = String::new();
    deep.push_str("<html><body>");
    deep.push_str(&"<div>".repeat(depth));
    deep.push_str("<p>Deep leaf text</p>");
    deep.push_str(&"</div>".repeat(depth));
    deep.push_str("</body></html>");

    let mut opts = ExtractOptions::markdown("https://example.com/");
    opts.prune_mode = PruneMode::Balanced;
    let page = extractor.extract(deep.as_bytes(), &opts).unwrap();
    assert!(page.text.contains("Deep leaf text"));

    // Arbitrary invalid UTF-8 and unclosed script/style/svg tags must not panic.
    let raw: &[u8] = b"\xff\xfe<html><script><style><svg><div>\x80\x81<a href='javascript:x'>";
    let _ = extractor.extract(raw, &opts);
}

#[test]
fn clamp_confidence_special_values() {
    assert_eq!(clamp_confidence(f32::NAN), 0.0);
    assert_eq!(clamp_confidence(f32::NEG_INFINITY), 0.0);
    assert_eq!(clamp_confidence(f32::INFINITY), 1.0);
    assert_eq!(clamp_confidence(-0.0), 0.0);
    assert_eq!(clamp_confidence(0.0), 0.0);
    assert_eq!(clamp_confidence(1.0), 1.0);
}

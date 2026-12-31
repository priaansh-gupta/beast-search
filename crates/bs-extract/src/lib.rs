#![forbid(unsafe_code)]
//! HTML parsing, React streaming SSR hydration, Markdown extraction, and
//! Adaptive CSS/text/regex selectors for Beast Search.
//!
//! # Examples
//!
//! ```
//! use bs_core::traits::{ExtractOptions, Extractor};
//! use bs_extract::BeastExtractor;
//!
//! let extractor = BeastExtractor::new();
//! let html = b"<html><title>Demo</title><body><main><p>Hello <b>Beast</b></p></main></body></html>";
//! let mut scratch = String::new();
//! let page = extractor
//!     .extract_into(html, &ExtractOptions::markdown("https://example.com/"), &mut scratch)
//!     .unwrap();
//! assert_eq!(page.title, "Demo");
//! assert_eq!(page.text, "Hello Beast");
//! ```

pub mod adaptive;
pub mod commerce;
mod css_engine;
pub mod diff;
pub mod docs_bin;
mod element;
mod fast_html;
mod html_atoms;
pub mod markdown;
mod markdown_fmt;
mod meta_extract;
pub mod negotiate;
pub mod pageindex;
pub mod parser;
mod postprocess;
pub use postprocess::sample_head_middle_tail;
pub mod presets;
pub mod prune;
pub mod quality;
pub mod refs;
pub mod selector;
pub mod streamed;
pub mod tables;

use bs_core::error::Result;
use bs_core::traits::{ExtractOptions, ExtractedPage, Extractor};

pub use bs_core::traits::PruneMode;
pub use commerce::{
    ItemCondition, MatchKind, Money, ProductOffer, ShippingStatus, UnitMeasure, UnitPrice,
    compute_landed_price, compute_unit_price, extract_json_ld_products,
    extract_shopify_products_json, extract_woocommerce_products_json, match_offers, parse_money,
    sort_offers_best_value,
};
pub use diff::{DiffStatus, SnapshotDiff, diff_snapshots};
pub use docs_bin::{
    DocKind, ExtractLimits, ExtractedDoc, PdfClassification, classify_pdf, detect_doc_kind,
    extract_binary_doc,
};
pub use negotiate::{
    ACCEPT_MARKDOWN_HEADER, ContentSignal, MarkdownNegotiation, is_markdown_content_type,
    parse_content_signal, parse_markdown_headers,
};
pub use pageindex::{
    DEFAULT_PREVIEW_CHARS, PageIndex, PageIndexSection, build_page_index, build_page_index_compact,
    extract_section, flatten_sections, search_sections,
};
pub use parser::Document;
pub use presets::{ExtractionPreset, extract_preset, extract_tables_json};
pub use quality::{
    BlockScore, GroundedHint, PdfInspectionHint, extract_grounded_hints,
    filter_boilerplate_markdown, inspect_pdf_hints, normalize_markdown_tables, score_boilerplate,
};
pub use refs::{RefItem, RefOutline, extract_refs, extract_refs_html};
pub use selector::{Element, RegexSearchOptions, Selector, TextSearchOptions};

/// Default [`Extractor`] implementation combining `encoding_rs`, `html5ever`,
/// React `$RC`/`$RS` hydration, and scratch-buffer Markdown rendering.
#[derive(Debug, Default, Clone, Copy)]
pub struct BeastExtractor;

impl BeastExtractor {
    /// Creates a new [`BeastExtractor`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Extractor for BeastExtractor {
    fn extract_into(
        &self,
        body: &[u8],
        options: &ExtractOptions,
        scratch: &mut String,
    ) -> Result<ExtractedPage> {
        let mut doc = Document::parse(body, &options.base_url, options.charset.as_deref());
        streamed::place_streamed(&mut doc);
        markdown::extract_document(&doc, options, scratch)
    }
}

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
mod css_engine;
mod element;
mod fast_html;
mod html_atoms;
pub mod markdown;
mod markdown_fmt;
mod meta_extract;
pub mod parser;
mod postprocess;
pub mod prune;
pub mod selector;
pub mod streamed;

use bs_core::error::Result;
use bs_core::traits::{ExtractOptions, ExtractedPage, Extractor};

pub use bs_core::traits::PruneMode;
pub use parser::Document;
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

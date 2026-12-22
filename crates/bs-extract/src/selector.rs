//! CSS3, text, regex, and adaptive element selector API.

use std::sync::Arc;

use bs_core::error::{BeastError, Result};
use regex::RegexBuilder;
use selectors::matching::SelectorCaches;

use crate::adaptive::{ElementSignature, similarity_score};
use crate::css_engine::CompiledSelector;
use crate::element::{ancestor_depth, attrs_alike, first_direct_text};
use crate::parser::{Document, collapse_inline};

pub use crate::element::Element;
pub(crate) use crate::element::select_node_ids;

#[cfg(feature = "adaptive")]
use crate::adaptive::RedbAdaptiveStore;

/// Options controlling [`Selector::find_by_text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSearchOptions {
    /// Stop after the first matching element.
    pub first_match: bool,
    /// Match substring instead of exact full text.
    pub partial: bool,
    /// Enable case-sensitive matching.
    pub case_sensitive: bool,
    /// Collapse whitespace runs and trim before comparing.
    pub clean_match: bool,
}

impl Default for TextSearchOptions {
    fn default() -> Self {
        Self {
            first_match: false,
            partial: false,
            case_sensitive: false,
            clean_match: true,
        }
    }
}

/// Options controlling [`Selector::find_by_regex`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegexSearchOptions {
    /// Stop after the first matching element.
    pub first_match: bool,
    /// Enable case-sensitive regex matching.
    pub case_sensitive: bool,
    /// Collapse whitespace runs and trim before matching.
    pub clean_match: bool,
}

impl Default for RegexSearchOptions {
    fn default() -> Self {
        Self {
            first_match: false,
            case_sensitive: false,
            clean_match: true,
        }
    }
}

/// HTML selector supporting CSS3 queries, text/regex search,
/// structural similarity, and optional `redb`-backed adaptive relocation.
#[derive(Debug, Clone)]
pub struct Selector {
    doc: Arc<Document>,
    #[cfg(feature = "adaptive")]
    store: Option<Arc<RedbAdaptiveStore>>,
}

impl Selector {
    /// Parses an HTML string and creates a [`Selector`] rooted at the document.
    ///
    /// # Examples
    ///
    /// ```
    /// use bs_extract::selector::Selector;
    ///
    /// let sel = Selector::parse(r#"<div class="item">Alpha</div>"#, "https://example.com/");
    /// let items = sel.css(".item").unwrap();
    /// assert_eq!(items.len(), 1);
    /// assert_eq!(items[0].text(), "Alpha");
    /// ```
    #[must_use]
    pub fn parse(html: &str, url: &str) -> Self {
        Self::from_document(Document::parse_str(html, url))
    }

    /// Decodes raw HTML bytes and creates a [`Selector`].
    #[must_use]
    pub fn parse_bytes(body: &[u8], url: &str, charset: Option<&str>) -> Self {
        Self::from_document(Document::parse(body, url, charset))
    }

    /// Wraps an already-parsed [`Document`].
    #[must_use]
    pub fn from_document(doc: Document) -> Self {
        Self {
            doc: Arc::new(doc),
            #[cfg(feature = "adaptive")]
            store: None,
        }
    }

    /// Attaches a [`RedbAdaptiveStore`] for persistent adaptive relocation.
    #[cfg(feature = "adaptive")]
    #[must_use]
    pub fn with_adaptive_store(mut self, store: Arc<RedbAdaptiveStore>) -> Self {
        self.store = Some(store);
        self
    }

    /// Returns a reference to the underlying [`Document`].
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.doc
    }

    /// Selects all elements matching a CSS3 selector in document order.
    pub fn css(&self, query: &str) -> Result<Vec<Element<'_>>> {
        let compiled = CompiledSelector::parse(query)?;
        let mut caches = SelectorCaches::default();
        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if compiled.matches(node, &mut caches) {
                out.push(Element { node });
            }
        }
        Ok(out)
    }

    /// Selects elements matching `query` and collects their direct text strings.
    ///
    /// Optimized for high-throughput extraction on deep DOM trees.
    pub fn css_texts<'a>(&'a self, query: &str) -> Result<Vec<&'a str>> {
        let compiled = CompiledSelector::parse(query)?;
        let mut caches = SelectorCaches::default();
        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if compiled.matches(node, &mut caches) {
                out.push(first_direct_text(node));
            }
        }
        Ok(out)
    }

    /// Selects elements matching `query`, with optional adaptive `redb` save and relocation fallback.
    #[cfg(feature = "adaptive")]
    pub fn css_adaptive(
        &self,
        query: &str,
        identifier: Option<&str>,
        auto_save: bool,
        min_percentage: f64,
    ) -> Result<Vec<Element<'_>>> {
        let matches = self.css(query)?;
        let key = identifier.unwrap_or(query);
        if !matches.is_empty() {
            if auto_save
                && let Some(store) = self.store.as_ref()
                && let Some(sig) = matches[0].signature()
            {
                store.save(&self.doc.base_url, key, &sig)?;
            }
            return Ok(matches);
        }

        let Some(store) = self.store.as_ref() else {
            return Ok(Vec::new());
        };
        let Some(saved) = store.retrieve(&self.doc.base_url, key)? else {
            return Ok(Vec::new());
        };
        let relocated = self.relocate(&saved, min_percentage);
        if auto_save
            && let Some(first) = relocated.first()
            && let Some(sig) = first.signature()
        {
            store.save(&self.doc.base_url, key, &sig)?;
        }
        Ok(relocated)
    }

    /// Finds elements whose direct text matches `query` according to `opts`.
    #[must_use]
    pub fn find_by_text(&self, query: &str, opts: TextSearchOptions) -> Vec<Element<'_>> {
        let needle = if opts.case_sensitive {
            query.to_owned()
        } else {
            query.to_lowercase()
        };
        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if !node.value().is_element() {
                continue;
            }
            let raw = Element { node }.text();
            if raw.trim().is_empty() {
                continue;
            }
            let cleaned = if opts.clean_match {
                collapse_inline(&raw).trim().to_owned()
            } else {
                raw
            };
            let hay = if opts.case_sensitive {
                cleaned
            } else {
                cleaned.to_lowercase()
            };
            let matched = if opts.partial {
                hay.contains(&needle)
            } else {
                hay == needle
            };
            if matched {
                out.push(Element { node });
                if opts.first_match {
                    break;
                }
            }
        }
        out
    }

    /// Finds elements whose direct text matches `pattern` according to `opts`.
    pub fn find_by_regex(
        &self,
        pattern: &str,
        opts: RegexSearchOptions,
    ) -> Result<Vec<Element<'_>>> {
        let re = RegexBuilder::new(pattern)
            .case_insensitive(!opts.case_sensitive)
            .size_limit(1 << 20)
            .dfa_size_limit(1 << 20)
            .build()
            .map_err(|e| BeastError::ExtractionFailed(format!("invalid regex '{pattern}': {e}")))?;
        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if !node.value().is_element() {
                continue;
            }
            let raw = Element { node }.text();
            if raw.trim().is_empty() {
                continue;
            }
            let hay = if opts.clean_match {
                collapse_inline(&raw).trim().to_owned()
            } else {
                raw
            };
            if re.is_match(&hay) {
                out.push(Element { node });
                if opts.first_match {
                    break;
                }
            }
        }
        Ok(out)
    }

    /// Relocates the highest-scoring element(s) matching `sig` above `min_percentage`.
    #[must_use]
    pub fn relocate(&self, sig: &ElementSignature, min_percentage: f64) -> Vec<Element<'_>> {
        let mut best_score = f64::NEG_INFINITY;
        let mut best: Vec<Element<'_>> = Vec::new();

        for node in self.doc.tree.nodes() {
            let Some(cand_sig) = ElementSignature::from_node(node) else {
                continue;
            };
            let score = similarity_score(sig, &cand_sig);
            if score > best_score {
                best_score = score;
                best.clear();
                best.push(Element { node });
            } else if (score - best_score).abs() < f64::EPSILON {
                best.push(Element { node });
            }
        }

        if best_score >= min_percentage {
            best
        } else {
            Vec::new()
        }
    }

    /// Finds elements at the same tree depth, tag, parent tag, and grandparent tag as `target`
    /// whose attributes meet `similarity_threshold` (`0.0..=1.0`).
    #[must_use]
    pub fn find_similar(
        &self,
        target: Element<'_>,
        similarity_threshold: f64,
        ignore_attrs: &[&str],
    ) -> Vec<Element<'_>> {
        let target_depth = ancestor_depth(target.node);
        let target_sig = target.signature();
        let target_tag = target.tag();
        let target_parent = target.parent().map(|p| p.tag().to_owned());
        let target_grandparent = target
            .parent()
            .and_then(|p| p.parent())
            .map(|g| g.tag().to_owned());

        let Some(t_sig) = target_sig else {
            return Vec::new();
        };

        let mut out = Vec::new();
        for node in self.doc.tree.nodes() {
            if node.id() == target.node.id() {
                continue;
            }
            let Some(el) = node.value().as_element() else {
                continue;
            };
            if el.tag() != target_tag || ancestor_depth(node) != target_depth {
                continue;
            }
            let cand = Element { node };
            if cand.parent().map(|p| p.tag().to_owned()) != target_parent {
                continue;
            }
            if cand
                .parent()
                .and_then(|p| p.parent())
                .map(|g| g.tag().to_owned())
                != target_grandparent
            {
                continue;
            }
            if attrs_alike(&t_sig, node, ignore_attrs, similarity_threshold) {
                out.push(cand);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_by_regex_enforces_compile_size_limit() {
        let sel = Selector::parse("<p>hello</p>", "https://example.com/");
        // Huge repetition expansion exceeds the 1 MiB compiled regex limit.
        let huge = "a{1,1000}".repeat(20);
        let err = sel
            .find_by_regex(&huge, RegexSearchOptions::default())
            .expect_err("oversized regex must fail cleanly");
        assert!(matches!(err, BeastError::ExtractionFailed(_)));
    }
}

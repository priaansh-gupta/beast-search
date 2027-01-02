//! HTML5 parsing and character-encoding detection for Beast Search.
//!
//! Uses `encoding_rs` for deterministic byte-to-UTF-8 decoding (including
//! truncated trailing UTF-8 sequences and `<meta charset>` sniffing) and an
//! `O(n)` `memchr`-accelerated HTML5 tokenizer backed by `ego_tree::Tree` with
//! inline small-attribute storage (zero per-node heap allocations for 0–1
//! short attributes).

use std::borrow::Cow;

use ego_tree::{NodeRef, Tree};
use encoding_rs::{Encoding, WINDOWS_1252};
use html5ever::{LocalName, QualName, ns};

use crate::fast_html::parse_html_fast;

/// Compact inline-or-heap attribute value (avoids heap allocations up to 23 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AttrVal {
    Inline { len: u8, buf: [u8; 23] },
    Heap(Box<str>),
}

impl AttrVal {
    #[inline]
    pub(crate) const fn empty() -> Self {
        Self::Inline {
            len: 0,
            buf: [0; 23],
        }
    }

    #[inline]
    pub(crate) fn from_str(s: &str) -> Self {
        let bytes = s.as_bytes();
        if bytes.len() <= 23 {
            let mut buf = [0u8; 23];
            buf[..bytes.len()].copy_from_slice(bytes);
            Self::Inline {
                len: bytes.len() as u8,
                buf,
            }
        } else {
            Self::Heap(s.into())
        }
    }

    #[inline]
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Inline { len, buf } => {
                std::str::from_utf8(&buf[..usize::from(*len)]).unwrap_or("")
            }
            Self::Heap(s) => s,
        }
    }
}

/// A node stored in the parsed HTML DOM tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomNode {
    /// Document root node.
    Document,
    /// Document type declaration.
    Doctype,
    /// HTML comment node (`<!-- ... -->`).
    Comment(String),
    /// Text node.
    Text(String),
    /// HTML or foreign element node.
    Element(ElementData),
}

impl DomNode {
    /// Returns the element payload if this node is an element.
    #[must_use]
    pub fn as_element(&self) -> Option<&ElementData> {
        match self {
            Self::Element(el) => Some(el),
            _ => None,
        }
    }

    /// Returns the text string if this node is a text node.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(t) => Some(t),
            _ => None,
        }
    }

    /// Returns the comment string if this node is a comment node.
    #[must_use]
    pub fn as_comment(&self) -> Option<&str> {
        match self {
            Self::Comment(c) => Some(c),
            _ => None,
        }
    }

    /// Returns `true` if this node is an element.
    #[must_use]
    pub const fn is_element(&self) -> bool {
        matches!(self, Self::Element(_))
    }

    /// Returns `true` if this node is the document root.
    #[must_use]
    pub const fn is_document(&self) -> bool {
        matches!(self, Self::Document)
    }

    /// Returns `true` if this node is a text node.
    #[must_use]
    pub const fn is_text(&self) -> bool {
        matches!(self, Self::Text(_))
    }
}

/// Element tag name and attributes stored without per-element hash maps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementData {
    /// Qualified HTML/SVG/MathML element name.
    pub name: QualName,
    first_attr: Option<(QualName, AttrVal)>,
    extra_attrs: Vec<(QualName, AttrVal)>,
}

impl ElementData {
    /// Creates a new element with the given local tag name in the HTML namespace.
    #[must_use]
    pub(crate) fn with_local(local: LocalName) -> Self {
        Self {
            name: QualName::new(None, ns!(html), local),
            first_attr: None,
            extra_attrs: Vec::new(),
        }
    }

    pub(crate) fn push_attr_if_missing(&mut self, name: QualName, val: AttrVal) {
        if let Some((first_q, _)) = &self.first_attr {
            if *first_q == name {
                return;
            }
            if !self.extra_attrs.iter().any(|(q, _)| *q == name) {
                self.extra_attrs.push((name, val));
            }
        } else {
            self.first_attr = Some((name, val));
        }
    }

    /// Returns an iterator over all `(name, value)` attribute pairs.
    pub fn attrs_iter(&self) -> impl Iterator<Item = (&QualName, &str)> {
        self.first_attr
            .iter()
            .chain(self.extra_attrs.iter())
            .map(|(q, v)| (q, v.as_str()))
    }

    /// Returns the lowercase local tag name (e.g., `"div"`, `"a"`).
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.name.local
    }

    /// Looks up the first attribute whose local name equals `name`.
    #[must_use]
    pub fn attr(&self, name: &str) -> Option<&str> {
        let (first_q, first_v) = self.first_attr.as_ref()?;
        if &*first_q.local == name {
            return Some(first_v.as_str());
        }
        self.extra_attrs
            .iter()
            .find(|(q, _)| &*q.local == name)
            .map(|(_, v)| v.as_str())
    }

    /// Returns `true` if an attribute with local name `name` is present.
    #[must_use]
    pub fn has_attr(&self, name: &str) -> bool {
        self.attr(name).is_some()
    }

    /// Returns the `id` attribute value if present.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.attr("id")
    }

    /// Returns `true` if the `class` attribute contains `class_name`.
    #[must_use]
    pub fn has_class(&self, class_name: &str) -> bool {
        self.attr("class")
            .is_some_and(|cls| cls.split_ascii_whitespace().any(|tok| tok == class_name))
    }
}

/// Parsed HTML DOM tree with base URL metadata.
#[derive(Debug, Clone)]
pub struct Document {
    /// Underlying `ego_tree` storing all nodes contiguously.
    pub tree: Tree<DomNode>,
    /// Base URL associated with the document.
    pub base_url: String,
}

impl Document {
    /// Decodes raw HTML `body` bytes using `charset` (or sniffing/UTF-8 fallback) and parses the DOM.
    ///
    /// # Examples
    ///
    /// ```
    /// use bs_extract::parser::Document;
    ///
    /// let doc = Document::parse(b"<html><title>Hi</title><body><p>Hello</p></body></html>", "https://example.com/", Some("utf-8"));
    /// assert_eq!(doc.title(), "Hi");
    /// ```
    #[must_use]
    pub fn parse(body: &[u8], base_url: &str, charset: Option<&str>) -> Self {
        let html = decode_html(body, charset);
        Self::parse_str(&html, base_url)
    }

    /// Parses an already-decoded UTF-8 HTML string into a [`Document`] in `O(n)` time.
    #[must_use]
    pub fn parse_str(html: &str, base_url: &str) -> Self {
        let clean: Cow<'_, str> = if memchr::memchr(0, html.as_bytes()).is_some() {
            Cow::Owned(html.replace('\0', ""))
        } else {
            Cow::Borrowed(html)
        };

        Self {
            tree: parse_html_fast(&clean),
            base_url: base_url.to_owned(),
        }
    }

    /// Returns the normalized `<title>` text of the document.
    #[must_use]
    pub fn title(&self) -> String {
        for node in self.tree.nodes() {
            if let Some(el) = node.value().as_element()
                && el.tag() == "title"
            {
                let mut raw = String::new();
                collect_descendant_text(node, &mut raw);
                return collapse_inline(&raw).trim().to_owned();
            }
        }
        String::new()
    }

    /// Counts valid non-fragment/script/mail/tel `<a href>` links across all roots.
    #[must_use]
    pub fn link_count(&self) -> usize {
        self.tree
            .nodes()
            .filter_map(|n| n.value().as_element())
            .filter(|el| el.tag() == "a")
            .filter(|el| {
                el.attr("href").is_some_and(|href| {
                    let trimmed = href.trim();
                    !trimmed.is_empty() && !has_ignored_scheme(trimmed)
                })
            })
            .count()
    }

    /// Returns deduplicated `mailto:` and `tel:` contact URIs from `<a href>` / `<area href>`.
    #[must_use]
    pub fn contact_links(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for el in self
            .tree
            .nodes()
            .filter_map(|n| n.value().as_element())
            .filter(|el| matches!(el.tag(), "a" | "area"))
        {
            let Some(raw) = el.attr("href").map(str::trim) else {
                continue;
            };
            let lower: String = raw.chars().take(8).flat_map(char::to_lowercase).collect();
            if (lower.starts_with("mailto:") || lower.starts_with("tel:"))
                && seen.insert(raw.to_string())
            {
                out.push(raw.to_string());
            }
        }
        out
    }

    /// Extracts rendered content and deduplicated outbound `<a href>` / `<area href>` links
    /// from this already-parsed [`Document`] in a single pass.
    ///
    /// # Errors
    ///
    /// Returns an error if `options.css_selector` is invalid.
    pub fn extract_markdown_and_links(
        &self,
        options: &bs_core::traits::ExtractOptions,
        scratch: &mut String,
    ) -> bs_core::error::Result<(bs_core::traits::ExtractedPage, Vec<String>)> {
        crate::markdown::extract_document_with_links(self, options, scratch)
    }
}

fn has_ignored_scheme(href: &str) -> bool {
    if href.starts_with('#') {
        return true;
    }
    let lower_prefix: String = href.chars().take(12).flat_map(char::to_lowercase).collect();
    lower_prefix.starts_with("javascript:")
        || lower_prefix.starts_with("mailto:")
        || lower_prefix.starts_with("tel:")
}

/// Collapses runs of whitespace into single spaces without trimming ends.
pub(crate) fn collapse_inline(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    push_collapsed_inline(input, &mut out);
    out
}

/// Appends `input` into `out` while collapsing each whitespace run into `' '`.
pub(crate) fn push_collapsed_inline(input: &str, out: &mut String) {
    let mut prev_space = false;
    for ch in input.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
}

/// Iteratively collects all descendant text nodes under `root` in document order.
pub(crate) fn collect_descendant_text(root: NodeRef<'_, DomNode>, out: &mut String) {
    let mut stack: Vec<NodeRef<'_, DomNode>> = root.children().collect();
    stack.reverse();
    while let Some(node) = stack.pop() {
        match node.value() {
            DomNode::Text(t) => out.push_str(t),
            DomNode::Element(_) => {
                let start = stack.len();
                stack.extend(node.children());
                stack[start..].reverse();
            }
            _ => {}
        }
    }
}

/// Iteratively collects all descendant text nodes under `root` in document order,
/// inserting a single ASCII space between adjacent non-empty text chunks that lack
/// separating whitespace (e.g. glued breadcrumbs across sibling/block elements).
pub(crate) fn collect_descendant_text_spaced(root: NodeRef<'_, DomNode>, out: &mut String) {
    let mut stack: Vec<NodeRef<'_, DomNode>> = root.children().collect();
    stack.reverse();
    while let Some(node) = stack.pop() {
        match node.value() {
            DomNode::Text(t) => {
                if !t.trim().is_empty() {
                    if !out.is_empty()
                        && !out.ends_with(char::is_whitespace)
                        && !t.starts_with(char::is_whitespace)
                    {
                        out.push(' ');
                    }
                    out.push_str(t);
                }
            }
            DomNode::Element(_) => {
                let start = stack.len();
                stack.extend(node.children());
                stack[start..].reverse();
            }
            _ => {}
        }
    }
}

impl crate::element::Element<'_> {
    /// Returns all descendant text content recursively, inserting a single space
    /// between adjacent sibling/block text nodes that lack separating whitespace.
    #[must_use]
    pub fn all_text_spaced(&self) -> String {
        let mut out = String::new();
        collect_descendant_text_spaced(self.node, &mut out);
        out
    }
}

/// Decodes raw HTML bytes into UTF-8 using `declared_charset`, BOM, UTF-8 check,
/// `<meta charset>` sniffing, or Windows-1252 fallback.
#[must_use]
pub fn decode_html(bytes: &[u8], declared_charset: Option<&str>) -> String {
    if let Some(label) = declared_charset.map(str::trim).filter(|s| !s.is_empty())
        && let Some(enc) = Encoding::for_label(label.as_bytes())
    {
        let (cow, _, _) = enc.decode(bytes);
        return cow.into_owned();
    }

    if let Some((enc, bom_len)) = Encoding::for_bom(bytes) {
        let (cow, _, _) = enc.decode(&bytes[bom_len..]);
        return cow.into_owned();
    }

    match std::str::from_utf8(bytes) {
        Ok(valid) => return valid.to_owned(),
        Err(err) if err.error_len().is_none() => {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        Err(_) => {}
    }

    if let Some(enc) = sniff_meta_charset(bytes) {
        let (cow, _, _) = enc.decode(bytes);
        return cow.into_owned();
    }

    let (cow, _) = WINDOWS_1252.decode_without_bom_handling(bytes);
    cow.into_owned()
}

fn sniff_meta_charset(bytes: &[u8]) -> Option<&'static Encoding> {
    let head = &bytes[..bytes.len().min(2048)];
    let lower: String = head
        .iter()
        .map(|&b| {
            if b.is_ascii() {
                (b as char).to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect();
    let idx = lower.find("charset=")?;
    let rest = lower[idx + "charset=".len()..].trim_start();
    let rest = rest
        .strip_prefix('"')
        .or_else(|| rest.strip_prefix('\''))
        .unwrap_or(rest);
    let label: String = rest
        .chars()
        .take_while(|c| {
            !c.is_ascii_whitespace() && *c != '"' && *c != '\'' && *c != ';' && *c != '>'
        })
        .collect();
    Encoding::for_label(label.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_links_preserves_mailto_and_tel_without_affecting_link_count() {
        let html = br#"<html><body>
            <a href="https://example.com">Web</a>
            <a href="mailto:hello@example.com">Email</a>
            <a href="MAILTO:hello@example.com">Email Upper</a>
            <a href="tel:+1-555-0100">Call</a>
            <a href="mailto:hello@example.com">Dup</a>
        </body></html>"#;
        let doc = Document::parse(html, "https://example.com/", Some("utf-8"));
        assert_eq!(doc.link_count(), 1);
        assert_eq!(
            doc.contact_links(),
            vec![
                "mailto:hello@example.com".to_string(),
                "MAILTO:hello@example.com".to_string(),
                "tel:+1-555-0100".to_string(),
            ]
        );
    }
}

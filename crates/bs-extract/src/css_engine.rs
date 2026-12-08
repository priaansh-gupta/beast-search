//! `selectors` trait bridge and compiled CSS selector fast-path engine.

use std::fmt;

use bs_core::error::{BeastError, Result};
use cssparser::ToCss;
use ego_tree::NodeRef;
use html5ever::{LocalName, Namespace, ns};
use precomputed_hash::PrecomputedHash;
use selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
use selectors::bloom::BloomFilter;
use selectors::matching::{
    self, MatchingContext, MatchingForInvalidation, MatchingMode, NeedsSelectorFlags, QuirksMode,
    SelectorCaches,
};
use selectors::parser::{self, ParseRelative, SelectorImpl, SelectorList, SelectorParseErrorKind};
use selectors::{Element as SelectorsElement, OpaqueElement};

use crate::parser::DomNode;

/// Compiled CSS selector with a fast-path for simple `.class`, `#id`, and `tag` queries.
#[derive(Debug, Clone)]
pub struct CompiledSelector {
    fast: Option<FastPattern>,
    list: SelectorList<BeastSelectorImpl>,
}

#[derive(Debug, Clone)]
enum FastPattern {
    Class(String),
    Id(String),
    Tag(String),
}

impl CompiledSelector {
    /// Parses a CSS selector string, returning [`BeastError::ExtractionFailed`] on syntax errors.
    pub fn parse(css: &str) -> Result<Self> {
        let trimmed = css.trim();
        if trimmed.is_empty() {
            return Err(BeastError::ExtractionFailed(
                "CSS selector cannot be empty".to_owned(),
            ));
        }
        let mut parser = cssparser::Parser::new(trimmed);
        let list =
            SelectorList::parse(&BeastCssParser, &mut parser, ParseRelative::No).map_err(|e| {
                BeastError::ExtractionFailed(format!("invalid CSS selector '{css}': {e:?}"))
            })?;
        let fast = detect_fast_pattern(trimmed);
        Ok(Self { fast, list })
    }

    /// Returns `true` if `node` (which must be an element) matches this selector.
    #[must_use]
    pub fn matches(&self, node: NodeRef<'_, DomNode>, caches: &mut SelectorCaches) -> bool {
        let Some(el) = node.value().as_element() else {
            return false;
        };
        match &self.fast {
            Some(FastPattern::Class(cls)) => el.has_class(cls),
            Some(FastPattern::Id(id)) => el.id() == Some(id.as_str()),
            Some(FastPattern::Tag(tag)) => el.tag().eq_ignore_ascii_case(tag),
            None => {
                let dom_el = DomElementRef(node);
                let mut context = MatchingContext::new(
                    MatchingMode::Normal,
                    None,
                    caches,
                    QuirksMode::NoQuirks,
                    NeedsSelectorFlags::No,
                    MatchingForInvalidation::No,
                );
                self.list
                    .slice()
                    .iter()
                    .any(|s| matching::matches_selector(s, 0, None, &dom_el, &mut context))
            }
        }
    }
}

fn detect_fast_pattern(s: &str) -> Option<FastPattern> {
    if let Some(cls) = s.strip_prefix('.')
        && is_simple_ident(cls)
    {
        return Some(FastPattern::Class(cls.to_owned()));
    }
    if let Some(id) = s.strip_prefix('#')
        && is_simple_ident(id)
    {
        return Some(FastPattern::Id(id.to_owned()));
    }
    if is_simple_ident(s) {
        return Some(FastPattern::Tag(s.to_owned()));
    }
    None
}

fn is_simple_ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && !s.as_bytes()[0].is_ascii_digit()
}

/// `selectors::Element` adapter over an `ego_tree::NodeRef<'_, DomNode>`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DomElementRef<'a>(pub NodeRef<'a, DomNode>);

impl<'a> DomElementRef<'a> {
    fn wrap(node: NodeRef<'a, DomNode>) -> Option<Self> {
        node.value().is_element().then_some(Self(node))
    }

    fn el(&self) -> &'a crate::parser::ElementData {
        self.0
            .value()
            .as_element()
            .expect("DomElementRef wraps an element node")
    }
}

impl SelectorsElement for DomElementRef<'_> {
    type Impl = BeastSelectorImpl;

    fn opaque(&self) -> OpaqueElement {
        OpaqueElement::new(self.0.value())
    }

    fn parent_element(&self) -> Option<Self> {
        self.0.parent().and_then(Self::wrap)
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn is_part(&self, _name: &CssLocalName) -> bool {
        false
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.el().name == other.el().name
    }

    fn imported_part(&self, _: &CssLocalName) -> Option<CssLocalName> {
        None
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        self.0.prev_siblings().find_map(Self::wrap)
    }

    fn next_sibling_element(&self) -> Option<Self> {
        self.0.next_siblings().find_map(Self::wrap)
    }

    fn first_element_child(&self) -> Option<Self> {
        self.0.children().find_map(Self::wrap)
    }

    fn is_html_element_in_html_document(&self) -> bool {
        self.el().name.ns == ns!(html)
    }

    fn has_local_name(&self, name: &CssLocalName) -> bool {
        self.el().name.local == name.0
    }

    fn has_namespace(&self, namespace: &Namespace) -> bool {
        &self.el().name.ns == namespace
    }

    fn attr_matches(
        &self,
        ns: &NamespaceConstraint<&Namespace>,
        local_name: &CssLocalName,
        operation: &AttrSelectorOperation<&CssString>,
    ) -> bool {
        self.el().attrs_iter().any(|(key, value)| {
            !matches!(*ns, NamespaceConstraint::Specific(url) if *url != key.ns)
                && local_name.0 == key.local
                && operation.eval_str(value)
        })
    }

    fn match_non_ts_pseudo_class(
        &self,
        _pc: &NonTSPseudoClass,
        _context: &mut MatchingContext<'_, Self::Impl>,
    ) -> bool {
        false
    }

    fn match_pseudo_element(
        &self,
        _pe: &PseudoElement,
        _context: &mut MatchingContext<Self::Impl>,
    ) -> bool {
        false
    }

    fn is_link(&self) -> bool {
        self.el().tag() == "link"
    }

    fn is_html_slot_element(&self) -> bool {
        true
    }

    fn has_id(&self, id: &CssLocalName, case_sensitivity: CaseSensitivity) -> bool {
        self.el()
            .id()
            .is_some_and(|val| case_sensitivity.eq(id.0.as_bytes(), val.as_bytes()))
    }

    fn has_class(&self, name: &CssLocalName, case_sensitivity: CaseSensitivity) -> bool {
        let Some(cls) = self.el().attr("class") else {
            return false;
        };
        cls.split_ascii_whitespace()
            .any(|tok| case_sensitivity.eq(tok.as_bytes(), name.0.as_bytes()))
    }

    fn has_custom_state(&self, _name: &CssLocalName) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        !self
            .0
            .children()
            .any(|c| c.value().is_element() || c.value().is_text())
    }

    fn is_root(&self) -> bool {
        self.0.parent().is_some_and(|p| p.value().is_document())
    }

    fn apply_selector_flags(&self, _flags: matching::ElementSelectorFlags) {}

    fn add_element_unique_hashes(&self, _filter: &mut BloomFilter) -> bool {
        false
    }
}

#[derive(Clone, Copy, Debug)]
struct BeastCssParser;

impl<'i> parser::Parser<'i> for BeastCssParser {
    type Impl = BeastSelectorImpl;
    type Error = SelectorParseErrorKind;

    fn parse_is_and_where(&self) -> bool {
        true
    }

    fn parse_has(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BeastSelectorImpl;

impl SelectorImpl for BeastSelectorImpl {
    type AttrValue = CssString;
    type Identifier = CssLocalName;
    type LocalName = CssLocalName;
    type NamespacePrefix = CssLocalName;
    type NamespaceUrl = Namespace;
    type BorrowedNamespaceUrl = Namespace;
    type BorrowedLocalName = CssLocalName;
    type NonTSPseudoClass = NonTSPseudoClass;
    type PseudoElement = PseudoElement;
    type ExtraMatchingData<'a> = ();
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CssString(pub String);

impl<'a> From<&'a str> for CssString {
    fn from(val: &'a str) -> Self {
        Self(val.to_owned())
    }
}

impl AsRef<str> for CssString {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl ToCss for CssString {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        cssparser::serialize_string(&self.0, dest)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct CssLocalName(pub LocalName);

impl<'a> From<&'a str> for CssLocalName {
    fn from(val: &'a str) -> Self {
        Self(val.into())
    }
}

impl ToCss for CssLocalName {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_str(&self.0)
    }
}

impl PrecomputedHash for CssLocalName {
    fn precomputed_hash(&self) -> u32 {
        self.0.precomputed_hash()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NonTSPseudoClass {}

impl parser::NonTSPseudoClass for NonTSPseudoClass {
    fn is_active_or_hover(&self) -> bool {
        false
    }

    fn is_user_action_state(&self) -> bool {
        false
    }
}

impl ToCss for NonTSPseudoClass {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_str("")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PseudoElement {}

impl parser::PseudoElement for PseudoElement {}

impl ToCss for PseudoElement {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_str("")
    }
}

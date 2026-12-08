//! Lightweight matched [`Element`] handle and similarity/subtree helpers.

use bs_core::error::Result;
use ego_tree::{NodeId, NodeRef};
use selectors::matching::SelectorCaches;

use crate::adaptive::{ElementSignature, str_ratio};
use crate::css_engine::CompiledSelector;
use crate::parser::{Document, DomNode, collect_descendant_text};

/// Lightweight handle to a matched element inside a [`Document`].
#[derive(Debug, Clone, Copy)]
pub struct Element<'a> {
    pub(crate) node: NodeRef<'a, DomNode>,
}

impl<'a> Element<'a> {
    /// Returns the element's lowercase tag name.
    #[must_use]
    pub fn tag(&self) -> &'a str {
        self.node
            .value()
            .as_element()
            .expect("Element wraps an element node")
            .tag()
    }

    /// Returns an attribute value by name.
    #[must_use]
    pub fn attr(&self, name: &str) -> Option<&'a str> {
        self.node.value().as_element().and_then(|el| el.attr(name))
    }

    /// Returns the `id` attribute value if present.
    #[must_use]
    pub fn id(&self) -> Option<&'a str> {
        self.attr("id")
    }

    /// Returns `true` if the `class` attribute contains `class_name`.
    #[must_use]
    pub fn has_class(&self, class_name: &str) -> bool {
        self.node
            .value()
            .as_element()
            .is_some_and(|el| el.has_class(class_name))
    }

    /// Returns the direct text content of this element (non-recursive).
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::new();
        for child in self.node.children() {
            if let Some(t) = child.value().as_text() {
                out.push_str(t);
            }
        }
        out
    }

    /// Returns all descendant text content recursively in document order.
    #[must_use]
    pub fn all_text(&self) -> String {
        let mut out = String::new();
        collect_descendant_text(self.node, &mut out);
        out
    }

    /// Returns the parent element, if any.
    #[must_use]
    pub fn parent(&self) -> Option<Element<'a>> {
        self.node
            .parent()
            .filter(|p| p.value().is_element())
            .map(|node| Element { node })
    }

    /// Returns direct child elements.
    #[must_use]
    pub fn children(&self) -> Vec<Element<'a>> {
        self.node
            .children()
            .filter(|c| c.value().is_element())
            .map(|node| Element { node })
            .collect()
    }

    /// Captures the element's [`ElementSignature`] for adaptive relocation.
    #[must_use]
    pub fn signature(&self) -> Option<ElementSignature> {
        ElementSignature::from_node(self.node)
    }

    /// Queries descendants matching `query` inside this element's subtree.
    pub fn css(&self, query: &str) -> Result<Vec<Element<'a>>> {
        let compiled = CompiledSelector::parse(query)?;
        let mut caches = SelectorCaches::default();
        let mut out = Vec::new();
        let mut stack: Vec<NodeRef<'a, DomNode>> = self.node.children().collect();
        stack.reverse();
        while let Some(node) = stack.pop() {
            if node.value().is_element() {
                if compiled.matches(node, &mut caches) {
                    out.push(Element { node });
                }
                let start = stack.len();
                stack.extend(node.children());
                stack[start..].reverse();
            }
        }
        Ok(out)
    }
}

pub(crate) fn select_node_ids(doc: &Document, query: &str) -> Result<Vec<NodeId>> {
    let compiled = CompiledSelector::parse(query)?;
    let mut caches = SelectorCaches::default();
    Ok(doc
        .tree
        .nodes()
        .filter(|n| compiled.matches(*n, &mut caches))
        .map(|n| n.id())
        .collect())
}

pub(crate) fn first_direct_text<'a>(node: NodeRef<'a, DomNode>) -> &'a str {
    for child in node.children() {
        if let Some(t) = child.value().as_text() {
            return t;
        }
    }
    ""
}

pub(crate) fn ancestor_depth(mut node: NodeRef<'_, DomNode>) -> usize {
    let mut depth = 0usize;
    while let Some(parent) = node.parent() {
        if parent.value().is_element() {
            depth += 1;
        }
        node = parent;
    }
    depth
}

pub(crate) fn attrs_alike(
    orig: &ElementSignature,
    cand_node: NodeRef<'_, DomNode>,
    ignore_attrs: &[&str],
    threshold: f64,
) -> bool {
    let Some(cand_el) = cand_node.value().as_element() else {
        return false;
    };
    let orig_attrs: Vec<(&str, &str)> = orig
        .attributes
        .iter()
        .filter(|(k, _)| !ignore_attrs.contains(&k.as_str()))
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let cand_attrs: Vec<(&str, &str)> = cand_el
        .attrs_iter()
        .filter(|(k, v)| !v.trim().is_empty() && !ignore_attrs.contains(&&*k.local))
        .map(|(k, v)| (&*k.local, v.trim()))
        .collect();

    if orig_attrs.is_empty() {
        let score = if cand_attrs.is_empty() { 1.0 } else { 0.0 };
        return score >= threshold;
    }

    let mut score = 0.0_f64;
    for (k, v) in &orig_attrs {
        let cand_v = cand_attrs
            .iter()
            .find(|(ck, _)| ck == k)
            .map(|(_, cv)| *cv)
            .unwrap_or("");
        score += str_ratio(v, cand_v);
    }
    let checks = orig_attrs.len().max(cand_attrs.len()) as f64;
    ((score / checks) * 100.0).round() / 100.0 >= threshold
}

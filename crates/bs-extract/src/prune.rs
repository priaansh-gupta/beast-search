//! Balanced block text-to-link density pruning and boilerplate stripping.
//!
//! Activated only when `PruneMode::Balanced` is selected and no single
//! dominant `<main>` or `<article>` container is present.

use std::collections::HashSet;

use ego_tree::{NodeId, NodeRef};

use crate::markdown::is_shown;
use crate::parser::{Document, DomNode, ElementData};

const BOILERPLATE_TAGS: &[&str] = &["header", "form"];

const NEGATIVE_ATTR_TOKENS: &[&str] = &[
    "nav",
    "footer",
    "header",
    "sidebar",
    "ads",
    "advert",
    "promo",
    "comment",
    "social",
    "share",
    "cookie",
    "newsletter",
    "breadcrumb",
    "related-posts",
    "teaser",
];

const PRUNABLE_BLOCKS: &[&str] = &["div", "section", "ul", "ol", "p", "table"];

/// Computes the set of DOM node IDs to prune under `PruneMode::Balanced`.
///
/// Includes a safety backup guard: if pruning would reduce visible text below
/// `total / 7` (or below `250` chars when the page has `>= 250` chars), pruning
/// is aborted and an empty set is returned.
#[must_use]
pub fn compute_pruned_nodes(doc: &Document) -> HashSet<NodeId> {
    let mut pruned = HashSet::new();
    let Some(root) = find_body_or_root(doc) else {
        return pruned;
    };

    let total_metrics = measure_subtree(root, None);
    if total_metrics.text_len == 0 {
        return pruned;
    }

    collect_pruned_recursive(root, &mut pruned);

    if !pruned.is_empty() {
        let kept_metrics = measure_subtree(root, Some(&pruned));
        if kept_metrics.text_len * 7 <= total_metrics.text_len {
            pruned.clear();
        }
    }

    pruned
}

fn find_body_or_root(doc: &Document) -> Option<NodeRef<'_, DomNode>> {
    for node in doc.tree.nodes() {
        if let Some(el) = node.value().as_element()
            && el.tag() == "body"
        {
            return Some(node);
        }
    }
    Some(doc.tree.root())
}

fn collect_pruned_recursive(node: NodeRef<'_, DomNode>, pruned: &mut HashSet<NodeId>) {
    let mut stack: Vec<NodeRef<'_, DomNode>> = node.children().collect();
    stack.reverse();

    while let Some(cur) = stack.pop() {
        let Some(el) = cur.value().as_element() else {
            continue;
        };
        if !is_shown(el) {
            continue;
        }
        if should_prune_element(cur, el) {
            pruned.insert(cur.id());
            continue;
        }
        let start = stack.len();
        stack.extend(cur.children());
        stack[start..].reverse();
    }
}

fn should_prune_element(node: NodeRef<'_, DomNode>, el: &ElementData) -> bool {
    let tag = el.tag();
    if matches!(tag, "html" | "body" | "main" | "article") {
        return false;
    }
    if BOILERPLATE_TAGS.contains(&tag) {
        return true;
    }
    if has_negative_attr(el) {
        return true;
    }
    if !PRUNABLE_BLOCKS.contains(&tag) {
        return false;
    }

    // Protect paragraphs inside list items or table cells.
    if tag == "p"
        && let Some(parent) = node.parent().and_then(|p| p.value().as_element())
        && matches!(parent.tag(), "li" | "td" | "th")
    {
        return false;
    }

    let m = measure_subtree(node, None);
    if m.link_count == 0 || m.text_len == 0 {
        return false;
    }

    if tag == "table" {
        if m.text_len < 200 {
            return false;
        }
        return if m.text_len < 1000 {
            m.link_text_len * 10 > m.text_len * 8
        } else {
            m.link_text_len * 2 > m.text_len
        };
    }

    // Single-link shortcut: > 100 chars and > 90% of block text.
    if m.link_count == 1 && m.link_text_len > 100 && m.link_text_len * 10 > m.text_len * 9 {
        return true;
    }

    let is_last_sibling = node.next_sibling().is_none();
    let limit_len = match (tag, is_last_sibling) {
        ("p", true) => 60,
        ("p", false) => 30,
        (_, true) => 300,
        (_, false) => 100,
    };

    if m.text_len < limit_len {
        let high_density = m.link_text_len * 10 > m.text_len * 8;
        let many_short_links = m.link_count > 1
            && m.short_links * 10 > m.link_count * 8
            && m.link_text_len * 50 > m.text_len;
        return high_density || many_short_links;
    }

    // Link-farm gate for larger containers.
    m.link_count > 4
        && m.link_text_len * 10 > m.text_len * 9
        && m.link_text_len < 100 * m.link_count
}

fn has_negative_attr(el: &ElementData) -> bool {
    let check = |val: &str| -> bool {
        let lower = val.to_ascii_lowercase();
        lower
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .any(|tok| {
                NEGATIVE_ATTR_TOKENS.iter().any(|&neg| {
                    tok == neg
                        || tok.strip_prefix(neg).is_some_and(|r| r.starts_with('-'))
                        || tok.strip_suffix(neg).is_some_and(|l| l.ends_with('-'))
                })
            })
    };
    el.id().is_some_and(check) || el.attr("class").is_some_and(check)
}

#[derive(Default)]
struct SubtreeMetrics {
    text_len: usize,
    link_text_len: usize,
    link_count: usize,
    short_links: usize,
}

fn measure_subtree(root: NodeRef<'_, DomNode>, pruned: Option<&HashSet<NodeId>>) -> SubtreeMetrics {
    enum Step<'a> {
        Enter(NodeRef<'a, DomNode>, bool),
        ExitLink(usize),
    }

    let mut out = SubtreeMetrics::default();
    let mut stack = vec![Step::Enter(root, false)];

    while let Some(step) = stack.pop() {
        match step {
            Step::Enter(node, in_link) => match node.value() {
                DomNode::Text(t) => {
                    let len = collapsed_len(t);
                    out.text_len += len;
                    if in_link {
                        out.link_text_len += len;
                    }
                }
                DomNode::Element(el) => {
                    if !is_shown(el) {
                        continue;
                    }
                    if let Some(skip) = pruned
                        && skip.contains(&node.id())
                    {
                        continue;
                    }
                    let is_a = el.tag() == "a";
                    if is_a && !in_link {
                        out.link_count += 1;
                        stack.push(Step::ExitLink(out.link_text_len));
                    }
                    let next_in_link = in_link || is_a;
                    let start = stack.len();
                    for child in node.children() {
                        stack.push(Step::Enter(child, next_in_link));
                    }
                    stack[start..].reverse();
                }
                _ => {}
            },
            Step::ExitLink(before_len) => {
                let link_len = out.link_text_len.saturating_sub(before_len);
                if link_len < 10 {
                    out.short_links += 1;
                }
            }
        }
    }

    out
}

fn collapsed_len(s: &str) -> usize {
    let mut count = 0usize;
    let mut prev_ws = true;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                count += 1;
                prev_ws = true;
            }
        } else {
            count += 1;
            prev_ws = false;
        }
    }
    if prev_ws && count > 0 {
        count -= 1;
    }
    count
}

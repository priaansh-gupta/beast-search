//! URL resolution, Markdown line normalization, plain-text extraction, and
//! cleaned HTML serialization helpers for [`crate::markdown`].

use std::collections::HashSet;

use ego_tree::{NodeId, NodeRef};
use url::Url;

use crate::markdown::{BLOCKS, CELL, HEADINGS, has_child_element, is_shown, render_node_iterative};
use crate::parser::{Document, DomNode, push_collapsed_inline};

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_table_row(
    row: NodeRef<'_, DomNode>,
    base_url: &str,
    base_parsed: Option<&Url>,
    cell_raw: &mut String,
    cell_norm: &mut String,
    no_links: bool,
) -> Option<Vec<String>> {
    let mut found: Vec<NodeRef<'_, DomNode>> = Vec::new();
    for child in row.children() {
        match child.value() {
            DomNode::Text(t) if !t.trim().is_empty() => return None,
            DomNode::Element(el) if is_shown(el) => found.push(child),
            _ => {}
        }
    }
    if found.is_empty() {
        return None;
    }

    for &cell in &found {
        let el = cell.value().as_element()?;
        let tag = el.tag();
        if tag != "td" && tag != "th" {
            return None;
        }
        if contains_nested_table_or_pre(cell) || inline_char_len_exceeds(cell, CELL) {
            return None;
        }
    }

    let mut rendered = Vec::with_capacity(found.len());
    for cell in found {
        cell_raw.clear();
        let mut dummy_raw = String::new();
        let mut dummy_norm = String::new();
        render_node_iterative(
            cell,
            base_url,
            base_parsed,
            cell_raw,
            &mut dummy_raw,
            &mut dummy_norm,
            no_links,
            None,
            None,
        );
        cell_norm.clear();
        normalize_markdown(cell_raw, cell_norm);
        let mut collapsed = String::with_capacity(cell_norm.len());
        push_collapsed_inline(cell_norm, &mut collapsed);
        rendered.push(collapsed);
    }
    Some(rendered)
}

fn contains_nested_table_or_pre(cell: NodeRef<'_, DomNode>) -> bool {
    let mut stack: Vec<NodeRef<'_, DomNode>> = cell.children().collect();
    while let Some(node) = stack.pop() {
        if let Some(el) = node.value().as_element() {
            if matches!(el.tag(), "tr" | "pre" | "table") {
                return true;
            }
            stack.extend(node.children());
        }
    }
    false
}

fn inline_char_len_exceeds(cell: NodeRef<'_, DomNode>, limit: usize) -> bool {
    let mut count = 0usize;
    let mut prev_space = false;
    let mut stack: Vec<NodeRef<'_, DomNode>> = cell.children().collect();
    stack.reverse();

    while let Some(node) = stack.pop() {
        match node.value() {
            DomNode::Text(t) => {
                for ch in t.chars() {
                    if ch.is_whitespace() {
                        if !prev_space {
                            count += 1;
                            prev_space = true;
                        }
                    } else {
                        count += 1;
                        prev_space = false;
                    }
                    if count > limit {
                        return true;
                    }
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
    false
}

/// Resolves `address` relative to `base_url` using WHATWG URL joining.
#[must_use]
pub fn resolve_url(base_url: &str, base_parsed: Option<&Url>, address: &str) -> Option<String> {
    if let Some(base) = base_parsed {
        base.join(address).ok().map(String::from)
    } else if let Ok(base) = Url::parse(base_url) {
        base.join(address).ok().map(String::from)
    } else {
        Url::parse(address).ok().map(String::from)
    }
}

/// Normalizes raw rendered Markdown lines into final compact Markdown output.
pub fn normalize_markdown(raw: &str, out: &mut String) {
    let mut code = false;
    let mut started = false;
    let mut blank_run = 0usize;

    for raw_line in raw.split('\n') {
        let trimmed = raw_line.trim();
        let line = if trimmed == "```" {
            code = !code;
            "```"
        } else if code {
            raw_line.trim_end()
        } else {
            trimmed
        };

        if line.is_empty() {
            if started {
                blank_run += 1;
            }
        } else {
            if started {
                if blank_run == 0 {
                    out.push('\n');
                } else {
                    out.push_str("\n\n");
                }
            }
            out.push_str(line);
            started = true;
            blank_run = 0;
        }
    }
}

pub(crate) fn render_plain_text_nodes(
    doc: &Document,
    roots: &[NodeId],
    pruned: Option<&HashSet<NodeId>>,
    scratch: &mut String,
) -> String {
    scratch.clear();
    let mut stack: Vec<NodeRef<'_, DomNode>> =
        roots.iter().filter_map(|&id| doc.tree.get(id)).collect();
    stack.reverse();

    while let Some(node) = stack.pop() {
        match node.value() {
            DomNode::Text(t) => push_collapsed_inline(t, scratch),
            DomNode::Element(el) => {
                if !is_shown(el)
                    || (el.tag() == "template" && !has_child_element(node))
                    || pruned.is_some_and(|set| set.contains(&node.id()))
                {
                    continue;
                }
                if BLOCKS.contains(&el.tag()) || HEADINGS.contains(&el.tag()) || el.tag() == "br" {
                    scratch.push('\n');
                }
                let start = stack.len();
                stack.extend(node.children());
                stack[start..].reverse();
            }
            _ => {}
        }
    }

    let mut out = String::with_capacity(scratch.len());
    normalize_markdown(scratch, &mut out);
    out
}

pub(crate) fn render_clean_html_nodes(
    doc: &Document,
    roots: &[NodeId],
    scratch: &mut String,
) -> String {
    enum HtmlFrame<'a> {
        Enter(NodeRef<'a, DomNode>),
        Close(&'a str),
    }

    scratch.clear();
    let mut stack: Vec<HtmlFrame<'_>> = roots
        .iter()
        .filter_map(|&id| doc.tree.get(id))
        .map(HtmlFrame::Enter)
        .collect();
    stack.reverse();

    while let Some(frame) = stack.pop() {
        match frame {
            HtmlFrame::Enter(node) => match node.value() {
                DomNode::Text(t) => push_escaped_html(t, scratch),
                DomNode::Element(el) => {
                    if !is_shown(el) {
                        continue;
                    }
                    let tag = el.tag();
                    scratch.push('<');
                    scratch.push_str(tag);
                    for (q, v) in el.attrs_iter() {
                        scratch.push(' ');
                        scratch.push_str(&q.local);
                        scratch.push_str("=\"");
                        push_escaped_attr(v, scratch);
                        scratch.push('"');
                    }
                    scratch.push('>');
                    if !is_void_element(tag) {
                        stack.push(HtmlFrame::Close(tag));
                        let start = stack.len();
                        for child in node.children() {
                            stack.push(HtmlFrame::Enter(child));
                        }
                        stack[start..].reverse();
                    }
                }
                _ => {}
            },
            HtmlFrame::Close(tag) => {
                scratch.push_str("</");
                scratch.push_str(tag);
                scratch.push('>');
            }
        }
    }

    scratch.clone()
}

fn is_void_element(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "source"
            | "track"
            | "wbr"
    )
}

fn push_escaped_html(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

fn push_escaped_attr(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

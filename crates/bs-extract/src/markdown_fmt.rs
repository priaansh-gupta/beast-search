//! URL resolution, Markdown line normalization, plain-text extraction, and
//! cleaned HTML serialization helpers for [`crate::markdown`].

use std::collections::HashSet;

use bs_core::compact::{FenceMarker, sanitize_fence_info};
use ego_tree::{NodeId, NodeRef};
use url::Url;

use crate::markdown::{BLOCKS, CELL, HEADINGS, has_child_element, is_shown, render_node_iterative};
use crate::parser::{Document, DomNode, collect_descendant_text, push_collapsed_inline};

/// Parses an HTML span attribute value (`colspan` or `rowspan`) using leading
/// ASCII digits; returns `None` when empty or non-numeric.
fn parse_span_attr(val: &str) -> Option<usize> {
    let s = val.trim();
    let digits_end = s.bytes().take_while(u8::is_ascii_digit).count();
    if digits_end == 0 {
        return None;
    }
    s[..digits_end].parse::<usize>().ok()
}

/// Returns `true` if any visible `<td>`/`<th>` inside `table` declares
/// `colspan > 1`, `rowspan > 1`, or `rowspan == 0` (span remaining rows).
pub(crate) fn table_has_spans(table: NodeRef<'_, DomNode>) -> bool {
    let mut stack: Vec<NodeRef<'_, DomNode>> = table.children().collect();
    while let Some(node) = stack.pop() {
        if let Some(el) = node.value().as_element() {
            if !is_shown(el) {
                continue;
            }
            if matches!(el.tag(), "td" | "th") {
                let cs = el.attr("colspan").and_then(parse_span_attr).unwrap_or(1);
                let rs = el.attr("rowspan").and_then(parse_span_attr).unwrap_or(1);
                if cs > 1 || rs > 1 || rs == 0 {
                    return true;
                }
            } else if el.tag() != "table" {
                stack.extend(node.children());
            }
        }
    }
    false
}

/// Renders a data table that contains `colspan`/`rowspan` into a rectangular
/// grid of Markdown cell strings, safely padding spanned slots with `""`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_table_with_spans(
    table: NodeRef<'_, DomNode>,
    base_url: &str,
    base_parsed: Option<&Url>,
    cell_raw: &mut String,
    cell_norm: &mut String,
    no_links: bool,
) -> Option<Vec<Vec<String>>> {
    let mut tr_nodes = Vec::new();
    collect_table_rows(table, &mut tr_nodes);
    if tr_nodes.is_empty() {
        return None;
    }

    let total_rows = tr_nodes.len();
    let mut rows = Vec::with_capacity(total_rows);
    let mut pending_rowspans: Vec<usize> = Vec::new();

    for (row_idx, tr) in tr_nodes.into_iter().enumerate() {
        let mut cells = Vec::new();
        for child in tr.children() {
            match child.value() {
                DomNode::Text(t) if !t.trim().is_empty() => return None,
                DomNode::Element(el) if is_shown(el) => {
                    if !matches!(el.tag(), "td" | "th")
                        || contains_nested_table_or_pre(child)
                        || inline_char_len_exceeds(child, CELL)
                    {
                        return None;
                    }
                    cells.push(child);
                }
                _ => {}
            }
        }
        if cells.is_empty() && pending_rowspans.iter().all(|&r| r == 0) {
            continue;
        }

        let mut rendered_row = Vec::new();
        let mut col = 0usize;
        let mut cell_iter = cells.into_iter().peekable();

        while cell_iter.peek().is_some() || col < pending_rowspans.len() {
            if col < pending_rowspans.len() && pending_rowspans[col] > 0 {
                pending_rowspans[col] -= 1;
                rendered_row.push(String::new());
                col += 1;
                continue;
            }
            if let Some(cell) = cell_iter.next() {
                let el = cell.value().as_element()?;
                let colspan = el
                    .attr("colspan")
                    .and_then(parse_span_attr)
                    .unwrap_or(1)
                    .clamp(1, 32);
                let rowspan = match el.attr("rowspan").and_then(parse_span_attr) {
                    Some(0) => total_rows.saturating_sub(row_idx).clamp(1, 64),
                    Some(n) => n.clamp(1, 64),
                    None => 1,
                };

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
                    None,
                );
                cell_norm.clear();
                normalize_markdown(cell_raw, cell_norm);
                let mut collapsed = String::with_capacity(cell_norm.len());
                push_collapsed_inline(cell_norm, &mut collapsed);

                for offset in 0..colspan {
                    if offset == 0 {
                        rendered_row.push(collapsed.trim().to_owned());
                    } else {
                        rendered_row.push(String::new());
                    }
                    if rowspan > 1 {
                        let target = col + offset;
                        if pending_rowspans.len() <= target {
                            pending_rowspans.resize(target + 1, 0);
                        }
                        pending_rowspans[target] = rowspan - 1;
                    }
                }
                col += colspan;
            } else {
                rendered_row.push(String::new());
                col += 1;
            }
        }
        rows.push(rendered_row);
    }

    Some(rows)
}

fn collect_table_rows<'a>(node: NodeRef<'a, DomNode>, out: &mut Vec<NodeRef<'a, DomNode>>) {
    for child in node.children() {
        let Some(el) = child.value().as_element() else {
            continue;
        };
        if !is_shown(el) {
            continue;
        }
        match el.tag() {
            "tr" => out.push(child),
            "thead" | "tbody" | "tfoot" => collect_table_rows(child, out),
            _ => {}
        }
    }
}

/// Converts a `<math>` element to compact LaTeX, preferring embedded
/// `<annotation encoding="application/x-tex">` when present.
pub(crate) fn render_math_to_latex(math: NodeRef<'_, DomNode>) -> String {
    if let Some(tex) = find_tex_annotation(math) {
        return tex;
    }
    let mut out = String::new();
    render_mathml_node(math, &mut out);
    out.trim().to_owned()
}

fn find_tex_annotation(root: NodeRef<'_, DomNode>) -> Option<String> {
    let mut stack: Vec<NodeRef<'_, DomNode>> = root.children().collect();
    stack.reverse();
    while let Some(node) = stack.pop() {
        if let Some(el) = node.value().as_element() {
            if el.tag() == "annotation"
                && el
                    .attr("encoding")
                    .is_some_and(|enc| enc.to_ascii_lowercase().contains("tex"))
            {
                let mut raw = String::new();
                collect_descendant_text(node, &mut raw);
                let trimmed = raw.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_owned());
                }
            } else {
                let start = stack.len();
                stack.extend(node.children());
                stack[start..].reverse();
            }
        }
    }
    None
}

fn render_mathml_node(node: NodeRef<'_, DomNode>, out: &mut String) {
    match node.value() {
        DomNode::Text(t) => {
            let trimmed = t.trim();
            if !trimmed.is_empty() {
                out.push_str(trimmed);
            }
        }
        DomNode::Element(el) => {
            let children: Vec<NodeRef<'_, DomNode>> = node
                .children()
                .filter(|c| match c.value() {
                    DomNode::Text(t) => !t.trim().is_empty(),
                    DomNode::Element(_) => true,
                    _ => false,
                })
                .collect();

            match el.tag() {
                "annotation" | "annotation-xml" => {}
                "mfrac" if children.len() >= 2 => {
                    out.push_str("\\frac{");
                    render_mathml_node(children[0], out);
                    out.push_str("}{");
                    render_mathml_node(children[1], out);
                    out.push('}');
                }
                "msup" if children.len() >= 2 => {
                    render_mathml_node(children[0], out);
                    out.push_str("^{");
                    render_mathml_node(children[1], out);
                    out.push('}');
                }
                "msub" if children.len() >= 2 => {
                    render_mathml_node(children[0], out);
                    out.push_str("_{");
                    render_mathml_node(children[1], out);
                    out.push('}');
                }
                "msubsup" if children.len() >= 3 => {
                    render_mathml_node(children[0], out);
                    out.push_str("_{");
                    render_mathml_node(children[1], out);
                    out.push_str("}^{");
                    render_mathml_node(children[2], out);
                    out.push('}');
                }
                "msqrt" => {
                    out.push_str("\\sqrt{");
                    for child in children {
                        render_mathml_node(child, out);
                    }
                    out.push('}');
                }
                "mroot" if children.len() >= 2 => {
                    out.push_str("\\sqrt[");
                    render_mathml_node(children[1], out);
                    out.push_str("]{");
                    render_mathml_node(children[0], out);
                    out.push('}');
                }
                "mi" | "mn" | "mo" | "mtext" | "ms" => {
                    let mut raw = String::new();
                    collect_descendant_text(node, &mut raw);
                    let trimmed = raw.trim();
                    if !trimmed.is_empty() {
                        out.push_str(trimmed);
                    }
                }
                _ => {
                    for child in children {
                        render_mathml_node(child, out);
                    }
                }
            }
        }
        _ => {}
    }
}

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

fn strip_footnote_backref(line: &str) -> &str {
    let Some(rest) = line.strip_prefix("[^") else {
        return line;
    };
    let Some(colon) = rest.find("]:") else {
        return line;
    };
    if colon == 0 {
        return line;
    }
    line.trim_end_matches(|c: char| {
        c.is_whitespace() || matches!(c, '↩' | '↑' | '\u{fe0e}' | '\u{fe0f}')
    })
}

/// Normalizes raw rendered Markdown lines into final compact Markdown output.
pub fn normalize_markdown(raw: &str, out: &mut String) {
    let mut fence: Option<FenceMarker> = None;
    let mut started = false;
    let mut blank_run = 0usize;
    let mut sanitized_fence = String::new();

    for raw_line in raw.split('\n') {
        let trimmed = raw_line.trim();
        let line: &str = if let Some(open) = fence {
            if open.is_close(raw_line) {
                fence = None;
                sanitized_fence.clear();
                for _ in 0..open.len {
                    sanitized_fence.push(char::from(open.ch));
                }
                &sanitized_fence
            } else {
                raw_line.trim_end()
            }
        } else if let Some(open) = FenceMarker::parse_open(raw_line) {
            fence = Some(open);
            sanitized_fence.clear();
            for _ in 0..open.len {
                sanitized_fence.push(char::from(open.ch));
            }
            let info = sanitize_fence_info(&trimmed[open.len..]);
            if !info.is_empty() {
                sanitized_fence.push_str(&info);
            }
            &sanitized_fence
        } else {
            strip_footnote_backref(trimmed)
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
    raw: bool,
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
                DomNode::Doctype => {
                    if raw {
                        scratch.push_str("<!doctype html>");
                    }
                }
                DomNode::Text(t) => {
                    let in_raw_text = raw
                        && node
                            .parent()
                            .and_then(|p| p.value().as_element())
                            .is_some_and(|el| matches!(el.tag(), "script" | "style"));
                    if in_raw_text {
                        scratch.push_str(t);
                    } else {
                        push_escaped_html(t, scratch);
                    }
                }
                DomNode::Element(el) => {
                    if !raw && !is_shown(el) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_markdown_syncs_nested_and_tilde_fences() {
        let raw = "Intro\n\n````md  \n```rust\nlet x = 1;  \n```\n  keep indent\n````\n\n~~~\n  tilde body  \n~~~\n\nAfter";
        let mut out = String::new();
        normalize_markdown(raw, &mut out);
        assert!(out.contains("````md\n```rust\nlet x = 1;\n```\n  keep indent\n````"));
        assert!(out.contains("~~~\n  tilde body\n~~~"));
        assert!(out.ends_with("\n\nAfter"));
    }

    #[test]
    fn normalize_markdown_ignores_shorter_closer_and_sanitizes_info() {
        let raw = "````rust; evil\n```\nstill inside fence\n````\nOutside";
        let mut out = String::new();
        normalize_markdown(raw, &mut out);
        assert!(
            !out.contains(';'),
            "fence info should be sanitized: {out:?}"
        );
        assert!(out.contains("```\nstill inside fence\n````\nOutside"));
    }
}

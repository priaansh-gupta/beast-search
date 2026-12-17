//! Zero-allocation scratch-buffer Markdown, plain-text, and HTML extraction.
//!
//! LLM-clean Markdown extractor: drops boilerplate tags
//! and ARIA roles, preserves `<template>` elements with child elements while
//! stripping text-only `<template>` config blobs, renders `<pre>` code fences,
//! formats data tables vs layout tables using the `CELL = 1000` heuristic,
//! resolves `[label](abs_url)` links (`MAX_ADDRESS = 500`), and applies the
//! `<main>` / `<article>` dominant-content check (`len * 2 > total`).

use std::collections::HashSet;

use bs_core::error::Result;
use bs_core::traits::{ExtractFormat, ExtractOptions, ExtractedPage, PruneMode};
use ego_tree::{NodeId, NodeRef};
use url::Url;

use crate::markdown_fmt::{render_clean_html_nodes, render_plain_text_nodes, render_table_row};
use crate::meta_extract::{SPARSE_BODY_THRESHOLD, append_sparse_metadata};
use crate::parser::{
    Document, DomNode, ElementData, collect_descendant_text, push_collapsed_inline,
};
use crate::postprocess::{
    LinkCollector, collect_links_subtree, prepend_outline, truncate_fence_safe,
};
use crate::prune::compute_pruned_nodes;
use crate::selector;

pub use crate::markdown_fmt::{normalize_markdown, resolve_url};

/// Maximum resolved URL byte length rendered as a Markdown link.
pub const MAX_ADDRESS: usize = 500;

/// Maximum collapsed cell text character count for a single-line table row.
pub const CELL: usize = 1000;

const DROPPED: &[&str] = &[
    "script", "style", "noscript", "svg", "canvas", "iframe", "object", "head", "title", "nav",
    "footer", "aside", "button", "select", "textarea",
];

const DROPPED_ROLES: &[&str] = &[
    "navigation",
    "banner",
    "contentinfo",
    "complementary",
    "search",
    "dialog",
];

pub(crate) const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];

pub(crate) const BLOCKS: &[&str] = &[
    "address",
    "article",
    "blockquote",
    "details",
    "div",
    "dl",
    "dd",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "form",
    "header",
    "hr",
    "main",
    "ol",
    "p",
    "section",
    "summary",
    "table",
    "td",
    "th",
    "ul",
];

/// Returns `true` if `el` should be visible to a reader.
#[must_use]
pub fn is_shown(el: &ElementData) -> bool {
    let tag = el.tag();
    !DROPPED.contains(&tag)
        && !el.attr("role").is_some_and(|r| DROPPED_ROLES.contains(&r))
        && !el.has_attr("hidden")
        && el.attr("aria-hidden") != Some("true")
        && !el.attr("style").is_some_and(has_hidden_style)
}

fn has_hidden_style(style: &str) -> bool {
    style.split(';').any(|decl| {
        let Some((prop, val)) = decl.split_once(':') else {
            return false;
        };
        let p = prop.trim();
        let v = val.trim();
        (p.eq_ignore_ascii_case("display") && v.eq_ignore_ascii_case("none"))
            || (p.eq_ignore_ascii_case("visibility") && v.eq_ignore_ascii_case("hidden"))
    })
}

/// Extracts content from a parsed [`Document`] using `options` and reusable `scratch`.
pub fn extract_document(
    doc: &Document,
    options: &ExtractOptions,
    scratch: &mut String,
) -> Result<ExtractedPage> {
    extract_document_inner(doc, options, scratch, None)
}

/// Extracts content and outbound `<a href>` / `<area href>` links in a single pass.
pub fn extract_document_with_links(
    doc: &Document,
    options: &ExtractOptions,
    scratch: &mut String,
) -> Result<(ExtractedPage, Vec<String>)> {
    let mut collector = LinkCollector::default();
    let page = extract_document_inner(doc, options, scratch, Some(&mut collector))?;
    Ok((page, collector.links))
}

fn extract_document_inner(
    doc: &Document,
    options: &ExtractOptions,
    scratch: &mut String,
    mut links_out: Option<&mut LinkCollector>,
) -> Result<ExtractedPage> {
    let title = doc.title();
    let link_count = doc.link_count();

    let roots: Vec<NodeId> = if let Some(css) = options.css_selector.as_deref() {
        selector::select_node_ids(doc, css)?
    } else {
        doc.tree.root().children().map(|c| c.id()).collect()
    };

    let dominant_container = if options.css_selector.is_none() {
        find_single_dominant_container(doc)
    } else {
        None
    };
    let pruned = (options.prune_mode == PruneMode::Balanced
        && options.css_selector.is_none()
        && dominant_container.is_none())
    .then(|| compute_pruned_nodes(doc));

    let text = match options.format {
        ExtractFormat::Markdown => {
            let mut full = render_markdown_nodes(
                doc,
                &roots,
                &options.base_url,
                scratch,
                options.no_links,
                pruned.as_ref(),
                links_out.as_deref_mut(),
            );
            if options.main_content_only
                && let Some(main_id) = dominant_container
            {
                let main_text = render_markdown_nodes(
                    doc,
                    &[main_id],
                    &options.base_url,
                    scratch,
                    options.no_links,
                    None,
                    None,
                );
                if main_text.chars().count() * 2 > full.chars().count() {
                    full = main_text;
                }
            }
            if options.css_selector.is_none() && full.trim().chars().count() < SPARSE_BODY_THRESHOLD
            {
                append_sparse_metadata(doc, &mut full);
            }
            if options.outline {
                full = prepend_outline(&full);
            }
            if let Some(limit) = options.max_chars {
                full = truncate_fence_safe(&full, limit);
            }
            full
        }
        ExtractFormat::Text => {
            if let Some(collector) = links_out {
                let base_parsed = Url::parse(&options.base_url).ok();
                for &root_id in &roots {
                    if let Some(node) = doc.tree.get(root_id) {
                        collect_links_subtree(
                            node,
                            &options.base_url,
                            base_parsed.as_ref(),
                            collector,
                        );
                    }
                }
            }
            let mut full = render_plain_text_nodes(doc, &roots, pruned.as_ref(), scratch);
            if options.css_selector.is_none() && full.trim().chars().count() < SPARSE_BODY_THRESHOLD
            {
                append_sparse_metadata(doc, &mut full);
            }
            if let Some(limit) = options.max_chars {
                full = truncate_fence_safe(&full, limit);
            }
            full
        }
        ExtractFormat::Html => {
            if let Some(collector) = links_out {
                let base_parsed = Url::parse(&options.base_url).ok();
                for &root_id in &roots {
                    if let Some(node) = doc.tree.get(root_id) {
                        collect_links_subtree(
                            node,
                            &options.base_url,
                            base_parsed.as_ref(),
                            collector,
                        );
                    }
                }
            }
            render_clean_html_nodes(doc, &roots, scratch)
        }
    };

    Ok(ExtractedPage {
        url: options.base_url.clone(),
        title,
        text,
        link_count,
    })
}

fn find_single_dominant_container(doc: &Document) -> Option<NodeId> {
    let mut mains: Vec<NodeId> = Vec::new();
    let mut articles: Vec<NodeId> = Vec::new();

    for node in doc.tree.nodes() {
        if let Some(el) = node.value().as_element() {
            match el.tag() {
                "main" => mains.push(node.id()),
                "article" => articles.push(node.id()),
                _ => {}
            }
        }
    }

    if mains.len() == 1 {
        Some(mains[0])
    } else if mains.is_empty() && articles.len() == 1 {
        Some(articles[0])
    } else {
        None
    }
}

fn render_markdown_nodes(
    doc: &Document,
    roots: &[NodeId],
    base_url: &str,
    scratch: &mut String,
    no_links: bool,
    pruned: Option<&HashSet<NodeId>>,
    mut links_out: Option<&mut LinkCollector>,
) -> String {
    scratch.clear();
    let base_parsed = Url::parse(base_url).ok();
    let mut cell_raw = String::new();
    let mut cell_norm = String::new();

    for &root_id in roots {
        if let Some(node) = doc.tree.get(root_id) {
            render_node_iterative(
                node,
                base_url,
                base_parsed.as_ref(),
                scratch,
                &mut cell_raw,
                &mut cell_norm,
                no_links,
                pruned,
                links_out.as_deref_mut(),
            );
        }
    }

    let mut out = String::with_capacity(scratch.len());
    normalize_markdown(scratch, &mut out);
    out
}

enum Frame<'a> {
    Enter(NodeRef<'a, DomNode>),
    ExitElement {
        tag: &'a str,
        href: Option<&'a str>,
        link_start: Option<usize>,
    },
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_node_iterative<'a>(
    root: NodeRef<'a, DomNode>,
    base_url: &str,
    base_parsed: Option<&Url>,
    scratch: &mut String,
    cell_raw: &mut String,
    cell_norm: &mut String,
    no_links: bool,
    pruned: Option<&HashSet<NodeId>>,
    mut links_out: Option<&mut LinkCollector>,
) {
    let mut stack = vec![Frame::Enter(root)];

    while let Some(frame) = stack.pop() {
        match frame {
            Frame::Enter(node) => match node.value() {
                DomNode::Text(text) => {
                    let prev_space = scratch.ends_with(' ');
                    let mut combined_space = prev_space;
                    push_inline_coalescing(text, scratch, &mut combined_space);
                }
                DomNode::Element(el) => {
                    let tag = el.tag();
                    let is_pruned = pruned.is_some_and(|set| set.contains(&node.id()));
                    if !is_shown(el) || is_pruned {
                        if let Some(collector) = links_out.as_deref_mut() {
                            collect_links_subtree(node, base_url, base_parsed, collector);
                        }
                        continue;
                    }
                    if tag == "template" && !has_child_element(node) {
                        continue;
                    }
                    if let Some(collector) = links_out.as_deref_mut()
                        && matches!(tag, "a" | "area")
                        && let Some(href) = el.attr("href")
                    {
                        collector.push_raw(base_url, base_parsed, href);
                    }
                    if tag == "pre" {
                        scratch.push_str("\n\n```\n");
                        let pre_start = scratch.len();
                        collect_descendant_text(node, scratch);
                        trim_newlines_in_place(scratch, pre_start);
                        scratch.push_str("\n```\n\n");
                        continue;
                    }
                    if tag == "tr"
                        && let Some(row) = render_table_row(
                            node,
                            base_url,
                            base_parsed,
                            cell_raw,
                            cell_norm,
                            no_links,
                        )
                    {
                        if let Some(collector) = links_out.as_deref_mut() {
                            collect_links_subtree(node, base_url, base_parsed, collector);
                        }
                        if row.iter().any(|c| !c.is_empty()) {
                            scratch.push_str("\n| ");
                            for (i, cell) in row.iter().enumerate() {
                                if i > 0 {
                                    scratch.push_str(" | ");
                                }
                                scratch.push_str(cell);
                            }
                        }
                        continue;
                    }

                    if tag == "br" {
                        scratch.push('\n');
                    } else if BLOCKS.contains(&tag) {
                        scratch.push_str("\n\n");
                    } else if let Some(level) = heading_level(tag) {
                        scratch.push_str("\n\n");
                        for _ in 0..level {
                            scratch.push('#');
                        }
                        scratch.push(' ');
                    } else if tag == "li" {
                        scratch.push_str("\n- ");
                    }

                    let link_start = (tag == "a").then_some(scratch.len());
                    let href = if tag == "a" { el.attr("href") } else { None };
                    stack.push(Frame::ExitElement {
                        tag,
                        href,
                        link_start,
                    });

                    let insert_at = stack.len();
                    for child in node.children() {
                        stack.push(Frame::Enter(child));
                    }
                    stack[insert_at..].reverse();
                }
                _ => {}
            },
            Frame::ExitElement {
                tag,
                href,
                link_start,
            } => {
                if let Some(start) = link_start
                    && !no_links
                {
                    apply_markdown_link(scratch, start, base_url, base_parsed, href.unwrap_or(""));
                }
                if BLOCKS.contains(&tag) || HEADINGS.contains(&tag) {
                    scratch.push_str("\n\n");
                }
            }
        }
    }
}

fn push_inline_coalescing(input: &str, out: &mut String, _prev_space: &mut bool) {
    push_collapsed_inline(input, out);
}

pub(crate) fn has_child_element(node: NodeRef<'_, DomNode>) -> bool {
    node.children().any(|c| c.value().is_element())
}

fn heading_level(tag: &str) -> Option<usize> {
    match tag {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        "h4" => Some(4),
        "h5" => Some(5),
        "h6" => Some(6),
        _ => None,
    }
}

fn trim_newlines_in_place(buf: &mut String, start: usize) {
    while buf.len() > start && buf.ends_with('\n') {
        buf.pop();
    }
    let lead = buf[start..].bytes().take_while(|&b| b == b'\n').count();
    if lead > 0 {
        buf.drain(start..start + lead);
    }
}

fn apply_markdown_link(
    scratch: &mut String,
    start: usize,
    base_url: &str,
    base_parsed: Option<&Url>,
    raw_href: &str,
) {
    let Some(href) = resolve_url(base_url, base_parsed, raw_href) else {
        return;
    };
    if !href.starts_with("http://") && !href.starts_with("https://") {
        return;
    }
    if href.len() > MAX_ADDRESS {
        return;
    }
    let href_no_frag = href.split('#').next().unwrap_or(&href);
    let base_canonical = base_parsed.map_or(base_url, Url::as_str);
    let base_no_frag = base_canonical.split('#').next().unwrap_or(base_canonical);
    if href_no_frag == base_no_frag {
        return;
    }

    let trimmed_end = scratch[start..].trim_end().len();
    let end = start + trimmed_end;
    let trimmed_start = scratch[start..end].trim_start().len();
    let lead = (end - start) - trimmed_start;
    if trimmed_start == 0 {
        return;
    }

    scratch.truncate(end);
    if lead > 0 {
        scratch.drain(start..start + lead);
    }
    scratch.insert(start, '[');
    scratch.push_str("](");
    scratch.push_str(&href);
    scratch.push(')');
}

//! Readability DOM pruning powered by `dom_smoothie` with safety guards.
//!
//! Activated only when `PruneMode::Balanced` is selected and no single
//! dominant `<main>` or `<article>` container is present. Uses `dom_smoothie`
//! as the single Readability pruning engine (no competing heuristic pruner)
//! while preserving `has-`/`no-` wrapper guards and the `MIN_KEPT_CHARS`
//! safety floor.

use std::collections::HashSet;

use dom_smoothie::{Config as ReadabilityConfig, Readability, TextMode};
use ego_tree::{NodeId, NodeRef};
use url::Url;

use crate::markdown::is_shown;
use crate::parser::{Document, DomNode};

/// Minimum kept visible characters before pruning is aborted on pages with `>= MIN_KEPT_CHARS`.
const MIN_KEPT_CHARS: usize = 250;

/// Maximum DOM elements passed to `dom_smoothie` to bound pathological pages.
const MAX_READABILITY_ELEMENTS: usize = 50_000;

/// Compact Readability article extracted by `dom_smoothie`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadableArticle {
    /// Article title extracted from document metadata or headings.
    pub title: String,
    /// Optional author byline.
    pub byline: Option<String>,
    /// Optional excerpt/summary.
    pub excerpt: Option<String>,
    /// Cleaned main-content HTML snippet.
    pub content_html: String,
    /// Plain text of the extracted main content.
    pub text_content: String,
    /// Reported character length of `text_content`.
    pub length: usize,
}

/// Extracts the primary readable article from raw HTML using `dom_smoothie`.
///
/// Relative or malformed `url` values are ignored cleanly rather than failing
/// with `ReadabilityError::BadDocumentURL`.
pub fn extract_readable_article(html: &str, url: Option<&str>) -> Result<ReadableArticle, String> {
    let abs_url =
        url.filter(|u| Url::parse(u).is_ok_and(|p| matches!(p.scheme(), "http" | "https")));
    let cfg = ReadabilityConfig {
        max_elements_to_parse: MAX_READABILITY_ELEMENTS,
        char_threshold: MIN_KEPT_CHARS,
        disable_json_ld: true,
        text_mode: TextMode::Raw,
        ..ReadabilityConfig::default()
    };
    let mut reader =
        Readability::new(html, abs_url, Some(cfg)).map_err(|e| format!("readability init: {e}"))?;
    let article = reader
        .parse()
        .map_err(|e| format!("readability parse: {e}"))?;
    Ok(ReadableArticle {
        title: article.title,
        byline: article.byline,
        excerpt: article.excerpt,
        content_html: article.content.to_string(),
        text_content: article.text_content.to_string(),
        length: article.length,
    })
}

/// Computes the set of DOM node IDs to prune under `PruneMode::Balanced`
/// using `dom_smoothie` as the single Readability pruning engine.
///
/// Includes a safety backup guard: if pruning would reduce visible text below
/// `total / 7` (or below `250` chars when the page has `>= 250` chars), pruning
/// is aborted and an empty set is returned.
#[must_use]
#[optimize(speed)]
pub fn compute_pruned_nodes(doc: &Document) -> HashSet<NodeId> {
    let mut pruned = HashSet::new();
    let Some(root) = find_body_or_root(doc) else {
        return pruned;
    };

    let total_metrics = measure_subtree(root, None);
    if total_metrics.text_len == 0 {
        return pruned;
    }

    let mut id_map: Vec<NodeId> = Vec::new();
    let mut html = String::with_capacity(total_metrics.text_len.saturating_mul(2).max(256));
    html.push_str("<!DOCTYPE html><html><head><title>");
    push_escaped_text(&doc.title(), &mut html);
    html.push_str("</title></head><body>");
    serialize_body_children(root, &mut id_map, &mut html);
    html.push_str("</body></html>");

    let abs_url = (!doc.base_url.is_empty())
        .then_some(doc.base_url.as_str())
        .filter(|u| Url::parse(u).is_ok_and(|p| matches!(p.scheme(), "http" | "https")));
    let cfg = ReadabilityConfig {
        max_elements_to_parse: MAX_READABILITY_ELEMENTS,
        char_threshold: MIN_KEPT_CHARS,
        disable_json_ld: true,
        text_mode: TextMode::Raw,
        ..ReadabilityConfig::default()
    };

    let Ok(reader) = Readability::new(html.as_str(), abs_url, Some(cfg)) else {
        return pruned;
    };
    let Ok(extracted) = reader.extract() else {
        return pruned;
    };

    // Collect every `data-bs-idx` surviving inside `dom_smoothie`'s extracted root.
    let mut kept_nodes: HashSet<NodeId> = HashSet::new();
    let root_node = extracted.root();
    if let Some(idx) = root_node
        .attr("data-bs-idx")
        .and_then(|s| s.parse::<usize>().ok())
        && let Some(&nid) = id_map.get(idx)
    {
        mark_kept_with_ancestors(doc, root.id(), nid, &mut kept_nodes);
    }
    for desc in root_node.descendants() {
        if let Some(idx) = desc
            .attr("data-bs-idx")
            .and_then(|s| s.parse::<usize>().ok())
            && let Some(&nid) = id_map.get(idx)
        {
            mark_kept_with_ancestors(doc, root.id(), nid, &mut kept_nodes);
        }
    }

    if kept_nodes.is_empty() {
        return pruned;
    }

    collect_removed_subtrees(root, &kept_nodes, &mut pruned);

    if !pruned.is_empty() {
        let kept_metrics = measure_subtree(root, Some(&pruned));
        if kept_metrics.text_len * 7 <= total_metrics.text_len
            || (total_metrics.text_len >= MIN_KEPT_CHARS && kept_metrics.text_len < MIN_KEPT_CHARS)
        {
            pruned.clear();
        }
    }

    pruned
}

fn mark_kept_with_ancestors(
    doc: &Document,
    stop_at: NodeId,
    nid: NodeId,
    kept: &mut HashSet<NodeId>,
) {
    let mut cur = doc.tree.get(nid);
    while let Some(node) = cur {
        if !kept.insert(node.id()) || node.id() == stop_at {
            break;
        }
        cur = node.parent();
    }
}

fn collect_removed_subtrees(
    root: NodeRef<'_, DomNode>,
    kept_nodes: &HashSet<NodeId>,
    pruned: &mut HashSet<NodeId>,
) {
    let mut stack: Vec<NodeRef<'_, DomNode>> = root.children().collect();
    stack.reverse();

    while let Some(cur) = stack.pop() {
        let Some(el) = cur.value().as_element() else {
            continue;
        };
        if !is_shown(el) {
            continue;
        }
        if matches!(el.tag(), "html" | "body" | "main" | "article") {
            let start = stack.len();
            stack.extend(cur.children());
            stack[start..].reverse();
            continue;
        }
        if !kept_nodes.contains(&cur.id()) {
            pruned.insert(cur.id());
            continue;
        }
        let start = stack.len();
        stack.extend(cur.children());
        stack[start..].reverse();
    }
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

fn serialize_body_children(
    parent: NodeRef<'_, DomNode>,
    id_map: &mut Vec<NodeId>,
    out: &mut String,
) {
    for child in parent.children() {
        serialize_node(child, id_map, out);
    }
}

fn serialize_node(node: NodeRef<'_, DomNode>, id_map: &mut Vec<NodeId>, out: &mut String) {
    match node.value() {
        DomNode::Text(t) => push_escaped_text(t, out),
        DomNode::Element(el) => {
            if !is_shown(el) {
                return;
            }
            let tag = el.tag();
            if matches!(tag, "script" | "style" | "noscript") {
                return;
            }
            let idx = id_map.len();
            id_map.push(node.id());

            out.push('<');
            out.push_str(tag);
            out.push_str(" data-bs-idx=\"");
            out.push_str(&idx.to_string());
            out.push('"');

            if let Some(id) = el.id() {
                let sanitized = strip_guard_tokens(id);
                if !sanitized.is_empty() {
                    out.push_str(" id=\"");
                    push_escaped_attr(&sanitized, out);
                    out.push('"');
                }
            }
            if let Some(class) = el.attr("class") {
                let sanitized = strip_guard_tokens(class);
                if !sanitized.is_empty() {
                    out.push_str(" class=\"");
                    push_escaped_attr(&sanitized, out);
                    out.push('"');
                }
            }
            for name in ["role", "href", "src", "alt", "aria-hidden"] {
                if let Some(val) = el.attr(name) {
                    out.push(' ');
                    out.push_str(name);
                    out.push_str("=\"");
                    push_escaped_attr(val, out);
                    out.push('"');
                }
            }

            out.push('>');
            if is_void_tag(tag) {
                return;
            }
            for child in node.children() {
                serialize_node(child, id_map, out);
            }
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
        _ => {}
    }
}

/// Strips `has-*` and `no-*` wrapper-guard tokens from `class`/`id` before
/// scoring in `dom_smoothie` so `<div class="layout has-sidebar no-ads">` is
/// not mistaken for a boilerplate sidebar/ad container.
fn strip_guard_tokens(val: &str) -> String {
    let mut kept = Vec::new();
    for tok in val.split_whitespace() {
        let lower = tok.to_ascii_lowercase();
        if lower.starts_with("has-") || lower.starts_with("no-") {
            continue;
        }
        kept.push(tok);
    }
    kept.join(" ")
}

fn is_void_tag(tag: &str) -> bool {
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
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn push_escaped_text(s: &str, out: &mut String) {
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
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

#[derive(Default)]
struct SubtreeMetrics {
    text_len: usize,
}

#[optimize(speed)]
fn measure_subtree(root: NodeRef<'_, DomNode>, pruned: Option<&HashSet<NodeId>>) -> SubtreeMetrics {
    let mut out = SubtreeMetrics::default();
    let mut stack = vec![root];

    while let Some(node) = stack.pop() {
        match node.value() {
            DomNode::Text(t) => {
                out.text_len += collapsed_len(t);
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
                let start = stack.len();
                stack.extend(node.children());
                stack[start..].reverse();
            }
            _ => {}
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

#[cfg(test)]
mod tests {
    use bs_core::traits::{ExtractOptions, Extractor, PruneMode};

    use super::*;
    use crate::BeastExtractor;

    #[test]
    fn wrapper_has_and_no_prefixed_tokens_are_not_pruned() {
        let html = br#"
        <html><body>
          <div class="layout has-sidebar no-ads no-comments">
            <p>Main article body that must stay intact despite wrapper classes. This realistic paragraph keeps the outer layout wrapper above the 100-char short-link density limit.</p>
            <div class="sidebar"><a href="/a">Link A</a> <a href="/b">Link B</a> Actual sidebar links</div>
          </div>
          <p class="article-body">Extra prose to keep page well above the 250 char minimum floor. Extra prose to keep page well above the 250 char minimum floor. Extra prose to keep page well above the 250 char minimum floor. Extra prose to keep page well above the 250 char minimum floor.</p>
        </body></html>"#;

        let mut opts = ExtractOptions::markdown("https://example.com/");
        opts.prune_mode = PruneMode::Balanced;
        let page = BeastExtractor::new().extract(html, &opts).unwrap();
        assert!(
            page.text
                .contains("Main article body that must stay intact"),
            "got: {:?}",
            page.text
        );
        assert!(
            !page.text.contains("Actual sidebar links"),
            "got: {:?}",
            page.text
        );
    }

    #[test]
    fn balanced_prune_enforces_250_char_floor() {
        let teaser = "Substantive article teaser with real information for readers. ".repeat(5); // ~310 chars
        let html = format!(
            "<html><body><div class=\"teaser\"><p>{teaser}</p></div><p>Short lead text.</p></body></html>"
        );
        let mut opts = ExtractOptions::markdown("https://example.com/");
        opts.prune_mode = PruneMode::Balanced;
        let page = BeastExtractor::new()
            .extract(html.as_bytes(), &opts)
            .unwrap();
        assert!(
            page.text.contains("Substantive article teaser"),
            "250-char floor should abort pruning; got: {:?}",
            page.text
        );
    }

    #[test]
    fn dom_smoothie_extracts_readable_article_and_strips_boilerplate() {
        let body = "This is an informative article paragraph explaining how Beast Search extracts clean main prose from noisy web pages without any external browser runtime. ".repeat(4);
        let html = format!(
            r#"<html><head><title>Clean Article</title></head><body>
              <nav><a href="/">Home</a> <a href="/about">About</a> <a href="/contact">Contact</a></nav>
              <article><h1>Clean Article</h1><p>{body}</p></article>
              <aside class="sidebar">Sponsored promo links and unrelated clutter.</aside>
              <footer>Copyright 2026 Example Corp.</footer>
            </body></html>"#
        );

        let article = extract_readable_article(&html, Some("https://example.com/post"))
            .expect("dom_smoothie should parse valid article");
        assert_eq!(article.title, "Clean Article");
        assert!(
            article
                .text_content
                .contains("informative article paragraph")
        );
        assert!(!article.text_content.contains("Sponsored promo links"));
        assert!(!article.text_content.contains("Copyright 2026"));
    }

    #[test]
    fn strip_guard_tokens_preserves_non_guard_classes() {
        assert_eq!(
            strip_guard_tokens("layout has-sidebar no-ads no-comments article-wrap"),
            "layout article-wrap"
        );
        assert_eq!(strip_guard_tokens("has-nav NO-PROMO"), "");
    }
}

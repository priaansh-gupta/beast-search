//! Opt-in compact interactive element outline (`@e1`, `@e2`, ...) for agents.
//!
//! Emits a high-signal structural map of visible headings, links, buttons,
//! forms, and inputs so LLM agents can inspect page affordances without
//! consuming full DOM or prose tokens.

use ego_tree::NodeRef;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::markdown::is_element_hidden;
use crate::markdown_fmt::resolve_url;
use crate::parser::{
    Document, DomNode, ElementData, collect_descendant_text, push_collapsed_inline,
};

const SKIP_SUBTREES: &[&str] = &["script", "style", "noscript", "svg", "canvas", "template"];

/// A single compact interactive or structural element reference (`@eN`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefItem {
    /// Stable sequential reference identifier (e.g., `"@e1"`).
    pub id: String,
    /// Semantic role (`"heading"`, `"link"`, `"button"`, `"input"`, `"select"`, `"textarea"`, `"form"`).
    pub role: String,
    /// Lowercase HTML tag name.
    pub tag: String,
    /// Concise visible label, heading text, placeholder, or `aria-label`.
    pub text: String,
    /// Resolved target URL for `<a href>` / `<area href>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    /// Element `type` attribute for `<input>` or `<button>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_type: Option<String>,
    /// Element `name` attribute for forms and form controls.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Heading level (`1..=6`) for `<h1>`–`<h6>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
}

/// Ordered collection of `@eN` interactive element references extracted from a page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefOutline {
    /// Extracted references in document order.
    pub items: Vec<RefItem>,
}

impl RefOutline {
    /// Formats all references into a compact newline-delimited agent outline.
    #[must_use]
    pub fn to_compact_text(&self) -> String {
        let mut out = String::new();
        for (idx, item) in self.items.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&item.id);
            out.push_str(" [");
            if let Some(level) = item.level {
                out.push('h');
                out.push_str(&level.to_string());
            } else if let Some(ref ty) = item.input_type
                && item.role == "input"
            {
                out.push_str("input:");
                out.push_str(ty);
            } else {
                out.push_str(&item.role);
            }
            out.push(']');

            if let Some(ref name) = item.name
                && !name.is_empty()
            {
                out.push_str(" name=");
                out.push_str(name);
            }
            if !item.text.is_empty() {
                out.push(' ');
                out.push_str(&item.text);
            }
            if let Some(ref href) = item.href {
                out.push_str(" -> ");
                out.push_str(href);
            }
        }
        out
    }

    /// Returns the number of extracted references.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when no references were extracted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Parses raw HTML bytes and extracts compact `@eN` interactive references.
#[must_use]
pub fn extract_refs_html(html: &[u8], base_url: &str, charset: Option<&str>) -> RefOutline {
    let doc = Document::parse(html, base_url, charset);
    extract_refs(&doc)
}

/// Extracts compact `@eN` interactive element references from a parsed [`Document`].
#[must_use]
pub fn extract_refs(doc: &Document) -> RefOutline {
    let base_parsed = Url::parse(&doc.base_url).ok();
    let mut items = Vec::new();
    let mut stack: Vec<NodeRef<'_, DomNode>> = doc.tree.root().children().collect();
    stack.reverse();

    while let Some(node) = stack.pop() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        let tag = el.tag();
        if SKIP_SUBTREES.contains(&tag) || is_element_hidden(el) {
            continue;
        }

        if let Some(item) = build_ref_item(
            node,
            el,
            items.len() + 1,
            &doc.base_url,
            base_parsed.as_ref(),
        ) {
            items.push(item);
        }

        let start = stack.len();
        stack.extend(node.children());
        stack[start..].reverse();
    }

    RefOutline { items }
}

fn build_ref_item(
    node: NodeRef<'_, DomNode>,
    el: &ElementData,
    seq: usize,
    base_url: &str,
    base_parsed: Option<&Url>,
) -> Option<RefItem> {
    let tag = el.tag();
    let id = format!("@e{seq}");

    match tag {
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let level = tag.as_bytes()[1].saturating_sub(b'0');
            let text = clean_node_text(node, el);
            if text.is_empty() {
                return None;
            }
            Some(RefItem {
                id,
                role: "heading".to_owned(),
                tag: tag.to_owned(),
                text,
                href: None,
                input_type: None,
                name: None,
                level: Some(level),
            })
        }
        "a" | "area" => {
            let raw_href = el.attr("href")?.trim();
            if raw_href.is_empty() {
                return None;
            }
            let href = resolve_url(base_url, base_parsed, raw_href)
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
                .unwrap_or_else(|| raw_href.to_owned());
            let text = clean_node_text(node, el);
            Some(RefItem {
                id,
                role: "link".to_owned(),
                tag: tag.to_owned(),
                text,
                href: Some(href),
                input_type: None,
                name: None,
                level: None,
            })
        }
        "button" => {
            let text = clean_node_text(node, el);
            let input_type = el.attr("type").map(str::to_owned);
            let name = el.attr("name").map(str::to_owned);
            Some(RefItem {
                id,
                role: "button".to_owned(),
                tag: tag.to_owned(),
                text,
                href: None,
                input_type,
                name,
                level: None,
            })
        }
        "input" => {
            let input_type = el.attr("type").map(|t| t.trim().to_ascii_lowercase());
            if input_type.as_deref() == Some("hidden") {
                return None;
            }
            let text = el
                .attr("aria-label")
                .or_else(|| el.attr("placeholder"))
                .or_else(|| el.attr("title"))
                .or_else(|| el.attr("value"))
                .map(collapse_trim)
                .unwrap_or_default();
            Some(RefItem {
                id,
                role: "input".to_owned(),
                tag: tag.to_owned(),
                text,
                href: None,
                input_type,
                name: el.attr("name").map(str::to_owned),
                level: None,
            })
        }
        "select" | "textarea" => {
            let text = el
                .attr("aria-label")
                .or_else(|| el.attr("placeholder"))
                .or_else(|| el.attr("title"))
                .map(collapse_trim)
                .unwrap_or_default();
            Some(RefItem {
                id,
                role: tag.to_owned(),
                tag: tag.to_owned(),
                text,
                href: None,
                input_type: None,
                name: el.attr("name").map(str::to_owned),
                level: None,
            })
        }
        "form" => {
            let action = el.attr("action").map(str::trim).filter(|a| !a.is_empty());
            let href = action.map(|raw| {
                resolve_url(base_url, base_parsed, raw).unwrap_or_else(|| raw.to_owned())
            });
            let text = el
                .attr("aria-label")
                .or_else(|| el.attr("id"))
                .map(collapse_trim)
                .unwrap_or_default();
            Some(RefItem {
                id,
                role: "form".to_owned(),
                tag: tag.to_owned(),
                text,
                href,
                input_type: el.attr("method").map(|m| m.trim().to_ascii_lowercase()),
                name: el.attr("name").map(str::to_owned),
                level: None,
            })
        }
        _ => None,
    }
}

fn clean_node_text(node: NodeRef<'_, DomNode>, el: &ElementData) -> String {
    let mut raw = String::new();
    collect_descendant_text(node, &mut raw);
    let collapsed = collapse_trim(&raw);
    if !collapsed.is_empty() {
        return truncate_label(&collapsed, 120);
    }
    el.attr("aria-label")
        .or_else(|| el.attr("alt"))
        .or_else(|| el.attr("title"))
        .map(|s| truncate_label(&collapse_trim(s), 120))
        .unwrap_or_default()
}

fn collapse_trim(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    push_collapsed_inline(input, &mut out);
    out.trim().to_owned()
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}...")
    } else {
        truncated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_compact_refs_and_skips_hidden_elements() {
        let html = br#"
        <html><body>
          <h1>Beast Search</h1>
          <nav><a href="/docs">Docs</a></nav>
          <a href="/hidden" style="display: none">Hidden Link</a>
          <a href="/aria-hidden" aria-hidden="true">Aria Hidden</a>
          <form name="login" action="/auth" method="POST">
            <input type="hidden" name="csrf" value="secret">
            <input type="email" name="email" placeholder="you@example.com">
            <button type="submit">Sign in</button>
          </form>
        </body></html>"#;

        let outline = extract_refs_html(html, "https://example.com/", Some("utf-8"));
        let ids: Vec<&str> = outline.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["@e1", "@e2", "@e3", "@e4", "@e5"]);

        let compact = outline.to_compact_text();
        assert!(compact.contains("@e1 [h1] Beast Search"));
        assert!(compact.contains("@e2 [link] Docs -> https://example.com/docs"));
        assert!(compact.contains("@e3 [form] name=login -> https://example.com/auth"));
        assert!(compact.contains("@e4 [input:email] name=email you@example.com"));
        assert!(compact.contains("@e5 [button] Sign in"));
        assert!(!compact.contains("Hidden Link"));
        assert!(!compact.contains("Aria Hidden"));
        assert!(!compact.contains("csrf"));
    }
}

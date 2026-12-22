//! HTML DOM parsing and inline `<script>` extraction via `scraper`.
//!
//! Parses untrusted challenge HTML documents using HTML5 parsing rules,
//! extracts executable inline `<script>` blocks in document order (skipping
//! external `src` scripts and non-JavaScript data blocks like
//! `type="application/json"`), and serializes a compact DOM snapshot for
//! [`crate::sandbox::QuickJsChallengeSolver`].

use scraper::{Html, Node};
use serde::Serialize;

/// Node kind discriminant for [`DomNode`].
pub(crate) const NODE_ELEMENT: u8 = 1;
/// Node kind discriminant for text nodes.
pub(crate) const NODE_TEXT: u8 = 3;
/// Node kind discriminant for comment nodes.
pub(crate) const NODE_COMMENT: u8 = 8;

/// Maximum DOM recursion depth while serializing HTML trees to JS.
const MAX_DOM_DEPTH: usize = 128;

/// Maximum serialized DOM nodes passed into QuickJS per challenge page.
const MAX_DOM_NODES: usize = 16_384;

/// Maximum HTML input size parsed for challenge script extraction (2 MiB).
const MAX_HTML_BYTES: usize = 2 * 1024 * 1024;

/// Compact DOM tree node serialized to JSON for the QuickJS DOM shim.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct DomNode {
    /// DOM node type (`1` = element, `3` = text, `8` = comment).
    pub kind: u8,
    /// Lowercase HTML tag name (empty for non-element nodes).
    pub tag: String,
    /// Element attributes `(name, value)`.
    pub attrs: Vec<(String, String)>,
    /// Text content for text/comment nodes.
    pub text: String,
    /// Child nodes in document order.
    pub children: Vec<DomNode>,
}

/// Result of parsing an HTML challenge page before script execution.
#[derive(Debug, Clone)]
pub struct ParsedChallengeDocument {
    /// Inline executable JavaScript blocks extracted in document order.
    pub scripts: Vec<String>,
    /// JSON-serialized root [`DomNode`] representing the parsed document.
    pub(crate) dom_json: String,
    /// Whether the HTML contains visible non-script text content.
    pub has_visible_text: bool,
}

/// Parses `html` into executable `<script>` blocks and a serialized DOM tree.
///
/// ```
/// use bs_challenge::dom::parse_challenge_html;
///
/// let parsed = parse_challenge_html(
///     r#"<html><body><form id="f"></form><script>document.forms[0].submit()</script></body></html>"#,
/// );
/// assert_eq!(parsed.scripts, vec!["document.forms[0].submit()"]);
/// assert!(!parsed.has_visible_text);
/// ```
#[must_use]
pub fn parse_challenge_html(html: &str) -> ParsedChallengeDocument {
    let bounded_html = if html.len() > MAX_HTML_BYTES {
        bs_core::compact::truncate_chars(html, MAX_HTML_BYTES)
    } else {
        html
    };
    let document = Html::parse_document(bounded_html);
    let mut scripts = Vec::new();
    let mut has_visible = false;
    let mut node_count = 0usize;

    let root = build_dom_node(
        document.root_element(),
        0,
        false,
        &mut scripts,
        &mut has_visible,
        &mut node_count,
    );

    let dom_json = serde_json::to_string(&root).unwrap_or_else(|_| {
        r#"{"kind":1,"tag":"html","attrs":[],"text":"","children":[]}"#.to_string()
    });

    ParsedChallengeDocument {
        scripts,
        dom_json,
        has_visible_text: has_visible,
    }
}

/// Returns `true` if `html` contains any visible non-script body text.
#[must_use]
pub fn has_visible_text(html: &str) -> bool {
    let bounded_html = if html.len() > MAX_HTML_BYTES {
        bs_core::compact::truncate_chars(html, MAX_HTML_BYTES)
    } else {
        html
    };
    let document = Html::parse_document(bounded_html);
    let mut dummy_scripts = Vec::new();
    let mut visible = false;
    let mut node_count = 0usize;
    let _ = build_dom_node(
        document.root_element(),
        0,
        false,
        &mut dummy_scripts,
        &mut visible,
        &mut node_count,
    );
    visible
}

fn build_dom_node(
    node_ref: scraper::ElementRef<'_>,
    depth: usize,
    in_hidden_subtree: bool,
    scripts: &mut Vec<String>,
    has_visible: &mut bool,
    node_count: &mut usize,
) -> DomNode {
    *node_count = node_count.saturating_add(1);
    let elem = node_ref.value();
    let tag = elem.name().to_ascii_lowercase();
    let attrs: Vec<(String, String)> = elem
        .attrs()
        .map(|(k, v)| (k.to_ascii_lowercase(), v.to_string()))
        .collect();

    if tag == "script" && is_executable_script(&attrs) {
        let script_text: String = node_ref
            .children()
            .filter_map(|child| match child.value() {
                Node::Text(t) => Some(t.text.as_ref()),
                _ => None,
            })
            .collect();
        if !script_text.trim().is_empty() {
            scripts.push(script_text);
        }
    }

    let is_hidden_elem = in_hidden_subtree
        || matches!(
            tag.as_str(),
            "script" | "style" | "noscript" | "template" | "head"
        )
        || attrs.iter().any(|(k, v)| {
            k == "hidden"
                || (k == "aria-hidden" && v.eq_ignore_ascii_case("true"))
                || (k == "style" && has_hidden_style(v))
        });

    let mut children = Vec::new();
    if depth < MAX_DOM_DEPTH && *node_count < MAX_DOM_NODES {
        for child in node_ref.children() {
            if *node_count >= MAX_DOM_NODES {
                break;
            }
            match child.value() {
                Node::Element(_) => {
                    if let Some(child_elem) = scraper::ElementRef::wrap(child) {
                        children.push(build_dom_node(
                            child_elem,
                            depth + 1,
                            is_hidden_elem,
                            scripts,
                            has_visible,
                            node_count,
                        ));
                    }
                }
                Node::Text(t) => {
                    *node_count = node_count.saturating_add(1);
                    let content = t.text.as_ref();
                    if !is_hidden_elem && !content.trim().is_empty() {
                        *has_visible = true;
                    }
                    children.push(DomNode {
                        kind: NODE_TEXT,
                        tag: String::new(),
                        attrs: Vec::new(),
                        text: content.to_string(),
                        children: Vec::new(),
                    });
                }
                Node::Comment(c) => {
                    *node_count = node_count.saturating_add(1);
                    children.push(DomNode {
                        kind: NODE_COMMENT,
                        tag: String::new(),
                        attrs: Vec::new(),
                        text: c.comment.to_string(),
                        children: Vec::new(),
                    });
                }
                _ => {}
            }
        }
    }

    DomNode {
        kind: NODE_ELEMENT,
        tag,
        attrs,
        text: String::new(),
        children,
    }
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

fn is_executable_script(attrs: &[(String, String)]) -> bool {
    if attrs.iter().any(|(k, _)| k == "src") {
        return false;
    }
    let Some((_, kind)) = attrs.iter().find(|(k, _)| k == "type") else {
        return true;
    };
    let normalized = kind.trim().to_ascii_lowercase();
    normalized.is_empty()
        || matches!(
            normalized.as_str(),
            "text/javascript"
                | "application/javascript"
                | "application/ecmascript"
                | "text/ecmascript"
                | "text/jscript"
                | "module"
        )
}

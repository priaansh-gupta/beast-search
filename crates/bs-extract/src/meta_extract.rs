//! Sparse-body metadata, `<noscript>`, and JSON-LD fallback extraction.
//!
//! When a fetched HTML page yields little or no visible body text (for example
//! SPA shells or link-preview `<head>`-only responses), this module recovers
//! readable metadata from `<title>`, OpenGraph/Twitter/standard `<meta>` tags,
//! `<script type="application/ld+json">` payloads, and non-boilerplate
//! `<noscript>` blocks.

use std::collections::HashSet;

use serde_json::Value;

use crate::parser::{Document, collect_descendant_text, push_collapsed_inline};

/// Visible extracted character threshold below which head/JSON-LD/`<noscript>` fallbacks run.
pub const SPARSE_BODY_THRESHOLD: usize = 250;

const META_KEYS: &[&str] = &[
    "description",
    "og:title",
    "og:description",
    "twitter:title",
    "twitter:description",
];

const JSON_LD_TEXT_KEYS: &[&str] = &[
    "headline",
    "name",
    "description",
    "articleBody",
    "text",
    "alternativeHeadline",
    "abstract",
];

/// Appends deduplicated `<title>`, `<meta>`, JSON-LD, and non-boilerplate `<noscript>`
/// text onto `out` when the primary rendered body is sparse.
pub(crate) fn append_sparse_metadata(doc: &Document, out: &mut String) {
    let mut seen: HashSet<String> = HashSet::new();
    let base_trimmed = out.trim();
    if !base_trimmed.is_empty() {
        seen.insert(base_trimmed.to_ascii_lowercase());
    }

    let mut has_script = false;
    let mut meta_raw: Vec<String> = Vec::new();
    let mut json_ld_raw: Vec<String> = Vec::new();
    let mut noscript_raw: Vec<String> = Vec::new();

    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        match el.tag() {
            "meta" => {
                let key = el
                    .attr("name")
                    .or_else(|| el.attr("property"))
                    .map(str::to_ascii_lowercase);
                if let Some(k) = key
                    && META_KEYS.contains(&k.as_str())
                    && let Some(content) = el.attr("content")
                    && !content.trim().is_empty()
                {
                    meta_raw.push(content.to_string());
                }
            }
            "script" => {
                has_script = true;
                if el
                    .attr("type")
                    .is_some_and(|t| t.eq_ignore_ascii_case("application/ld+json"))
                {
                    let mut buf = String::new();
                    collect_descendant_text(node, &mut buf);
                    if !buf.trim().is_empty() {
                        json_ld_raw.push(buf);
                    }
                }
            }
            "noscript" => {
                let mut raw = String::new();
                collect_descendant_text(node, &mut raw);
                let mut collapsed = String::with_capacity(raw.len());
                push_collapsed_inline(&raw, &mut collapsed);
                let trimmed = collapsed.trim();
                if !trimmed.is_empty() && !is_js_boilerplate(trimmed) {
                    noscript_raw.push(trimmed.to_string());
                }
            }
            _ => {}
        }
    }

    let mut snippets: Vec<String> = Vec::new();
    // Only append `<title>` when the body is empty or script/metadata signals indicate
    // a sparse/JS-rendered shell; short static HTML keeps `page.title` separate.
    let include_title = base_trimmed.is_empty()
        || has_script
        || !meta_raw.is_empty()
        || !json_ld_raw.is_empty()
        || !noscript_raw.is_empty();
    if include_title {
        push_unique(&mut snippets, &mut seen, doc.title());
    }
    for content in meta_raw {
        push_unique(&mut snippets, &mut seen, content);
    }
    for raw in json_ld_raw {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            collect_json_ld_text(&val, 0, &mut snippets, &mut seen);
        }
    }
    for ns in noscript_raw {
        push_unique(&mut snippets, &mut seen, ns);
    }

    if snippets.is_empty() {
        return;
    }
    for item in snippets {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str("\n\n");
        } else if out.ends_with('\n') && !out.ends_with("\n\n") {
            out.push('\n');
        }
        out.push_str(&item);
    }
}

fn collect_json_ld_text(
    val: &Value,
    depth: usize,
    snippets: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    if depth > 8 || snippets.len() >= 24 {
        return;
    }
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                if JSON_LD_TEXT_KEYS.contains(&k.as_str()) {
                    if let Some(s) = v.as_str() {
                        let t = s.trim();
                        if !t.is_empty() && !t.starts_with("http://") && !t.starts_with("https://")
                        {
                            push_unique(snippets, seen, t.to_string());
                        }
                    } else {
                        collect_json_ld_text(v, depth + 1, snippets, seen);
                    }
                } else {
                    collect_json_ld_text(v, depth + 1, snippets, seen);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_json_ld_text(item, depth + 1, snippets, seen);
            }
        }
        _ => {}
    }
}

fn push_unique(snippets: &mut Vec<String>, seen: &mut HashSet<String>, raw: String) {
    let mut collapsed = String::with_capacity(raw.len());
    push_collapsed_inline(&raw, &mut collapsed);
    let cleaned = collapsed.trim();
    if cleaned.is_empty() {
        return;
    }
    let key = cleaned.to_ascii_lowercase();
    if seen.iter().any(|existing| existing.contains(&key)) {
        return;
    }
    if seen.insert(key) {
        snippets.push(cleaned.to_string());
    }
}

fn is_js_boilerplate(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("javascript")
        && (lower.contains("enable")
            || lower.contains("disabled")
            || lower.contains("turn on")
            || lower.contains("not supported"))
}

#[cfg(test)]
mod tests {
    use crate::BeastExtractor;
    use bs_core::traits::{ExtractOptions, Extractor};

    #[test]
    fn extracts_meta_and_json_ld_when_body_sparse() {
        let html = br#"
        <html><head>
          <title>What is Python? - Demo</title>
          <meta name="description" content="Python is a high-level programming language.">
          <script type="application/ld+json">
            {"@type":"QAPage","mainEntity":{"name":"Python","acceptedAnswer":{"text":"Used for web and data."}}}
          </script>
        </head><body></body></html>"#;

        let ex = BeastExtractor::new();
        let page = ex
            .extract(html, &ExtractOptions::markdown("https://example.com/"))
            .unwrap();
        assert!(page.text.contains("programming language"));
        assert!(page.text.contains("Used for web and data."));
    }

    #[test]
    fn skips_title_on_short_static_html_with_body() {
        let html =
            b"<html><title>Demo</title><body><main><p>Hello <b>Beast</b></p></main></body></html>";
        let ex = BeastExtractor::new();
        let page = ex
            .extract(html, &ExtractOptions::markdown("https://example.com/"))
            .unwrap();
        assert_eq!(page.title, "Demo");
        assert_eq!(page.text, "Hello Beast");
    }

    #[test]
    fn appends_title_when_body_empty_or_scripted() {
        let ex = BeastExtractor::new();
        let empty_body = b"<html><head><title>Empty Body Title</title></head><body></body></html>";
        let page1 = ex
            .extract(
                empty_body,
                &ExtractOptions::markdown("https://example.com/"),
            )
            .unwrap();
        assert_eq!(page1.text, "Empty Body Title");

        let scripted = b"<html><head><title>App Shell</title><script src=\"/app.js\"></script></head><body><p>Loading</p></body></html>";
        let page2 = ex
            .extract(scripted, &ExtractOptions::markdown("https://example.com/"))
            .unwrap();
        assert_eq!(page2.text, "Loading\n\nApp Shell");
    }
}

//! Static JS bundle endpoint mining, HTML `<form>` extraction, and SPA-shell detection.
//!
//! All helpers are pure safe Rust with zero external runtime dependencies or
//! network I/O, designed to enrich site mapping and flag client-rendered shells
//! that may warrant optional CDP rendering.

use std::collections::HashSet;

use serde::Serialize;

use crate::links::has_ignored_extension;

const MAX_MINED_ENDPOINT_LEN: usize = 256;
const MAX_MINED_ENDPOINTS: usize = 2_000;
const SPA_MIN_VISIBLE_ABS: usize = 120;
const SPA_RATIO_HTML_THRESHOLD: usize = 512;
const SPA_RATIO_VISIBLE_CEILING: usize = 400;
const SPA_MAX_VISIBLE_RATIO: f64 = 0.03;

/// Discovered HTML `<form>` endpoint entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FormEndpoint {
    /// Raw `action` attribute value (trimmed).
    pub action: String,
    /// Uppercase HTTP method (`"GET"` by default).
    pub method: String,
}

/// Mines quoted API and relative URL endpoints from static JavaScript source.
///
/// Extracts single-, double-, and backtick-quoted string literals matching
/// `/api/...`, `/v{digit}/...`, `/graphql...`, `/rest/...`, `/wp-json/...`,
/// and clean relative route paths starting with `/` (excluding `//` protocol-
/// relative URLs, whitespace/markup noise, and ignored static asset extensions).
/// Results are deduplicated preserving first-seen order.
#[must_use]
pub fn mine_js_endpoints(js: &str) -> Vec<String> {
    let bytes = js.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    while i < bytes.len() && out.len() < MAX_MINED_ENDPOINTS {
        let quote = bytes[i];
        if quote == b'\'' || quote == b'"' || quote == b'`' {
            let start = i + 1;
            let mut j = start;
            let mut escaped = false;
            while j < bytes.len() {
                let b = bytes[j];
                if escaped {
                    escaped = false;
                    j += 1;
                    continue;
                }
                if b == b'\\' {
                    escaped = true;
                    j += 1;
                    continue;
                }
                if b == quote {
                    break;
                }
                j += 1;
            }
            if j < bytes.len() && bytes[j] == quote {
                if let Ok(candidate) = std::str::from_utf8(&bytes[start..j])
                    && is_valid_js_endpoint(candidate)
                    && seen.insert(candidate.to_string())
                {
                    out.push(candidate.to_string());
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }

    out
}

fn is_valid_js_endpoint(raw: &str) -> bool {
    let s = raw.trim();
    if s.len() < 2 || s.len() > MAX_MINED_ENDPOINT_LEN {
        return false;
    }
    if !s.starts_with('/') || s.starts_with("//") {
        return false;
    }
    if s.contains("${") || s.contains('\\') {
        return false;
    }
    if s.bytes().any(|b| {
        b.is_ascii_whitespace()
            || matches!(
                b,
                b'<' | b'>' | b'{' | b'}' | b'(' | b')' | b';' | b'*' | b'\'' | b'"' | b'`'
            )
    }) {
        return false;
    }

    let path_only = s.split(['?', '#']).next().unwrap_or(s);
    if has_ignored_extension(path_only) {
        return false;
    }

    // Always keep well-known API prefixes; for other relative paths require an
    // alphanumeric segment character so bare regex/comment tokens like "/^" or "/-" drop out.
    let lower = path_only.to_ascii_lowercase();
    if lower.starts_with("/api/")
        || lower == "/api"
        || lower.starts_with("/graphql")
        || lower.starts_with("/rest/")
        || lower.starts_with("/wp-json/")
        || is_versioned_api_path(&lower)
    {
        return true;
    }

    let after_slash = &path_only[1..];
    !after_slash.is_empty() && after_slash.bytes().any(|b| b.is_ascii_alphanumeric())
}

fn is_versioned_api_path(lower: &str) -> bool {
    let Some(rest) = lower.strip_prefix("/v") else {
        return false;
    };
    let mut chars = rest.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_digit()) && matches!(chars.next(), Some('/'))
}

/// Extracts `<form action=... method=...>` entries from HTML with deduplication.
///
/// Missing `method` attributes default to `"GET"`. Empty, fragment-only (`#`),
/// and `javascript:` actions are skipped. Deduplicates by `(method, action)`
/// preserving discovery order.
#[must_use]
pub fn mine_form_endpoints(html: &str) -> Vec<FormEndpoint> {
    let lower = html.to_ascii_lowercase();
    let mut cursor = 0;
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    while cursor < lower.len() && out.len() < MAX_MINED_ENDPOINTS {
        let Some(rel_start) = lower[cursor..].find("<form") else {
            break;
        };
        let tag_start = cursor + rel_start;
        let after_name = tag_start + "<form".len();
        if let Some(next_byte) = lower.as_bytes().get(after_name)
            && !next_byte.is_ascii_whitespace()
            && *next_byte != b'>'
            && *next_byte != b'/'
        {
            cursor = after_name;
            continue;
        }
        let Some(rel_end) = find_tag_end(&html[after_name..]) else {
            break;
        };
        let attrs_raw = &html[after_name..after_name + rel_end];
        cursor = after_name + rel_end + 1;

        let Some(action_raw) = extract_html_attr(attrs_raw, "action") else {
            continue;
        };
        let action = action_raw.trim();
        if action.is_empty()
            || action.starts_with('#')
            || action.to_ascii_lowercase().starts_with("javascript:")
        {
            continue;
        }

        let method = extract_html_attr(attrs_raw, "method")
            .map(|m| m.trim().to_ascii_uppercase())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "GET".to_string());

        let key = (method.clone(), action.to_string());
        if seen.insert(key) {
            out.push(FormEndpoint {
                action: action.to_string(),
                method,
            });
        }
    }

    out
}

fn find_tag_end(slice: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, b) in slice.bytes().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn extract_html_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let bytes = attrs.as_bytes();
    let name_bytes = name.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
        {
            i += 1;
        }
        let key = &bytes[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let value = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let val_start = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let val_end = i;
                if i < bytes.len() {
                    i += 1;
                }
                &attrs[val_start..val_end]
            } else {
                let val_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                &attrs[val_start..i]
            }
        } else {
            ""
        };

        if key.eq_ignore_ascii_case(name_bytes) {
            return Some(value);
        }
    }
    None
}

/// Detects empty client-side SPA hydration shells that may require CDP rendering.
///
/// Looks for common hydration/mount markers (`__NEXT_DATA__`, `id="root"`,
/// `id="app"`, `id="__next"`, `id="__nuxt"`, `data-reactroot`, `ng-version=`,
/// or `<noscript>`) combined with very little visible text (either `< 120` chars
/// or `< 3%` of HTML byte length for documents `>= 512` bytes with `< 400` chars).
#[must_use]
pub fn is_spa_shell(html: &str) -> bool {
    if html.trim().is_empty() {
        return false;
    }

    let lower = html.to_ascii_lowercase();
    let has_marker = lower.contains("__next_data__")
        || lower.contains("id=\"root\"")
        || lower.contains("id='root'")
        || lower.contains("id=\"app\"")
        || lower.contains("id='app'")
        || lower.contains("id=\"__next\"")
        || lower.contains("id='__next'")
        || lower.contains("id=\"__nuxt\"")
        || lower.contains("id='__nuxt'")
        || lower.contains("data-reactroot")
        || lower.contains("ng-version=")
        || lower.contains("<noscript");

    if !has_marker {
        return false;
    }

    let visible_len = count_visible_text_chars(html);
    if visible_len < SPA_MIN_VISIBLE_ABS {
        return true;
    }

    if html.len() >= SPA_RATIO_HTML_THRESHOLD && visible_len < SPA_RATIO_VISIBLE_CEILING {
        let ratio = (visible_len as f64) / (html.len() as f64);
        return ratio < SPA_MAX_VISIBLE_RATIO;
    }

    false
}

fn count_visible_text_chars(html: &str) -> usize {
    let lower = html.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut i = 0;
    let mut count = 0;
    let mut in_whitespace = true;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if lower[i..].starts_with("<!--") {
                i = lower[i..]
                    .find("-->")
                    .map_or(bytes.len(), |off| i + off + 3);
                continue;
            }
            for skip_tag in ["script", "style", "noscript", "svg"] {
                let open = format!("<{skip_tag}");
                if lower[i..].starts_with(&open)
                    && bytes
                        .get(i + open.len())
                        .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>' || *b == b'/')
                {
                    let close = format!("</{skip_tag}>");
                    i = lower[i..]
                        .find(&close)
                        .map_or(bytes.len(), |off| i + off + close.len());
                    break;
                }
            }
            if i < bytes.len() && bytes[i] == b'<' {
                i = lower[i..].find('>').map_or(bytes.len(), |off| i + off + 1);
            }
            continue;
        }

        if bytes[i].is_ascii_whitespace() {
            if !in_whitespace {
                count += 1;
                in_whitespace = true;
            }
            i += 1;
        } else {
            count += 1;
            in_whitespace = false;
            i += 1;
        }
    }

    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mines_js_endpoints_and_deduplicates() {
        let js = r#"
            fetch("/api/v1/search?q=test");
            axios.get('/v1/users/profile');
            const g = `/graphql`;
            const dup = "/api/v1/search?q=test";
            const rel = "/docs/getting-started";
            const asset = "/static/bundle.js";
            const img = "/assets/logo.png";
            const proto = "//cdn.example.com/lib.js";
            const tmpl = `/api/items/${id}`;
            const noise = "/not a url";
        "#;
        let endpoints = mine_js_endpoints(js);
        assert_eq!(
            endpoints,
            vec![
                "/api/v1/search?q=test",
                "/v1/users/profile",
                "/graphql",
                "/docs/getting-started",
            ]
        );
    }

    #[test]
    fn mines_form_endpoints_with_dedup_and_default_method() {
        let html = r##"
            <form action="/login" method="post">
                <input name="u" />
            </form>
            <FORM method='get' action="/search"></FORM>
            <form action=/feedback></form>
            <form action="/login" method="POST"></form>
            <form action="javascript:void(0)" method="POST"></form>
            <form action="#top"></form>
            <form action=""></form>
        "##;
        let forms = mine_form_endpoints(html);
        assert_eq!(
            forms,
            vec![
                FormEndpoint {
                    action: "/login".to_string(),
                    method: "POST".to_string(),
                },
                FormEndpoint {
                    action: "/search".to_string(),
                    method: "GET".to_string(),
                },
                FormEndpoint {
                    action: "/feedback".to_string(),
                    method: "GET".to_string(),
                },
            ]
        );
    }

    #[test]
    fn detects_spa_shells_without_flagging_content_pages() {
        let react_shell = r#"<!doctype html>
        <html><head><title>App</title><script src="/assets/app.js"></script></head>
        <body><noscript>You need to enable JavaScript to run this app.</noscript><div id="root"></div></body></html>"#;
        assert!(is_spa_shell(react_shell));

        let next_shell = r#"<!doctype html>
        <html><body><div id="__next"></div><script id="__NEXT_DATA__" type="application/json">{"props":{}}</script></body></html>"#;
        assert!(is_spa_shell(next_shell));

        let content_with_root = format!(
            r#"<html><body><div id="root"><h1>Documentation</h1><p>{}</p></div></body></html>"#,
            "This is real server-rendered content for search engines and readers. ".repeat(12)
        );
        assert!(!is_spa_shell(&content_with_root));

        assert!(!is_spa_shell(""));
        assert!(!is_spa_shell(
            "<html><body><p>Short plain page</p></body></html>"
        ));
    }
}

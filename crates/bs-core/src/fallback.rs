#![forbid(unsafe_code)]
//! Stealth header construction, proxy rotation, bot-check detection, and link-preview fallbacks.

use std::{
    collections::HashSet,
    sync::atomic::{AtomicUsize, Ordering},
};

use url::Url;

use crate::{
    error::{BeastError, Result},
    profiles::{DEFAULT_USER_AGENT, STEALTH_DEFAULT_HEADERS},
    traits::FetchRequest,
};

/// HTTP status codes treated as bot-protection refusals eligible for fallback agents.
pub const REFUSAL_STATUSES: [u16; 5] = [202, 401, 403, 405, 429];

/// Extracted text length below which a scripted page with few links is considered sparse.
pub const SPARSE_TEXT_THRESHOLD: usize = 1000;

/// Link count below which a scripted page with short text is considered sparse.
pub const SPARSE_LINKS_THRESHOLD: usize = 10;

/// A link-preview `User-Agent` fallback profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallbackAgent {
    /// Short identifier for diagnostics.
    pub name: &'static str,
    /// HTTP `User-Agent` header value.
    pub user_agent: &'static str,
}

/// Link-preview fallback agents tried when a site blocks browser impersonation.
pub const FALLBACK_AGENTS: [FallbackAgent; 3] = [
    FallbackAgent {
        name: "slackbot",
        user_agent: "Slackbot-LinkExpanding 1.0 (+https://api.slack.com/robots)",
    },
    FallbackAgent {
        name: "whatsapp",
        user_agent: "WhatsApp/2.23.20.0 A",
    },
    FallbackAgent {
        name: "facebook",
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_11_1) AppleWebKit/601.2.4 (KHTML, like Gecko) Version/9.0.1 Safari/601.2.4 facebookexternalhit/1.1 Facebot Twitterbot/1.0",
    },
];

/// Returns `true` if `status` is a refusal status (`202`, `401`, `403`, `405`, `429`).
#[must_use]
pub const fn is_refusal_status(status: u16) -> bool {
    matches!(status, 202 | 401 | 403 | 405 | 429)
}

/// Detects known bot-protection interstitial markers in a response body.
///
/// Recognizes Anubis (`id="anubis_version"`), PerimeterX/Akamai (`sec-if-cpt-container`),
/// and Cloudflare (`_cf_chl_opt`, `Just a moment...`).
///
/// # Examples
///
/// ```
/// use bs_core::fallback::detect_bot_check;
///
/// assert_eq!(detect_bot_check(b"<script id=\"anubis_version\">1</script>"), Some("anubis"));
/// assert_eq!(detect_bot_check(b"<div id=\"sec-if-cpt-container\"></div>"), Some("perimeterx"));
/// assert_eq!(detect_bot_check(b"<title>Just a moment...</title>"), Some("cloudflare"));
/// assert_eq!(detect_bot_check(b"<p>Hello world</p>"), None);
/// ```
#[must_use]
pub fn detect_bot_check(body: &[u8]) -> Option<&'static str> {
    if contains_bytes(body, b"id=\"anubis_version\"") {
        return Some("anubis");
    }
    if contains_bytes(body, b"sec-if-cpt-container") {
        return Some("perimeterx");
    }
    if contains_bytes(body, b"_cf_chl_opt") || contains_bytes(body, b"Just a moment...") {
        return Some("cloudflare");
    }
    None
}

/// Returns `true` if `body` contains an HTML `<script` tag (ASCII case-insensitive).
#[must_use]
pub fn contains_script_tag(body: &[u8]) -> bool {
    contains_ascii_case_insensitive(body, b"<script")
}

/// Returns `true` when `body` contains `<script` and has sparse extracted text & links.
#[must_use]
pub fn is_sparse_scripted(body: &[u8], text_len: usize, link_count: usize) -> bool {
    contains_script_tag(body)
        && text_len < SPARSE_TEXT_THRESHOLD
        && link_count < SPARSE_LINKS_THRESHOLD
}

/// Counts valid non-fragment/non-script `<a href="...">` links in raw HTML bytes.
///
/// Used as a lightweight fallback when no [`crate::Extractor`] is injected.
#[must_use]
pub fn count_valid_links(html: &[u8]) -> usize {
    let text = String::from_utf8_lossy(html);
    let lower = text.to_ascii_lowercase();
    let mut count = 0usize;
    let mut idx = 0usize;

    while let Some(rel) = lower[idx..].find("<a") {
        let start = idx + rel + 2;
        let next_char = lower.as_bytes().get(start).copied();
        if !matches!(next_char, Some(b' ' | b'\t' | b'\r' | b'\n' | b'>')) {
            idx = start;
            continue;
        }
        let Some(end_rel) = lower[start..].find('>') else {
            break;
        };
        let tag = &lower[start..start + end_rel];
        if let Some(href) = extract_href_attr(tag) {
            let trimmed = href.trim();
            if !trimmed.is_empty()
                && !trimmed.starts_with('#')
                && !trimmed.starts_with("javascript:")
                && !trimmed.starts_with("mailto:")
                && !trimmed.starts_with("tel:")
            {
                count += 1;
            }
        }
        idx = start + end_rel + 1;
    }
    count
}

/// Estimates visible text length in raw HTML bytes when no [`crate::Extractor`] is injected.
#[must_use]
pub fn stripped_text_len(html: &[u8]) -> usize {
    let text = String::from_utf8_lossy(html);
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let lower_bytes = lower.as_bytes();
    let mut i = 0usize;
    let mut len = 0usize;
    let mut prev_ws = true;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if lower_bytes[i..].starts_with(b"<script") {
                if let Some(end) = lower[i..].find("</script>") {
                    i += end + "</script>".len();
                    continue;
                }
            } else if lower_bytes[i..].starts_with(b"<style")
                && let Some(end) = lower[i..].find("</style>")
            {
                i += end + "</style>".len();
                continue;
            }
            if let Some(close) = text[i..].find('>') {
                i += close + 1;
                continue;
            }
            break;
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        i += ch.len_utf8();
        if ch.is_whitespace() {
            if !prev_ws {
                len += 1;
                prev_ws = true;
            }
        } else {
            len += ch.len_utf8();
            prev_ws = false;
        }
    }
    if prev_ws && len > 0 {
        len -= 1;
    }
    len
}

/// Builds effective request headers applying stealth browser defaults (`stealthy_headers`),
/// Google `Referer`, and caller-supplied overrides (preserving caller case-insensitivity).
#[must_use]
pub fn build_request_headers(req: &FetchRequest, has_emulation: bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for (name, value) in &req.headers {
        let lower = name.to_ascii_lowercase();
        if seen.insert(lower) {
            out.push((name.clone(), value.clone()));
        } else if let Some(existing) = out.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(name)) {
            existing.1 = value.clone();
        }
    }

    if let Some(ct) = &req.content_type
        && seen.insert("content-type".to_string())
    {
        out.push(("content-type".to_string(), ct.clone()));
    }

    if req.negotiate_markdown && seen.insert("accept".to_string()) {
        out.push((
            "accept".to_string(),
            "text/markdown, text/html;q=0.9, */*;q=0.8".to_string(),
        ));
    }

    if req.stealthy_headers {
        if seen.insert("referer".to_string()) {
            out.push(("referer".to_string(), "https://www.google.com/".to_string()));
        }
        if !has_emulation {
            for &(name, value) in STEALTH_DEFAULT_HEADERS {
                if seen.insert(name.to_string()) {
                    out.push((name.to_string(), value.to_string()));
                }
            }
        }
    } else if !has_emulation && seen.insert("user-agent".to_string()) {
        out.push(("user-agent".to_string(), DEFAULT_USER_AGENT.to_string()));
    }

    out
}

/// Thread-safe cyclic proxy rotator.
///
/// # Examples
///
/// ```
/// use bs_core::fallback::ProxyRotator;
///
/// let rotator = ProxyRotator::new(vec![
///     "http://proxy1.example:8080".to_string(),
///     "socks5://proxy2.example:1080".to_string(),
/// ]).unwrap();
/// assert_eq!(rotator.next_proxy(), Some("http://proxy1.example:8080"));
/// assert_eq!(rotator.next_proxy(), Some("socks5://proxy2.example:1080"));
/// assert_eq!(rotator.next_proxy(), Some("http://proxy1.example:8080"));
/// ```
#[derive(Debug)]
pub struct ProxyRotator {
    proxies: Vec<String>,
    index: AtomicUsize,
}

impl ProxyRotator {
    /// Creates a cyclic rotator over `proxies`, validating that at least one valid
    /// proxy URL is provided.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Config`] if `proxies` is empty or any entry is invalid.
    pub fn new(proxies: Vec<String>) -> Result<Self> {
        if proxies.is_empty() {
            return Err(BeastError::Config(
                "ProxyRotator requires at least one proxy URL".to_string(),
            ));
        }
        for proxy in &proxies {
            let parsed = Url::parse(proxy.trim())
                .map_err(|err| BeastError::Config(format!("invalid proxy URL {proxy}: {err}")))?;
            if parsed.host_str().unwrap_or("").is_empty() {
                return Err(BeastError::Config(format!(
                    "proxy URL missing host: {proxy}"
                )));
            }
        }
        Ok(Self {
            proxies,
            index: AtomicUsize::new(0),
        })
    }

    /// Returns the next proxy URL in round-robin order.
    #[must_use]
    pub fn next_proxy(&self) -> Option<&str> {
        if self.proxies.is_empty() {
            return None;
        }
        let idx = self.index.fetch_add(1, Ordering::Relaxed) % self.proxies.len();
        self.proxies.get(idx).map(String::as_str)
    }

    /// Returns the number of configured proxies.
    #[must_use]
    pub fn len(&self) -> usize {
        self.proxies.len()
    }

    /// Returns `true` if no proxies are configured.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.proxies.is_empty()
    }
}

/// Returns `true` if `err` indicates a proxy or tunnel transport failure eligible for rotation.
#[must_use]
pub fn is_proxy_error(err: &BeastError) -> bool {
    let BeastError::Transport(msg) = err else {
        return false;
    };
    let lower = msg.to_ascii_lowercase();
    [
        "proxy",
        "tunnel",
        "connection refused",
        "connection reset",
        "connection timed out",
        "failed to connect",
        "socks",
    ]
    .iter()
    .any(|indicator| lower.contains(indicator))
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|w| w.eq_ignore_ascii_case(needle))
}

fn extract_href_attr(tag: &str) -> Option<&str> {
    let bytes = tag.as_bytes();
    let mut offset = 0usize;
    let idx = loop {
        let rel = tag[offset..].find("href")?;
        let candidate = offset + rel;
        let valid_boundary = candidate == 0 || bytes[candidate - 1].is_ascii_whitespace();
        if valid_boundary {
            break candidate;
        }
        offset = candidate + 4;
    };
    let rest = tag[idx + 4..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    if let Some(after_quote) = rest.strip_prefix('"') {
        after_quote.split('"').next()
    } else if let Some(after_quote) = rest.strip_prefix('\'') {
        after_quote.split('\'').next()
    } else {
        rest.split_whitespace().next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_links_matching_fixture_semantics() {
        let html = br##"<a href="/a">A</a><a href="#top">Top</a><a href=" ">None</a><a>None</a><a href="mailto:a@site.test">Mail</a>"##;
        assert_eq!(count_valid_links(html), 1);
    }

    #[test]
    fn ignores_data_href_and_mixed_case_script_schemes() {
        let html = br##"<a data-href="/nope">No</a><a href='JavaScript:void(0)'>JS</a><a href=/real>Yes</a><a href='/ok'>Ok</a>"##;
        assert_eq!(count_valid_links(html), 2);
    }

    #[test]
    fn stripped_text_len_skips_scripts_styles_and_collapses_ws() {
        let html =
            b"<style>body{color:red}</style><script>var x=1;</script><p>  Hello   world </p>";
        assert_eq!(stripped_text_len(html), "Hello world".len());
    }

    #[test]
    fn build_request_headers_respects_case_insensitive_overrides() {
        let req = FetchRequest {
            url: "https://example.com".to_string(),
            headers: vec![
                ("Referer".to_string(), "https://custom.test/".to_string()),
                ("referer".to_string(), "https://override.test/".to_string()),
            ],
            stealthy_headers: true,
            negotiate_markdown: true,
            ..FetchRequest::default()
        };
        let headers = build_request_headers(&req, false);
        let referers: Vec<_> = headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("referer"))
            .collect();
        assert_eq!(referers.len(), 1);
        assert_eq!(referers[0].1, "https://override.test/");
        assert!(
            headers
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("accept") && v.contains("text/markdown"))
        );
    }

    #[test]
    fn proxy_rotator_validates_and_wraps() {
        assert!(ProxyRotator::new(vec![]).is_err());
        assert!(ProxyRotator::new(vec!["not a url".to_string()]).is_err());
        let rotator = ProxyRotator::new(vec![
            "http://p1.test:8080".to_string(),
            "socks5://p2.test:1080".to_string(),
        ])
        .unwrap();
        assert_eq!(rotator.len(), 2);
        assert!(!rotator.is_empty());
        assert_eq!(rotator.next_proxy(), Some("http://p1.test:8080"));
        assert_eq!(rotator.next_proxy(), Some("socks5://p2.test:1080"));
        assert_eq!(rotator.next_proxy(), Some("http://p1.test:8080"));
    }

    #[test]
    fn is_proxy_error_filters_non_transport_errors() {
        assert!(is_proxy_error(&BeastError::Transport(
            "SOCKS tunnel connection refused".to_string()
        )));
        assert!(!is_proxy_error(&BeastError::Config(
            "proxy url invalid".to_string()
        )));
    }

    #[test]
    fn detects_bot_check_markers() {
        assert_eq!(
            detect_bot_check(b"<html><script id=\"anubis_version\">1</script></html>"),
            Some("anubis")
        );
        assert_eq!(
            detect_bot_check(b"<html><div id=\"sec-if-cpt-container\"></div></html>"),
            Some("perimeterx")
        );
        assert_eq!(
            detect_bot_check(b"<html><script>window._cf_chl_opt={}</script></html>"),
            Some("cloudflare")
        );
        assert_eq!(
            detect_bot_check(b"<html><title>Just a moment...</title></html>"),
            Some("cloudflare")
        );
    }
}

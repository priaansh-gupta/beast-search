#![forbid(unsafe_code)]
//! Shared HTTP helpers, URL canonicalization, RRF fusion, and RSS/Atom parsing.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use bs_core::traits::{FetchRequest, FetchResponse, Fetcher, HttpMethod, ImpersonateProfile};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use url::Url;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult};

/// Builds a structured API `FetchRequest` with `allow_fallbacks = false`.
#[must_use]
pub fn api_get(url: impl Into<String>) -> FetchRequest {
    let mut req = FetchRequest::get(url);
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.stealthy_headers = false;
    req.negotiate_markdown = false;
    req.impersonate = ImpersonateProfile::None;
    req.max_bytes = 4 * 1024 * 1024;
    req.headers.push((
        "Accept".to_string(),
        "application/json, application/xml, text/xml;q=0.9, */*;q=0.8".to_string(),
    ));
    req.headers.push((
        "User-Agent".to_string(),
        concat!(
            "beast-search/",
            env!("CARGO_PKG_VERSION"),
            " (social-client)"
        )
        .to_string(),
    ));
    req
}

/// Builds a structured JSON POST `FetchRequest` with `allow_fallbacks = false`.
#[must_use]
pub fn api_post_json(url: impl Into<String>, body: Vec<u8>) -> FetchRequest {
    let mut req = api_get(url);
    req.method = HttpMethod::Post;
    req.content_type = Some("application/json".to_string());
    req.body = Some(body);
    req
}

/// Builds a public HTML `FetchRequest` with `allow_fallbacks = false`.
#[must_use]
pub fn public_html_get(url: impl Into<String>) -> FetchRequest {
    let mut req = FetchRequest::get(url);
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.impersonate = ImpersonateProfile::Chrome;
    req.max_bytes = 4 * 1024 * 1024;
    req
}

/// Percent-encodes a query parameter value.
#[must_use]
pub fn encode_param(value: &str) -> String {
    utf8_percent_encode(value.trim(), NON_ALPHANUMERIC).to_string()
}

fn map_fetch_error(err: bs_core::BeastError, platform: &str) -> SocialError {
    match err {
        bs_core::BeastError::HttpStatus(status @ (401 | 403)) => SocialError::AuthRequired {
            platform: platform.to_string(),
            hint: format!("HTTP {status} returned (authentication or bot protection required)"),
        },
        bs_core::BeastError::HttpStatus(429) => SocialError::Fetch(bs_core::BeastError::Blocked {
            status: Some(429),
            reason: format!("{platform} rate limited (HTTP 429)"),
        }),
        other => SocialError::Fetch(other),
    }
}

/// Maximum number of bounded retries on HTTP `429` or `500..=599`.
pub const API_MAX_RETRIES: usize = 2;

/// Base exponential backoff delay for retryable API failures.
pub const API_RETRY_BASE_DELAY: Duration = Duration::from_millis(250);

/// Maximum delay honored for interactive API retries (including `Retry-After`).
pub const API_RETRY_MAX_DELAY: Duration = Duration::from_secs(5);

/// Returns `true` for HTTP statuses eligible for bounded exponential retry.
#[must_use]
pub const fn is_retryable_status(status: u16) -> bool {
    matches!(status, 429 | 500..=599)
}

/// Returns `true` when a transport error represents a retryable HTTP `429`/`5xx` failure.
#[must_use]
pub const fn is_retryable_fetch_error(err: &bs_core::BeastError) -> bool {
    match err {
        bs_core::BeastError::HttpStatus(status) => is_retryable_status(*status),
        bs_core::BeastError::Blocked {
            status: Some(status),
            ..
        } => is_retryable_status(*status),
        _ => false,
    }
}

/// Computes the capped retry delay for `attempt` (0-indexed), honoring a `Retry-After`
/// header value via [`bs_core::http_util::parse_retry_after`] when present.
#[must_use]
pub fn retry_delay_for(
    attempt: usize,
    retry_after_header: Option<&str>,
    base_delay: Duration,
    max_delay: Duration,
) -> Duration {
    if let Some(raw) = retry_after_header
        && let Some(parsed) = bs_core::http_util::parse_retry_after(raw)
    {
        return parsed.min(max_delay);
    }
    let multiplier = 1u32.checked_shl(attempt.min(16) as u32).unwrap_or(u32::MAX);
    base_delay.saturating_mul(multiplier).min(max_delay)
}

/// Fetches a URL and parses JSON with bounded exponential retry on HTTP `429 | 500..=599`.
///
/// Honors `Retry-After` headers via [`bs_core::http_util::parse_retry_after`], capped at
/// [`API_RETRY_MAX_DELAY`] (5s) for interactive responsiveness.
pub async fn fetch_json_with_retry<T: serde::de::DeserializeOwned>(
    fetcher: &dyn Fetcher,
    req: FetchRequest,
    source_name: &str,
    max_retries: usize,
) -> SocialResult<T> {
    fetch_json_with_retry_delays(
        fetcher,
        req,
        source_name,
        max_retries,
        API_RETRY_BASE_DELAY,
        API_RETRY_MAX_DELAY,
    )
    .await
}

/// Internal retry loop with configurable backoff bounds for deterministic unit tests.
pub(crate) async fn fetch_json_with_retry_delays<T: serde::de::DeserializeOwned>(
    fetcher: &dyn Fetcher,
    req: FetchRequest,
    source_name: &str,
    max_retries: usize,
    base_delay: Duration,
    max_delay: Duration,
) -> SocialResult<T> {
    let mut attempt = 0usize;
    loop {
        let resp = match fetcher.fetch(req.clone()).await {
            Ok(resp) => resp,
            Err(err) => {
                if attempt < max_retries && is_retryable_fetch_error(&err) {
                    let delay = retry_delay_for(attempt, None, base_delay, max_delay);
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                    continue;
                }
                return Err(map_fetch_error(err, source_name));
            }
        };

        if attempt < max_retries && is_retryable_status(resp.status) {
            let retry_after = resp
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                .map(|(_, v)| v.as_str());
            let delay = retry_delay_for(attempt, retry_after, base_delay, max_delay);
            tokio::time::sleep(delay).await;
            attempt += 1;
            continue;
        }

        check_status(&resp, source_name)?;
        return serde_json::from_slice(&resp.body).map_err(|e| SocialError::Parse {
            source_name: source_name.to_string(),
            detail: e.to_string(),
        });
    }
}

/// Fetches a URL and parses the body as JSON, returning a `SocialResult`.
pub async fn fetch_json<T: serde::de::DeserializeOwned>(
    fetcher: &dyn Fetcher,
    req: FetchRequest,
    source_name: &str,
) -> SocialResult<T> {
    let resp = fetcher
        .fetch(req)
        .await
        .map_err(|e| map_fetch_error(e, source_name))?;
    check_status(&resp, source_name)?;
    serde_json::from_slice(&resp.body).map_err(|e| SocialError::Parse {
        source_name: source_name.to_string(),
        detail: e.to_string(),
    })
}

/// Fetches a URL and returns the UTF-8 text body.
pub async fn fetch_text(
    fetcher: &dyn Fetcher,
    req: FetchRequest,
    source_name: &str,
) -> SocialResult<String> {
    let resp = fetcher
        .fetch(req)
        .await
        .map_err(|e| map_fetch_error(e, source_name))?;
    check_status(&resp, source_name)?;
    Ok(String::from_utf8_lossy(&resp.body).into_owned())
}

/// Fetches a URL and returns the UTF-8 text body with bounded exponential retry
/// on HTTP `429 | 500..=599` (honoring `Retry-After` up to [`API_RETRY_MAX_DELAY`]).
pub async fn fetch_text_with_retry(
    fetcher: &dyn Fetcher,
    req: FetchRequest,
    source_name: &str,
    max_retries: usize,
) -> SocialResult<String> {
    let mut attempt = 0usize;
    loop {
        let resp = match fetcher.fetch(req.clone()).await {
            Ok(resp) => resp,
            Err(err) => {
                if attempt < max_retries && is_retryable_fetch_error(&err) {
                    let delay =
                        retry_delay_for(attempt, None, API_RETRY_BASE_DELAY, API_RETRY_MAX_DELAY);
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                    continue;
                }
                return Err(map_fetch_error(err, source_name));
            }
        };

        if attempt < max_retries && is_retryable_status(resp.status) {
            let retry_after = resp
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                .map(|(_, v)| v.as_str());
            let delay = retry_delay_for(
                attempt,
                retry_after,
                API_RETRY_BASE_DELAY,
                API_RETRY_MAX_DELAY,
            );
            tokio::time::sleep(delay).await;
            attempt += 1;
            continue;
        }

        check_status(&resp, source_name)?;
        return Ok(String::from_utf8_lossy(&resp.body).into_owned());
    }
}

/// Parses an HTTP `Retry-After` response header (numeric delay in seconds).
///
/// Returns `None` if the header is missing or uses an HTTP-date format.
#[must_use]
pub fn parse_retry_after_secs(resp: &FetchResponse) -> Option<u64> {
    resp.headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
        .and_then(|(_, v)| v.trim().parse::<u64>().ok())
}

/// Checks HTTP status for auth walls or rate limits.
pub fn check_status(resp: &FetchResponse, platform: &str) -> SocialResult<()> {
    if resp.status == 401 || resp.status == 403 {
        return Err(SocialError::AuthRequired {
            platform: platform.to_string(),
            hint: format!(
                "HTTP {} returned (authentication or bot protection required)",
                resp.status
            ),
        });
    }
    if resp.status == 429 {
        let retry_hint = parse_retry_after_secs(resp)
            .map(|s| format!(" (retry after {s}s)"))
            .unwrap_or_default();
        return Err(SocialError::Fetch(bs_core::BeastError::Blocked {
            status: Some(429),
            reason: format!("{platform} rate limited (HTTP 429){retry_hint}"),
        }));
    }
    if resp.status >= 400 {
        return Err(SocialError::Fetch(bs_core::BeastError::HttpStatus(
            resp.status,
        )));
    }
    Ok(())
}

/// Converts a `SocialError` into a non-fatal `PlatformDiagnostic`.
#[must_use]
pub fn error_to_diagnostic(platform: &str, err: SocialError) -> PlatformDiagnostic {
    match err {
        SocialError::AuthRequired { platform, hint } => {
            PlatformDiagnostic::AuthRequired { platform, hint }
        }
        SocialError::SchemaChanged { platform, detail } => {
            PlatformDiagnostic::SchemaChanged { platform, detail }
        }
        SocialError::Fetch(bs_core::BeastError::Blocked {
            status: Some(429), ..
        })
        | SocialError::Fetch(bs_core::BeastError::HttpStatus(429)) => {
            PlatformDiagnostic::RateLimited {
                platform: platform.to_string(),
                retry_after_secs: None,
            }
        }
        other => PlatformDiagnostic::SourceError {
            platform: platform.to_string(),
            detail: other.to_string(),
        },
    }
}

/// Canonicalizes an HTTP(S) URL by stripping common tracking parameters, sorting query
/// parameters, and removing trailing slashes on non-root paths.
#[must_use]
pub fn canonicalize_url(raw: &str) -> Option<String> {
    bs_core::url_norm::normalize_url_strip_tracking(raw)
}

/// Ranked item trait for generic Reciprocal Rank Fusion (RRF) deduplication.
pub trait RrfItem {
    /// Destination URL used for canonical deduplication.
    fn item_url(&self) -> &str;
    /// Sets the fused RRF score.
    fn set_score(&mut self, score: f64);
    /// Current score.
    fn score(&self) -> f64;
}

/// Fuses multiple ranked lists using Reciprocal Rank Fusion (`k = 60.0`) and deduplicates by URL.
pub fn fuse_rrf<T: RrfItem>(batches: Vec<(f64, Vec<T>)>, k: f64, limit: usize) -> Vec<T> {
    let k = if k.is_finite() && k > 0.0 { k } else { 60.0 };
    let mut by_url: HashMap<String, usize> = HashMap::new();
    let mut items: Vec<T> = Vec::new();

    for (weight, batch) in batches {
        let mut seen_in_batch = HashMap::<String, ()>::new();
        for (idx, mut item) in batch.into_iter().enumerate() {
            let key = canonicalize_url(item.item_url())
                .unwrap_or_else(|| item.item_url().trim().to_string());
            if key.is_empty() || seen_in_batch.insert(key.clone(), ()).is_some() {
                continue;
            }
            let contrib = weight / (k + (idx + 1) as f64);
            if let Some(&slot) = by_url.get(&key) {
                let next = items[slot].score() + contrib;
                items[slot].set_score(next);
            } else {
                let slot = items.len();
                item.set_score(contrib);
                by_url.insert(key, slot);
                items.push(item);
            }
        }
    }

    items.sort_by(|a, b| b.score().total_cmp(&a.score()));
    if limit > 0 && items.len() > limit {
        items.truncate(limit);
    }
    items
}

/// Normalized RSS 2.0 / Atom feed entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedEntry {
    /// Entry title.
    pub title: String,
    /// Entry link URL.
    pub url: String,
    /// Summary or description text (HTML tags stripped).
    pub summary: String,
    /// Publication timestamp string if present.
    pub published: Option<String>,
    /// Author name if present.
    pub author: Option<String>,
    /// Source feed identifier.
    pub source: String,
}

/// Parses RSS `<item>` or Atom `<entry>` blocks from XML.
#[must_use]
pub fn parse_feed_entries(xml: &str, source: &str) -> Vec<FeedEntry> {
    let mut out = Vec::new();
    let blocks = if xml.contains("<entry") {
        extract_blocks(xml, "entry")
    } else {
        extract_blocks(xml, "item")
    };
    for block in blocks {
        let title = extract_tag_text(block, "title").unwrap_or_default();
        let url = extract_atom_link(block)
            .or_else(|| extract_tag_text(block, "link"))
            .unwrap_or_default();
        if title.is_empty() && url.is_empty() {
            continue;
        }
        let raw_summary = extract_tag_text(block, "description")
            .or_else(|| extract_tag_text(block, "summary"))
            .or_else(|| extract_tag_text(block, "content"))
            .unwrap_or_default();
        let summary = truncate_chars(&strip_html_tags(&raw_summary), 400);
        let published = extract_tag_text(block, "pubDate")
            .or_else(|| extract_tag_text(block, "published"))
            .or_else(|| extract_tag_text(block, "updated"));
        let author = extract_tag_text(block, "name")
            .or_else(|| extract_tag_text(block, "author"))
            .or_else(|| extract_tag_text(block, "dc:creator"));
        out.push(FeedEntry {
            title: decode_xml_entities(&title),
            url: decode_xml_entities(&url),
            summary,
            published,
            author,
            source: source.to_string(),
        });
    }
    out
}

/// Extracts all `<tag ...>...</tag>` slices from `xml`.
#[must_use]
pub fn extract_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut blocks = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after_open = &rest[start..];
        let Some(end) = after_open.find(&close) else {
            break;
        };
        blocks.push(&after_open[..end + close.len()]);
        rest = &after_open[end + close.len()..];
    }
    blocks
}

/// Extracts inner text of the first `<tag ...>...</tag>` in `block`.
#[must_use]
pub fn extract_tag_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut search = block;
    while let Some(idx) = search.find(&open) {
        let after = &search[idx + open.len()..];
        let next_char = after.chars().next()?;
        if next_char == '>' || next_char.is_whitespace() {
            let gt = after.find('>')?;
            let inner = &after[gt + 1..];
            let end = inner.find(&close)?;
            let raw = strip_cdata(inner[..end].trim());
            return Some(decode_xml_entities(raw).trim().to_string());
        }
        search = after;
    }
    None
}

fn extract_atom_link(block: &str) -> Option<String> {
    let mut rest = block;
    while let Some(idx) = rest.find("<link") {
        let after = &rest[idx..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end];
        if let Some(href) = extract_attr(tag, "href") {
            return Some(href);
        }
        rest = &after[end + 1..];
    }
    None
}

/// Extracts an XML/HTML attribute value (`name="value"` or `name='value'`).
#[must_use]
pub fn extract_attr(tag: &str, name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let pat = format!("{name}={quote}");
        if let Some(idx) = tag.find(&pat) {
            let val_start = &tag[idx + pat.len()..];
            if let Some(end) = val_start.find(quote) {
                return Some(val_start[..end].to_string());
            }
        }
    }
    None
}

fn strip_cdata(s: &str) -> &str {
    s.strip_prefix("<![CDATA[")
        .and_then(|v| v.strip_suffix("]]>"))
        .unwrap_or(s)
}

/// Decodes common XML/HTML entities.
#[must_use]
pub fn decode_xml_entities(s: &str) -> String {
    decode_html_entities(s)
}

/// Decodes named XML/HTML entities (including typography/punctuation) and decimal/hex
/// numeric character references (`&#NNNN;`, `&#xXXXX;`) in a single pass.
#[must_use]
pub fn decode_html_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let Some(semi_idx) = after_amp.find(';').filter(|&i| i > 0 && i <= 16) else {
            out.push('&');
            rest = after_amp;
            continue;
        };
        let entity = &after_amp[..semi_idx];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "hellip" => Some('\u{2026}'),
            "ndash" => Some('\u{2013}'),
            "mdash" => Some('\u{2014}'),
            "lsquo" => Some('\u{2018}'),
            "rsquo" => Some('\u{2019}'),
            "ldquo" => Some('\u{201C}'),
            "rdquo" => Some('\u{201D}'),
            "copy" => Some('\u{00A9}'),
            "reg" => Some('\u{00AE}'),
            "trade" => Some('\u{2122}'),
            num if num.starts_with("#x") || num.starts_with("#X") => {
                u32::from_str_radix(&num[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            num if num.starts_with('#') => num[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &after_amp[semi_idx + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

/// Strips HTML tags and normalizes whitespace.
#[must_use]
pub fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_html_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Truncates a string to at most `max_chars` Unicode scalar values.
#[must_use]
pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let prefix = bs_core::compact::truncate_chars(s, max_chars);
    if prefix.len() < s.len() {
        format!("{prefix}...")
    } else {
        prefix.to_string()
    }
}

/// Returns `true` if `raw_url` is HTTP(S) and its host equals or is a subdomain
/// of one of `allowed_domains`.
#[must_use]
pub fn url_matches_domain(raw_url: &str, allowed_domains: &[&str]) -> bool {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    allowed_domains.iter().any(|dom| {
        let d = dom.to_ascii_lowercase();
        host == d || host.ends_with(&format!(".{d}"))
    })
}

/// Computes elapsed milliseconds since `started`.
#[must_use]
pub fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_html_entities_handles_named_curly_and_numeric_without_double_decode() {
        let input = "Wait&hellip; &ldquo;A&nbsp;&ndash;&nbsp;B&rdquo; &mdash; &#39;ok&#39; &#x2019; &#8212; &amp;lt;";
        assert_eq!(
            decode_html_entities(input),
            "Wait\u{2026} \u{201C}A \u{2013} B\u{201D} \u{2014} 'ok' \u{2019} \u{2014} &lt;"
        );
        assert_eq!(
            decode_xml_entities("x&nbsp;&hellip;&#65;&#x42;"),
            "x \u{2026}AB"
        );
    }

    #[test]
    fn api_get_uses_package_version_user_agent() {
        let req = api_get("https://example.com/api");
        let ua = req
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
            .map(|(_, v)| v.as_str())
            .expect("user-agent header");
        assert!(ua.contains(env!("CARGO_PKG_VERSION")));
        assert!(!ua.contains("0.1.4"));
    }

    #[test]
    fn map_fetch_error_translates_401_403_429() {
        assert!(matches!(
            map_fetch_error(bs_core::BeastError::HttpStatus(401), "demo"),
            SocialError::AuthRequired { ref platform, .. } if platform == "demo"
        ));
        assert!(matches!(
            map_fetch_error(bs_core::BeastError::HttpStatus(403), "demo"),
            SocialError::AuthRequired { ref platform, .. } if platform == "demo"
        ));
        assert!(matches!(
            map_fetch_error(bs_core::BeastError::HttpStatus(429), "demo"),
            SocialError::Fetch(bs_core::BeastError::Blocked {
                status: Some(429),
                ..
            })
        ));
    }

    #[test]
    fn retry_delay_honors_retry_after_and_caps_at_max() {
        let base = Duration::from_millis(250);
        let cap = Duration::from_secs(5);
        assert_eq!(
            retry_delay_for(0, None, base, cap),
            Duration::from_millis(250)
        );
        assert_eq!(
            retry_delay_for(1, None, base, cap),
            Duration::from_millis(500)
        );
        assert_eq!(
            retry_delay_for(2, None, base, cap),
            Duration::from_millis(1000)
        );
        assert_eq!(
            retry_delay_for(0, Some("2"), base, cap),
            Duration::from_secs(2)
        );
        assert_eq!(
            retry_delay_for(0, Some("120"), base, cap),
            Duration::from_secs(5)
        );
        assert_eq!(
            retry_delay_for(0, Some("invalid"), base, cap),
            Duration::from_millis(250)
        );
    }

    #[tokio::test]
    async fn fetch_json_with_retry_recovers_from_429_and_5xx() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct SequenceFetcher {
            calls: AtomicUsize,
            statuses: Vec<u16>,
        }

        #[async_trait::async_trait]
        impl Fetcher for SequenceFetcher {
            async fn fetch(&self, req: FetchRequest) -> bs_core::Result<FetchResponse> {
                let idx = self.calls.fetch_add(1, Ordering::SeqCst);
                let status = self.statuses.get(idx).copied().unwrap_or(200);
                let body = if status == 200 {
                    r#"{"ok":true}"#
                } else {
                    "temporary error"
                };
                Ok(FetchResponse {
                    url: req.url,
                    status,
                    content_type: "application/json".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: if status == 429 {
                        vec![("Retry-After".to_string(), "0".to_string())]
                    } else {
                        Vec::new()
                    },
                    body: bytes::Bytes::from(body),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                })
            }
        }

        let fetcher = SequenceFetcher {
            calls: AtomicUsize::new(0),
            statuses: vec![429, 503, 200],
        };
        let val: serde_json::Value = fetch_json_with_retry_delays(
            &fetcher,
            api_get("https://example.org/data"),
            "demo",
            2,
            Duration::from_millis(1),
            Duration::from_millis(10),
        )
        .await
        .expect("should recover on 3rd attempt");
        assert_eq!(val["ok"], true);
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 3);

        // Exhausted retries should surface the error.
        let always_500 = SequenceFetcher {
            calls: AtomicUsize::new(0),
            statuses: vec![500, 500, 500],
        };
        let err = fetch_json_with_retry_delays::<serde_json::Value>(
            &always_500,
            api_get("https://example.org/data"),
            "demo",
            2,
            Duration::from_millis(1),
            Duration::from_millis(10),
        )
        .await
        .expect_err("should fail after 2 retries");
        assert!(matches!(
            err,
            SocialError::Fetch(bs_core::BeastError::HttpStatus(500))
        ));
        assert_eq!(always_500.calls.load(Ordering::SeqCst), 3);
    }
}

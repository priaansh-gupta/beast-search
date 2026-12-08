#![forbid(unsafe_code)]
//! Internal HTTP response decoding, media-type inspection, and per-fetch cookie jar helpers.

use std::collections::BTreeMap;

use bytes::{Bytes, BytesMut};
use encoding_rs::{Encoding, UTF_8};
use futures_util::StreamExt;
use http::HeaderMap;

use crate::{
    error::{BeastError, Result},
    fallback::{is_refusal_status, stripped_text_len},
    ssrf,
    traits::{ChallengeOutcome, ChallengeRequest, FetchRequest, FetchResponse, HttpMethod},
};

/// Per-fetch cookie jar keyed by `(domain, cookie_name)` to prevent cross-fetch leakage.
#[derive(Debug, Default, Clone)]
pub struct CookieJar {
    entries: BTreeMap<(String, String), String>,
}

impl CookieJar {
    /// Seeds initial `(name, value)` cookies for `host`.
    pub fn seed(&mut self, host: &str, cookies: &[(String, String)]) {
        let domain = host.to_ascii_lowercase();
        for (name, value) in cookies {
            if !name.is_empty() {
                self.entries
                    .insert((domain.clone(), name.clone()), value.clone());
            }
        }
    }

    /// Parses `Set-Cookie` response headers and records cookies scoped to `default_host`.
    pub fn ingest_set_cookie_headers(&mut self, default_host: &str, headers: &HeaderMap) {
        for value in headers.get_all(http::header::SET_COOKIE) {
            let Ok(raw) = value.to_str() else {
                continue;
            };
            let mut parts = raw.split(';');
            let Some(pair) = parts.next() else {
                continue;
            };
            let Some((name, val)) = pair.split_once('=') else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let mut domain = default_host.to_ascii_lowercase();
            for attr in parts {
                if let Some((k, v)) = attr.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("domain") {
                        let d = v.trim().trim_start_matches('.').to_ascii_lowercase();
                        if !d.is_empty() {
                            domain = d;
                        }
                    }
                }
            }
            self.entries
                .insert((domain, name.to_string()), val.trim().to_string());
        }
    }

    /// Parses a semicolon-separated `document.cookie` string for `host`.
    pub fn ingest_cookie_header_str(&mut self, host: &str, cookie_str: &str) {
        let domain = host.to_ascii_lowercase();
        for pair in cookie_str.split(';') {
            let trimmed = pair.trim();
            if let Some((name, val)) = trimmed.split_once('=') {
                let name = name.trim();
                if !name.is_empty() {
                    self.entries
                        .insert((domain.clone(), name.to_string()), val.trim().to_string());
                }
            }
        }
    }

    /// Formats matching cookies as an HTTP `Cookie` header value for `host`.
    #[must_use]
    pub fn header_value_for(&self, host: &str) -> Option<String> {
        let host_lower = host.to_ascii_lowercase();
        let pairs: Vec<String> = self
            .entries
            .iter()
            .filter(|((domain, _), _)| {
                host_lower == *domain || host_lower.ends_with(&format!(".{domain}"))
            })
            .map(|((_, name), val)| format!("{name}={val}"))
            .collect();
        if pairs.is_empty() {
            None
        } else {
            Some(pairs.join("; "))
        }
    }
}

/// Parses a `Content-Type` header into `(lowercase_media_type, Option<charset>)`.
#[must_use]
pub fn parse_content_type(header_val: Option<&str>) -> (String, Option<String>) {
    let Some(raw) = header_val else {
        return ("text/html".to_string(), None);
    };
    let mut parts = raw.split(';');
    let media_type = parts
        .next()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "text/html".to_string());

    let mut charset = None;
    for param in parts {
        if let Some((k, v)) = param.split_once('=') {
            if k.trim().eq_ignore_ascii_case("charset") {
                let cleaned = v.trim().trim_matches('"').trim_matches('\'').trim();
                if !cleaned.is_empty() {
                    charset = Some(cleaned.to_string());
                }
            }
        }
    }
    (media_type, charset)
}

/// Returns `true` if `media_type` is a readable text, HTML, JSON, XML, or JS payload.
#[must_use]
pub fn is_readable_media_type(media_type: &str) -> bool {
    media_type.starts_with("text/")
        || media_type.ends_with("json")
        || media_type.ends_with("xml")
        || media_type.ends_with("javascript")
}

/// Resolves the canonical character encoding name from the declared `charset` or UTF-8 sniff.
///
/// Tolerates an incomplete trailing UTF-8 sequence when streaming truncated at `max_bytes`.
#[must_use]
pub fn detect_charset(declared: Option<&str>, body: &[u8]) -> Option<String> {
    if let Some(label) = declared {
        if let Some(enc) = Encoding::for_label(label.trim().as_bytes()) {
            return Some(enc.name().to_ascii_lowercase());
        }
    }
    if is_utf8_prefix(body) {
        Some("utf-8".to_string())
    } else {
        None
    }
}

/// Decodes `body` using `encoding_rs` for `charset` (defaulting to UTF-8).
#[must_use]
pub fn decode_text(body: &[u8], charset: Option<&str>) -> String {
    let enc = charset
        .and_then(|label| Encoding::for_label(label.trim().as_bytes()))
        .unwrap_or(UTF_8);
    let (decoded, _, _) = enc.decode(body);
    decoded.into_owned()
}

/// Maps a [`wreq::Error`] into a [`BeastError`], preserving timeouts.
#[must_use]
pub fn map_wreq_error(err: &wreq::Error) -> BeastError {
    if err.is_timeout() {
        BeastError::Timeout
    } else {
        BeastError::Transport(err.to_string())
    }
}

/// Converts [`HttpMethod`] to [`wreq::Method`].
#[must_use]
pub const fn to_wreq_method(method: HttpMethod) -> wreq::Method {
    match method {
        HttpMethod::Get => wreq::Method::GET,
        HttpMethod::Post => wreq::Method::POST,
        HttpMethod::Put => wreq::Method::PUT,
        HttpMethod::Delete => wreq::Method::DELETE,
        HttpMethod::Head => wreq::Method::HEAD,
    }
}

/// Decoded HTTP response payload from a single non-redirect hop.
pub struct HopPayload {
    /// Final resolved URL of the hop.
    pub url: String,
    /// HTTP status code.
    pub status: u16,
    /// Lowercase media type.
    pub content_type: String,
    /// Detected or declared charset name.
    pub charset: Option<String>,
    /// Response headers.
    pub headers: Vec<(String, String)>,
    /// Streamed body bytes (truncated at `max_bytes`).
    pub body: Bytes,
}

/// Validates status & media type and streams a [`wreq::Response`] up to `req.max_bytes`.
///
/// # Errors
///
/// Returns [`BeastError::Blocked`], [`BeastError::HttpStatus`],
/// [`BeastError::UnsupportedMediaType`], [`BeastError::Timeout`], or [`BeastError::Transport`].
pub async fn read_hop_payload(
    url: String,
    resp: wreq::Response,
    req: &FetchRequest,
) -> Result<HopPayload> {
    let status = resp.status().as_u16();
    if req.allow_fallbacks && is_refusal_status(status) {
        return Err(BeastError::Blocked {
            status: Some(status),
            reason: format!("HTTP {status}"),
        });
    }
    if status >= 400 {
        return Err(BeastError::HttpStatus(status));
    }

    let raw_ct = resp
        .headers()
        .get(http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok());
    let (content_type, declared_charset) = parse_content_type(raw_ct);
    if !is_readable_media_type(&content_type) {
        return Err(BeastError::UnsupportedMediaType(content_type));
    }

    let headers: Vec<(String, String)> = resp
        .headers()
        .iter()
        .filter_map(|(k, v)| {
            v.to_str()
                .ok()
                .map(|val| (k.as_str().to_string(), val.to_string()))
        })
        .collect();

    let mut stream = resp.bytes_stream();
    let mut buf = BytesMut::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|err| map_wreq_error(&err))?;
        let remaining = req.max_bytes.saturating_sub(buf.len());
        if remaining == 0 {
            break;
        }
        if chunk.len() >= remaining {
            buf.extend_from_slice(&chunk[..remaining]);
            break;
        }
        buf.extend_from_slice(&chunk);
    }
    let body = buf.freeze();

    let charset = detect_charset(declared_charset.as_deref(), &body);
    Ok(HopPayload {
        url,
        status,
        content_type,
        charset,
        headers,
        body,
    })
}

/// Builds a [`ChallengeRequest`] from a [`HopPayload`] and current request headers.
#[must_use]
pub fn make_challenge_request(hop: &HopPayload, headers: &[(String, String)]) -> ChallengeRequest {
    let html = decode_text(&hop.body, hop.charset.as_deref());
    let mut creq = ChallengeRequest::new(&hop.url, html);
    creq.user_agent = find_user_agent(headers);
    creq
}

/// Applies a same-origin [`ChallengeOutcome`] to produce the next round's [`FetchRequest`].
pub fn apply_challenge_outcome(
    current_url: &str,
    outcome: &ChallengeOutcome,
    base_req: &FetchRequest,
    jar: &mut CookieJar,
) -> Option<FetchRequest> {
    let resolved = ssrf::resolve_redirect_url(current_url, &outcome.url).ok()?;
    let site = ssrf::validate_url_with(current_url, &|_| true).ok()?;
    let target = ssrf::validate_url_with(&resolved, &|_| true).ok()?;
    if !site.same_origin(&target) {
        return None;
    }
    if let Some(cookie) = &outcome.cookie {
        jar.ingest_cookie_header_str(&site.host, cookie);
    }

    let mut next = base_req.clone();
    next.method = outcome.method;
    next.url = resolved;
    next.body = outcome.body.as_ref().map(|b| b.as_bytes().to_vec());
    next.content_type = outcome.content_type.clone();
    next.headers.clear();
    next.cookies.clear();
    Some(next)
}

/// Assembles a [`FetchResponse`] from a resolved [`HopPayload`] and extracted metadata.
#[must_use]
pub fn build_response(
    shown_url: Option<String>,
    hop: HopPayload,
    title: Option<String>,
    text: Option<String>,
) -> FetchResponse {
    FetchResponse {
        url: shown_url.unwrap_or(hop.url),
        status: hop.status,
        content_type: hop.content_type,
        charset: hop.charset,
        headers: hop.headers,
        body: hop.body,
        title,
        text,
        elapsed_ms: 0,
    }
}

/// Returns extracted text length (or stripped HTML text length when no extractor ran).
#[must_use]
pub fn effective_text_len(resp: &FetchResponse) -> usize {
    resp.text
        .as_deref()
        .map(str::len)
        .unwrap_or_else(|| stripped_text_len(&resp.body))
}

/// Finds a caller-supplied `User-Agent` header value, if present.
#[must_use]
pub fn find_user_agent(headers: &[(String, String)]) -> Option<String> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
        .map(|(_, v)| v.clone())
}

fn is_utf8_prefix(bytes: &[u8]) -> bool {
    match std::str::from_utf8(bytes) {
        Ok(_) => true,
        Err(err) => err.error_len().is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_truncated_utf8_and_declared_charset() {
        // Complete UTF-8 + truncated 3-byte checkmark (\xe2\x9c\x93 -> \xe2\x9c)
        let truncated = b"Hello \xe2\x9c";
        assert_eq!(detect_charset(None, truncated).as_deref(), Some("utf-8"));
        assert_eq!(detect_charset(None, b"bad\xffbyte"), None);
        assert_eq!(
            detect_charset(Some("latin1"), b"bad\xffbyte").as_deref(),
            Some("windows-1252")
        );
        assert_eq!(decode_text(b"Caf\xe9", Some("latin1")), "Café");
    }

    #[test]
    fn cookie_jar_scopes_by_domain() {
        let mut jar = CookieJar::default();
        jar.ingest_cookie_header_str("site.test", "passed=1; theme=dark");
        assert_eq!(
            jar.header_value_for("site.test").as_deref(),
            Some("passed=1; theme=dark")
        );
        assert_eq!(jar.header_value_for("other.test"), None);
    }
}

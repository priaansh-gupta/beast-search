#![forbid(unsafe_code)]
//! Internal HTTP response decoding, media-type inspection, and per-fetch cookie jar helpers.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

use bytes::{Bytes, BytesMut};
use encoding_rs::{Encoding, UTF_8};
use futures_util::{Stream, StreamExt};
use http::HeaderMap;
use serde::{Deserialize, Serialize};

use crate::{
    error::{BeastError, Result},
    fallback::{detect_bot_check, is_refusal_status, stripped_text_len},
    ssrf,
    traits::{
        ChallengeOutcome, ChallengeRequest, FetchRequest, FetchResponse, HttpMethod,
        ImpersonateProfile,
    },
};

/// Default maximum decoded HTTP response body size (2 MiB).
pub const DEFAULT_MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

/// Maximum number of response headers retained per HTTP hop.
pub const MAX_RESPONSE_HEADERS: usize = 256;

/// Maximum cumulative response header bytes retained per HTTP hop (256 KiB).
pub const MAX_RESPONSE_HEADER_BYTES: usize = 256 * 1024;

/// Maximum cookies stored inside a single per-fetch [`CookieJar`].
pub const MAX_COOKIES_PER_JAR: usize = 256;

/// Maximum byte length of a single cookie name or value in [`CookieJar`].
pub const MAX_COOKIE_VALUE_BYTES: usize = 4096;

#[derive(Debug, Clone)]
struct CookieEntry {
    value: String,
    secure: bool,
}

/// Per-fetch cookie jar keyed by `(domain, cookie_name)` to prevent cross-fetch leakage.
#[derive(Debug, Default, Clone)]
pub struct CookieJar {
    entries: BTreeMap<(String, String), CookieEntry>,
}

impl CookieJar {
    fn insert_bounded(&mut self, domain: String, name: String, value: String, secure: bool) {
        if name.is_empty()
            || name.len() > MAX_COOKIE_VALUE_BYTES
            || value.len() > MAX_COOKIE_VALUE_BYTES
        {
            return;
        }
        let key = (domain, name);
        if !self.entries.contains_key(&key) && self.entries.len() >= MAX_COOKIES_PER_JAR {
            return;
        }
        self.entries.insert(key, CookieEntry { value, secure });
    }

    /// Seeds initial `(name, value)` cookies for `host`.
    pub fn seed(&mut self, host: &str, cookies: &[(String, String)]) {
        let domain = host.to_ascii_lowercase();
        for (name, value) in cookies {
            self.insert_bounded(domain.clone(), name.clone(), value.clone(), false);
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
            let default_lower = default_host.to_ascii_lowercase();
            let mut domain = default_lower.clone();
            let mut secure = false;
            for attr in parts {
                let attr_trimmed = attr.trim();
                if attr_trimmed.eq_ignore_ascii_case("secure") {
                    secure = true;
                } else if let Some((k, v)) = attr_trimmed.split_once('=')
                    && k.trim().eq_ignore_ascii_case("domain")
                {
                    let d = v.trim().trim_start_matches('.').to_ascii_lowercase();
                    // Only accept Domain= if it contains a dot (not a bare TLD) and
                    // domain-matches the responding origin host to block cross-domain poisoning.
                    if d.contains('.')
                        && !d.ends_with('.')
                        && (default_lower == d || default_lower.ends_with(&format!(".{d}")))
                        && default_lower.parse::<std::net::IpAddr>().is_err()
                    {
                        domain = d;
                    }
                }
            }
            self.insert_bounded(domain, name.to_string(), val.trim().to_string(), secure);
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
                    self.insert_bounded(
                        domain.clone(),
                        name.to_string(),
                        val.trim().to_string(),
                        false,
                    );
                }
            }
        }
    }

    /// Formats matching cookies as an HTTP `Cookie` header value for `host` (assumes HTTPS).
    #[must_use]
    pub fn header_value_for(&self, host: &str) -> Option<String> {
        self.header_value_for_scheme(host, true)
    }

    /// Formats matching cookies as an HTTP `Cookie` header value for `host` and transport scheme.
    ///
    /// Cookies marked `Secure` are omitted when `is_https` is `false`.
    #[must_use]
    pub fn header_value_for_scheme(&self, host: &str, is_https: bool) -> Option<String> {
        let host_lower = host.to_ascii_lowercase();
        let pairs: Vec<String> = self
            .entries
            .iter()
            .filter(|((domain, _), entry)| {
                (!entry.secure || is_https)
                    && (host_lower == *domain || host_lower.ends_with(&format!(".{domain}")))
            })
            .map(|((_, name), entry)| format!("{name}={}", entry.value))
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
        if let Some((k, v)) = param.split_once('=')
            && k.trim().eq_ignore_ascii_case("charset")
        {
            let cleaned = v.trim().trim_matches('"').trim_matches('\'').trim();
            if !cleaned.is_empty() {
                charset = Some(cleaned.to_string());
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
    if let Some(label) = declared
        && let Some(enc) = Encoding::for_label(label.trim().as_bytes())
    {
        return Some(enc.name().to_ascii_lowercase());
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
    if !req.allow_binary && !is_readable_media_type(&content_type) {
        return Err(BeastError::UnsupportedMediaType(content_type));
    }

    let mut headers = Vec::with_capacity(resp.headers().len().min(MAX_RESPONSE_HEADERS));
    let mut header_bytes = 0usize;
    for (k, v) in resp.headers() {
        if headers.len() >= MAX_RESPONSE_HEADERS {
            break;
        }
        let Ok(val) = v.to_str() else {
            continue;
        };
        let entry_len = k.as_str().len().saturating_add(val.len());
        if header_bytes.saturating_add(entry_len) > MAX_RESPONSE_HEADER_BYTES {
            break;
        }
        header_bytes = header_bytes.saturating_add(entry_len);
        headers.push((k.as_str().to_string(), val.to_string()));
    }

    let body = read_stream_capped(resp.bytes_stream(), req.max_bytes).await?;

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

/// Streams a byte stream into a [`Bytes`] buffer truncated at `max_bytes`.
///
/// Stopping iteration on reaching `max_bytes` also bounds transparent HTTP
/// decompression (`gzip`, `brotli`, `deflate`, `zstd`) inside `wreq`.
///
/// # Errors
///
/// Propagates transport/timeout errors from `stream`.
pub async fn read_stream_capped<S>(stream: S, max_bytes: usize) -> Result<Bytes>
where
    S: Stream<Item = std::result::Result<Bytes, wreq::Error>>,
{
    if max_bytes == 0 {
        return Ok(Bytes::new());
    }
    tokio::pin!(stream);
    let mut buf = BytesMut::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|err| map_wreq_error(&err))?;
        let remaining = max_bytes.saturating_sub(buf.len());
        if remaining == 0 {
            break;
        }
        if chunk.len() >= remaining {
            buf.extend_from_slice(&chunk[..remaining]);
            break;
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf.freeze())
}

/// Reads from a synchronous [`Read`] source (e.g. a gzip/deflate/zstd decoder)
/// while strictly rejecting decompression bombs that exceed `max_bytes`.
///
/// # Errors
///
/// Returns [`BeastError::Io`] on read failures or [`BeastError::Transport`] when
/// the decoded payload exceeds `max_bytes`.
pub fn read_reader_capped<R: Read>(reader: R, max_bytes: usize) -> Result<Vec<u8>> {
    let limit = (max_bytes as u64).saturating_add(1);
    let mut out = Vec::new();
    reader
        .take(limit)
        .read_to_end(&mut out)
        .map_err(BeastError::Io)?;
    if out.len() > max_bytes {
        return Err(BeastError::Transport(format!(
            "decoded payload exceeded {max_bytes} byte limit"
        )));
    }
    Ok(out)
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

/// Maximum `Retry-After` delta honored by [`parse_retry_after`] (1 hour).
pub const MAX_RETRY_AFTER_SECS: u64 = 3600;

/// Base backoff delay for retrying transient HTTP 5xx responses.
pub const TRANSIENT_RETRY_BASE: Duration = Duration::from_millis(250);

/// Maximum backoff delay for retrying transient HTTP 5xx responses.
pub const TRANSIENT_RETRY_MAX: Duration = Duration::from_secs(2);

/// Maximum number of polite retries on transient HTTP 5xx responses (`500`/`502`/`503`/`504`).
pub const TRANSIENT_MAX_RETRIES: usize = 1;

/// Returns `true` for transient server error statuses eligible for polite backoff retry.
#[must_use]
pub const fn is_transient_retryable_status(status: u16) -> bool {
    matches!(status, 500 | 502 | 503 | 504)
}

/// Returns alternate legitimate browser impersonation profiles to try when `initial`
/// encounters a non-auth WAF/rate-limit/TLS mismatch block.
///
/// Covers all three TLS/H2 browser families (`Chrome`/`Edge`, `Firefox`, `Safari`).
/// Returns an empty slice only for [`ImpersonateProfile::None`].
#[must_use]
pub const fn alternate_impersonate_profiles(
    initial: ImpersonateProfile,
) -> &'static [ImpersonateProfile] {
    match initial {
        ImpersonateProfile::Chrome | ImpersonateProfile::Edge => {
            &[ImpersonateProfile::Firefox, ImpersonateProfile::Safari]
        }
        ImpersonateProfile::Safari => &[ImpersonateProfile::Chrome, ImpersonateProfile::Firefox],
        ImpersonateProfile::Firefox => &[ImpersonateProfile::Chrome, ImpersonateProfile::Safari],
        ImpersonateProfile::Random => &[ImpersonateProfile::Chrome, ImpersonateProfile::Firefox],
        ImpersonateProfile::None => &[],
    }
}

/// Returns `true` for request header names bound to a specific browser profile family
/// (`User-Agent` and `Sec-CH-UA*` Client Hints) that must be cleared before switching
/// impersonation profiles.
#[must_use]
pub fn is_profile_bound_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("user-agent")
        || name
            .as_bytes()
            .get(..9)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"sec-ch-ua"))
}

/// Removes profile-bound headers (`User-Agent`, `Sec-CH-UA*`) from `headers` so a retry
/// with an alternate browser family emits only that family's coherent emulation defaults.
pub fn strip_profile_bound_headers(headers: &mut Vec<(String, String)>) {
    headers.retain(|(k, _)| !is_profile_bound_header(k));
}

/// Returns `true` when `err` represents a block where trying an alternate browser
/// profile may succeed legitimately (never rotates on `401`/`402` auth/paywall or `451` geo).
#[must_use]
pub fn should_try_alternate_profile(err: &BeastError) -> bool {
    classify_transport_error(err).should_rotate_persona()
}

/// Maximum number of distinct hosts retained by [`AimdPacer`].
const MAX_AIMD_HOSTS: usize = 4096;

/// Structured classification of an HTTP response or transport failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockKind {
    /// Origin explicitly rate-limited the client (HTTP `429` or retry-after throttling).
    RateLimited,
    /// Authentication wall or paywall (HTTP `401`/`402` or login/subscription prompt).
    AuthOrPaywall,
    /// Bot-check interstitial, CAPTCHA, or WAF challenge (Cloudflare, PerimeterX, Anubis, etc.).
    WafChallenge,
    /// TLS handshake / fingerprint / certificate mismatch signal.
    TlsMismatch,
    /// Geographic restriction (HTTP `451` or regional unavailability message).
    GeoUnavailable,
    /// Transient server/network error eligible for backoff retry.
    Transient,
    /// No block detected.
    None,
}

impl BlockKind {
    /// Returns `true` for any non-[`BlockKind::None`] classification.
    #[must_use]
    pub const fn is_blocked(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Returns `true` when rotating browser persona may help recover.
    ///
    /// Explicitly returns `false` for [`BlockKind::AuthOrPaywall`] and [`BlockKind::GeoUnavailable`].
    #[must_use]
    pub const fn should_rotate_persona(self) -> bool {
        matches!(
            self,
            Self::RateLimited | Self::WafChallenge | Self::TlsMismatch
        )
    }

    /// Returns `true` when backing off and retrying is appropriate.
    #[must_use]
    pub const fn should_retry(self) -> bool {
        matches!(self, Self::RateLimited | Self::Transient)
    }
}

/// Classifies an HTTP response into a [`BlockKind`] using status, header, and body heuristics.
#[must_use]
pub fn classify_block(status: u16, headers: &[(String, String)], body: &[u8]) -> BlockKind {
    if status == 429 {
        return BlockKind::RateLimited;
    }
    if matches!(status, 401 | 402) {
        return BlockKind::AuthOrPaywall;
    }
    if status == 451 {
        return BlockKind::GeoUnavailable;
    }
    if matches!(status, 525 | 526) {
        return BlockKind::TlsMismatch;
    }

    let sample_len = body.len().min(32 * 1024);
    let body_lower = String::from_utf8_lossy(&body[..sample_len]).to_ascii_lowercase();
    let has_cf_challenge = headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("cf-mitigated") && v.to_ascii_lowercase().contains("challenge")
    });
    let has_retry_after = headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("retry-after"));

    if status == 503 && has_retry_after && body_lower.contains("rate limit") {
        return BlockKind::RateLimited;
    }
    if detect_bot_check(body).is_some() || has_cf_challenge {
        return BlockKind::WafChallenge;
    }
    if matches!(status, 403 | 202 | 405) {
        if contains_any(
            &body_lower,
            &[
                "not available in your country",
                "not available in your region",
                "unavailable in your location",
                "geo-blocked",
                "geoblocked",
                "restricted in your region",
            ],
        ) {
            return BlockKind::GeoUnavailable;
        }
        if contains_any(
            &body_lower,
            &[
                "sign in to continue",
                "subscribe to read",
                "login required",
                "authentication required",
                "paywall",
            ],
        ) {
            return BlockKind::AuthOrPaywall;
        }
        if contains_any(
            &body_lower,
            &[
                "ja3",
                "ja4",
                "tls fingerprint",
                "ssl handshake",
                "unsupported browser",
            ],
        ) {
            return BlockKind::TlsMismatch;
        }
        if status == 403
            || contains_any(
                &body_lower,
                &[
                    "captcha",
                    "attention required",
                    "access denied",
                    "verify you are human",
                    "datadome",
                    "perimeterx",
                    "akamai",
                ],
            )
        {
            return BlockKind::WafChallenge;
        }
    }
    if matches!(status, 500 | 502 | 503 | 504 | 520..=524) {
        return BlockKind::Transient;
    }
    BlockKind::None
}

/// Classifies a transport-level [`BeastError`] into a [`BlockKind`].
#[must_use]
pub fn classify_transport_error(err: &BeastError) -> BlockKind {
    match err {
        BeastError::Timeout => BlockKind::Transient,
        BeastError::HttpStatus(status) => classify_block(*status, &[], &[]),
        BeastError::Blocked {
            status: Some(status),
            reason,
        } => classify_block(*status, &[], reason.as_bytes()),
        BeastError::Blocked {
            status: None,
            reason,
        } => classify_block(403, &[], reason.as_bytes()),
        BeastError::Transport(msg) => {
            let lower = msg.to_ascii_lowercase();
            if contains_any(
                &lower,
                &["tls", "ssl", "handshake", "certificate", "invalid peer"],
            ) {
                BlockKind::TlsMismatch
            } else if contains_any(
                &lower,
                &[
                    "timeout",
                    "timed out",
                    "connection reset",
                    "temporarily unavailable",
                    "eof",
                    "broken pipe",
                ],
            ) {
                BlockKind::Transient
            } else {
                BlockKind::None
            }
        }
        _ => BlockKind::None,
    }
}

/// Builds an opt-in Wayback Machine CDX API query URL for the latest HTTP 200 snapshot.
///
/// Returns `None` if `target_url` is not a valid `http`/`https` URL.
#[must_use]
pub fn wayback_cdx_url(target_url: &str) -> Option<String> {
    let parsed = url::Url::parse(target_url.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let mut cdx = url::Url::parse("https://web.archive.org/cdx/search/cdx").ok()?;
    cdx.query_pairs_mut()
        .append_pair("url", parsed.as_str())
        .append_pair("output", "json")
        .append_pair("filter", "statuscode:200")
        .append_pair("limit", "1")
        .append_pair("sort", "reverse");
    Some(cdx.into())
}

/// Builds a raw (`id_`) Wayback Machine snapshot URL from a CDX timestamp and original URL.
#[must_use]
pub fn wayback_snapshot_url(timestamp: &str, original_url: &str) -> Option<String> {
    let ts = timestamp.trim();
    if !(8..=14).contains(&ts.len()) || !ts.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parsed = url::Url::parse(original_url.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    Some(format!("https://web.archive.org/web/{ts}id_/{parsed}"))
}

/// Formats a Wayback timestamp (`YYYYMMDD` or `YYYYMMDDHHMMSS`) as `[cached snapshot: YYYY-MM-DD]`.
#[must_use]
pub fn format_snapshot_label(timestamp: &str) -> Option<String> {
    let ts = timestamp.trim();
    if ts.len() < 8 || !ts.bytes().take(8).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year = &ts[0..4];
    let month = &ts[4..6];
    let day = &ts[6..8];
    Some(format!("[cached snapshot: {year}-{month}-{day}]"))
}

/// Parses the latest `(timestamp, original_url)` row from a Wayback CDX JSON response.
#[must_use]
pub fn parse_wayback_cdx_latest(json_body: &[u8]) -> Option<(String, String)> {
    let rows: Vec<Vec<String>> = serde_json::from_slice(json_body).ok()?;
    if rows.len() < 2 {
        return None;
    }
    let header = &rows[0];
    let ts_idx = header.iter().position(|h| h == "timestamp")?;
    let orig_idx = header.iter().position(|h| h == "original")?;
    let latest = &rows[1];
    let ts = latest.get(ts_idx)?.trim().to_string();
    let orig = latest.get(orig_idx)?.trim().to_string();
    if ts.is_empty() || orig.is_empty() {
        return None;
    }
    Some((ts, orig))
}

/// Parses a `Retry-After` header value using the current wall-clock time.
///
/// Supports both integer delay-seconds and HTTP-date formats (RFC 9110 IMF-fixdate,
/// RFC 850, and asctime), clamped safely to [`MAX_RETRY_AFTER_SECS`].
#[must_use]
pub fn parse_retry_after(value: &str) -> Option<Duration> {
    parse_retry_after_at(value, now_epoch_secs())
}

/// Deterministic parser for a `Retry-After` header value relative to `now_epoch_secs`.
///
/// Supports:
/// - Integer delay-seconds (e.g. `"12"`, `" 0 "`, clamped to [`MAX_RETRY_AFTER_SECS`]).
/// - RFC 9110 IMF-fixdate (e.g. `"Wed, 21 Oct 2015 07:28:00 GMT"`).
/// - Obsolete RFC 850 (e.g. `"Sunday, 06-Nov-94 08:49:37 GMT"`).
/// - Obsolete asctime (e.g. `"Sun Nov  6 08:49:37 1994"`).
///
/// Past HTTP-dates return `Some(Duration::ZERO)`. Empty, negative, or malformed inputs
/// return `None`.
#[must_use]
pub fn parse_retry_after_at(value: &str, now_epoch_secs: u64) -> Option<Duration> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        let secs = trimmed.parse::<u64>().ok()?;
        return Some(Duration::from_secs(secs.min(MAX_RETRY_AFTER_SECS)));
    }

    let target_secs = parse_http_date_epoch_secs(trimmed)?;
    let delta_secs = target_secs.saturating_sub(now_epoch_secs);
    Some(Duration::from_secs(delta_secs.min(MAX_RETRY_AFTER_SECS)))
}

fn now_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn parse_http_date_epoch_secs(raw: &str) -> Option<u64> {
    parse_imf_or_rfc850_epoch_secs(raw).or_else(|| parse_asctime_epoch_secs(raw))
}

fn parse_imf_or_rfc850_epoch_secs(raw: &str) -> Option<u64> {
    let after_comma = raw.split_once(',').map_or(raw, |(_, rest)| rest).trim();
    let mut parts = after_comma.split_ascii_whitespace();
    let first = parts.next()?;
    let (day, month_str, year, time_str) = if first.contains('-') {
        // RFC 850: DD-Mon-YY HH:MM:SS GMT
        let mut dparts = first.split('-');
        let day: u32 = dparts.next()?.parse().ok()?;
        let month_str = dparts.next()?;
        let yy: i64 = dparts.next()?.parse().ok()?;
        if dparts.next().is_some() || !(0..=99).contains(&yy) {
            return None;
        }
        let year = if yy >= 70 { 1900 + yy } else { 2000 + yy };
        let time_str = parts.next()?;
        (day, month_str, year, time_str)
    } else {
        // IMF-fixdate: DD Mon YYYY HH:MM:SS GMT
        let day: u32 = first.parse().ok()?;
        let month_str = parts.next()?;
        let year: i64 = parts.next()?.parse().ok()?;
        let time_str = parts.next()?;
        (day, month_str, year, time_str)
    };
    let tz = parts.next()?;
    if parts.next().is_some() || !tz.eq_ignore_ascii_case("GMT") {
        return None;
    }
    civil_time_to_epoch_secs(year, month_str, day, time_str)
}

fn parse_asctime_epoch_secs(raw: &str) -> Option<u64> {
    // asctime: Wkd Mon SP*DD HH:MM:SS YYYY
    let mut parts = raw.split_ascii_whitespace();
    let _weekday = parts.next()?;
    let month_str = parts.next()?;
    let day: u32 = parts.next()?.parse().ok()?;
    let time_str = parts.next()?;
    let year: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    civil_time_to_epoch_secs(year, month_str, day, time_str)
}

fn civil_time_to_epoch_secs(year: i64, month_str: &str, day: u32, time_str: &str) -> Option<u64> {
    let month: u32 = match month_str.to_ascii_lowercase().as_str() {
        "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "apr" => 4,
        "may" => 5,
        "jun" => 6,
        "jul" => 7,
        "aug" => 8,
        "sep" => 9,
        "oct" => 10,
        "nov" => 11,
        "dec" => 12,
        _ => return None,
    };

    if !(1970..=9999).contains(&year) || !(1..=31).contains(&day) {
        return None;
    }
    if day > days_in_month(year, month) {
        return None;
    }

    let mut time_parts = time_str.split(':');
    let hour: u64 = time_parts.next()?.parse().ok()?;
    let minute: u64 = time_parts.next()?.parse().ok()?;
    let second: u64 = time_parts.next()?.parse().ok()?;
    if time_parts.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    let days = days_from_civil(year, month, day);
    if days < 0 {
        return None;
    }
    (days as u64)
        .checked_mul(86_400)?
        .checked_add(hour * 3_600)?
        .checked_add(minute * 60)?
        .checked_add(second)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Howard Hinnant's civil-to-days algorithm (days since 1970-01-01).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(month);
    let d = i64::from(day);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Finds and parses a `Retry-After` header value from a response header slice.
#[must_use]
pub fn parse_retry_after_header(headers: &[(String, String)]) -> Option<Duration> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
        .and_then(|(_, v)| parse_retry_after(v))
}

/// Computes exponential backoff capped at `max` with deterministic ±25% jitter.
#[must_use]
pub fn backoff_with_jitter(base: Duration, attempt: u32, max: Duration, seed: u64) -> Duration {
    let shift = attempt.min(16);
    let factor = 1u64 << shift;
    let base_ms = (base.as_millis() as u64).saturating_mul(factor);
    let max_ms = max.as_millis() as u64;
    let capped_ms = base_ms.min(max_ms);
    // Deterministic xorshift mix into [-25%, +25%] band.
    let mut x = seed ^ u64::from(attempt).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    if x == 0 {
        x = 0x517c_c1b7_2722_0a95;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    let unit = (x % 501) as i64 - 250; // [-250, +250] per-mille
    let adjusted = (capped_ms as i128 * (1000 + i128::from(unit))) / 1000;
    let final_ms = adjusted.max(0).min(i128::from(max_ms)) as u64;
    Duration::from_millis(final_ms)
}

#[derive(Debug, Clone)]
struct AimdState {
    delay: Duration,
    consecutive_throttles: u32,
}

/// Adaptive per-domain AIMD (Additive Increase / Multiplicative Decrease) pacer.
///
/// Tightens request delay linearly on successes and backs off multiplicatively on
/// rate-limits/throttling (honoring `Retry-After` when larger).
#[derive(Debug)]
pub struct AimdPacer {
    initial_delay: Duration,
    min_delay: Duration,
    max_delay: Duration,
    additive_decrease_step: Duration,
    backoff_multiplier: f64,
    hosts: Mutex<HashMap<String, AimdState>>,
}

impl Default for AimdPacer {
    fn default() -> Self {
        Self::new(
            Duration::from_millis(200),
            Duration::from_millis(50),
            Duration::from_secs(30),
        )
    }
}

impl AimdPacer {
    /// Creates an [`AimdPacer`] bounded between `min_delay` and `max_delay`.
    #[must_use]
    pub fn new(initial_delay: Duration, min_delay: Duration, max_delay: Duration) -> Self {
        let min_d = min_delay.min(max_delay);
        let init_d = initial_delay.clamp(min_d, max_delay);
        Self {
            initial_delay: init_d,
            min_delay: min_d,
            max_delay,
            additive_decrease_step: Duration::from_millis(50),
            backoff_multiplier: 2.0,
            hosts: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the current unjittered inter-request delay for `host`.
    #[must_use]
    pub fn current_delay(&self, host: &str) -> Duration {
        let key = host.to_ascii_lowercase();
        let guard = self
            .hosts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.get(&key).map_or(self.initial_delay, |s| s.delay)
    }

    /// Records a successful request to `host`, additively reducing delay toward `min_delay`.
    pub fn on_success(&self, host: &str) {
        let key = host.to_ascii_lowercase();
        let mut guard = self
            .hosts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let state = self.entry_mut(&mut guard, &key);
        state.consecutive_throttles = 0;
        state.delay = state
            .delay
            .saturating_sub(self.additive_decrease_step)
            .max(self.min_delay);
    }

    /// Records a throttling event (`429`/`503`) for `host`, multiplicatively increasing delay
    /// and honoring `retry_after` when larger. Returns the new effective delay.
    pub fn on_throttle(&self, host: &str, retry_after: Option<Duration>) -> Duration {
        let key = host.to_ascii_lowercase();
        let mut guard = self
            .hosts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let state = self.entry_mut(&mut guard, &key);
        state.consecutive_throttles = state.consecutive_throttles.saturating_add(1);
        let scaled_ms = (state.delay.as_secs_f64() * 1000.0 * self.backoff_multiplier)
            .round()
            .max(1.0) as u64;
        let mut next = Duration::from_millis(scaled_ms).min(self.max_delay);
        if let Some(ra) = retry_after {
            next = next.max(ra.min(self.max_delay));
        }
        state.delay = next.max(self.min_delay);
        state.delay
    }

    /// Returns a jittered delay around the current delay for `host`.
    #[must_use]
    pub fn next_delay_for(&self, host: &str, jitter_seed: u64) -> Duration {
        let current = self.current_delay(host);
        backoff_with_jitter(current, 0, self.max_delay, jitter_seed)
    }

    fn entry_mut<'a>(
        &self,
        map: &'a mut HashMap<String, AimdState>,
        key: &str,
    ) -> &'a mut AimdState {
        if !map.contains_key(key) {
            if map.len() >= MAX_AIMD_HOSTS
                && let Some(evict) = map.keys().next().cloned()
            {
                map.remove(&evict);
            }
            map.insert(
                key.to_string(),
                AimdState {
                    delay: self.initial_delay,
                    consecutive_throttles: 0,
                },
            );
        }
        map.entry(key.to_string()).or_insert(AimdState {
            delay: self.initial_delay,
            consecutive_throttles: 0,
        })
    }
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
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

    #[test]
    fn cookie_jar_and_reader_enforce_bounds() {
        let mut jar = CookieJar::default();
        let big_val = "x".repeat(MAX_COOKIE_VALUE_BYTES + 1);
        jar.ingest_cookie_header_str("site.test", &format!("big={big_val}; ok=1"));
        assert_eq!(jar.header_value_for("site.test").as_deref(), Some("ok=1"));
        for i in 0..(MAX_COOKIES_PER_JAR + 32) {
            jar.ingest_cookie_header_str("site.test", &format!("c{i}=1"));
        }
        assert!(jar.entries.len() <= MAX_COOKIES_PER_JAR);

        let ok = read_reader_capped(std::io::Cursor::new(b"hello"), 5).unwrap();
        assert_eq!(ok, b"hello");
        assert!(read_reader_capped(std::io::Cursor::new(b"hello!"), 5).is_err());
    }

    #[test]
    fn cookie_jar_blocks_cross_domain_and_bare_tld_set_cookie() {
        let mut jar = CookieJar::default();
        let mut headers = HeaderMap::new();
        headers.append(
            http::header::SET_COOKIE,
            "evil=1; Domain=target.example".parse().unwrap(),
        );
        headers.append(
            http::header::SET_COOKIE,
            "tld=1; Domain=example".parse().unwrap(),
        );
        headers.append(
            http::header::SET_COOKIE,
            "sub=1; Domain=.attacker.example".parse().unwrap(),
        );
        jar.ingest_set_cookie_headers("a.attacker.example", &headers);

        // Cross-domain & bare-TLD cookies must never reach target.example or other.example.
        assert_eq!(jar.header_value_for("target.example"), None);
        assert_eq!(jar.header_value_for("other.example"), None);
        // Valid parent domain cookie is accepted for matching subdomains.
        let sub_hdr = jar.header_value_for("b.attacker.example").unwrap();
        assert!(sub_hdr.contains("sub=1"));
        assert!(!sub_hdr.contains("evil=1"));
        assert!(!sub_hdr.contains("tld=1"));
    }

    #[test]
    fn cookie_jar_restricts_secure_cookies_to_https() {
        let mut jar = CookieJar::default();
        let mut headers = HeaderMap::new();
        headers.append(
            http::header::SET_COOKIE,
            "sid=secret; Secure; HttpOnly".parse().unwrap(),
        );
        headers.append(http::header::SET_COOKIE, "theme=dark".parse().unwrap());
        jar.ingest_set_cookie_headers("app.example", &headers);

        assert_eq!(
            jar.header_value_for_scheme("app.example", false).as_deref(),
            Some("theme=dark")
        );
        assert_eq!(
            jar.header_value_for_scheme("app.example", true).as_deref(),
            Some("sid=secret; theme=dark")
        );
        assert_eq!(
            jar.header_value_for("app.example").as_deref(),
            Some("sid=secret; theme=dark")
        );
    }

    #[test]
    fn block_classifier_covers_all_variants() {
        assert_eq!(classify_block(429, &[], b""), BlockKind::RateLimited);
        assert!(BlockKind::RateLimited.should_rotate_persona());
        assert!(BlockKind::RateLimited.should_retry());

        assert_eq!(classify_block(401, &[], b""), BlockKind::AuthOrPaywall);
        assert!(!BlockKind::AuthOrPaywall.should_rotate_persona());
        assert_eq!(
            classify_block(403, &[], b"Please subscribe to read this article"),
            BlockKind::AuthOrPaywall
        );

        assert_eq!(
            classify_block(403, &[], b"<title>Just a moment...</title>"),
            BlockKind::WafChallenge
        );
        assert_eq!(
            classify_block(
                200,
                &[("cf-mitigated".to_string(), "challenge".to_string())],
                b""
            ),
            BlockKind::WafChallenge
        );

        assert_eq!(classify_block(525, &[], b""), BlockKind::TlsMismatch);
        assert_eq!(
            classify_transport_error(&BeastError::Transport("TLS handshake failed".to_string())),
            BlockKind::TlsMismatch
        );

        assert_eq!(classify_block(451, &[], b""), BlockKind::GeoUnavailable);
        assert_eq!(
            classify_block(403, &[], b"This content is not available in your country."),
            BlockKind::GeoUnavailable
        );

        assert_eq!(classify_block(503, &[], b""), BlockKind::Transient);
        assert_eq!(
            classify_transport_error(&BeastError::Timeout),
            BlockKind::Transient
        );

        assert_eq!(
            classify_block(200, &[], b"<p>Hello world</p>"),
            BlockKind::None
        );
        assert!(!BlockKind::None.is_blocked());
    }

    #[test]
    fn wayback_cdx_helpers_build_and_parse_snapshots() {
        let cdx = wayback_cdx_url("https://example.com/post?a=1").unwrap();
        assert!(cdx.starts_with("https://web.archive.org/cdx/search/cdx?"));
        assert!(cdx.contains("filter=statuscode%3A200"));
        assert!(cdx.contains("limit=1"));
        assert!(wayback_cdx_url("file:///etc/passwd").is_none());

        let json =
            br#"[["timestamp","original"],["20261105143022","https://example.com/post?a=1"]]"#;
        let (ts, orig) = parse_wayback_cdx_latest(json).unwrap();
        assert_eq!(ts, "20261105143022");
        assert_eq!(orig, "https://example.com/post?a=1");
        assert_eq!(
            format_snapshot_label(&ts).as_deref(),
            Some("[cached snapshot: 2026-11-05]")
        );
        assert_eq!(
            wayback_snapshot_url(&ts, &orig).as_deref(),
            Some("https://web.archive.org/web/20261105143022id_/https://example.com/post?a=1")
        );
        assert!(format_snapshot_label("bad").is_none());
        assert!(wayback_snapshot_url("not-a-ts", &orig).is_none());
    }

    #[test]
    fn retry_after_jitter_and_aimd_pacer_behave_predictably() {
        assert_eq!(parse_retry_after("12"), Some(Duration::from_secs(12)));
        assert_eq!(parse_retry_after(" 0 "), Some(Duration::ZERO));
        assert_eq!(
            parse_retry_after("99999"),
            Some(Duration::from_secs(MAX_RETRY_AFTER_SECS))
        );
        assert_eq!(parse_retry_after("-5"), None);
        assert_eq!(parse_retry_after("invalid"), None);

        // HTTP-date formats: IMF-fixdate, RFC 850, asctime, past date, cap, invalid calendar date.
        let imf_epoch = 1_445_412_480u64; // Wed, 21 Oct 2015 07:28:00 GMT
        assert_eq!(
            parse_retry_after_at("Wed, 21 Oct 2015 07:28:00 GMT", imf_epoch - 120),
            Some(Duration::from_secs(120))
        );
        assert_eq!(
            parse_retry_after_at("Wed, 21 Oct 2015 07:28:00 GMT", imf_epoch + 60),
            Some(Duration::ZERO)
        );
        assert_eq!(
            parse_retry_after_at("Wed, 21 Oct 2015 07:28:00 GMT", imf_epoch - 99_999),
            Some(Duration::from_secs(MAX_RETRY_AFTER_SECS))
        );
        let rfc850_epoch = 784_111_777u64; // Sun, 06 Nov 1994 08:49:37 GMT
        assert_eq!(
            parse_retry_after_at("Sunday, 06-Nov-94 08:49:37 GMT", rfc850_epoch - 45),
            Some(Duration::from_secs(45))
        );
        assert_eq!(
            parse_retry_after_at("Sun Nov  6 08:49:37 1994", rfc850_epoch - 30),
            Some(Duration::from_secs(30))
        );
        let leap_epoch = 1_709_208_000u64; // Thu, 29 Feb 2024 12:00:00 GMT
        assert_eq!(
            parse_retry_after_at("Thu, 29 Feb 2024 12:00:00 GMT", leap_epoch - 15),
            Some(Duration::from_secs(15))
        );
        assert_eq!(
            parse_retry_after_at("Sun, 31 Feb 2026 00:00:00 GMT", leap_epoch),
            None
        );
        assert_eq!(
            parse_retry_after_at("Sat, 29 Feb 2025 12:00:00 GMT", leap_epoch),
            None
        );
        // Past date through live parse_retry_after() yields Some(0).
        assert_eq!(
            parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT"),
            Some(Duration::ZERO)
        );

        let headers = vec![("Retry-After".to_string(), "5".to_string())];
        assert_eq!(
            parse_retry_after_header(&headers),
            Some(Duration::from_secs(5))
        );
        // Case-insensitive Retry-After lookup and 429/503 rate-limit classification.
        let ci_headers = vec![("retry-after".to_string(), "17".to_string())];
        assert_eq!(
            parse_retry_after_header(&ci_headers),
            Some(Duration::from_secs(17))
        );
        assert_eq!(
            classify_block(429, &ci_headers, b"Too Many Requests"),
            BlockKind::RateLimited
        );
        assert_eq!(
            classify_block(503, &ci_headers, b"rate limit exceeded"),
            BlockKind::RateLimited
        );

        let jittered =
            backoff_with_jitter(Duration::from_millis(1000), 1, Duration::from_secs(10), 42);
        assert!(jittered >= Duration::from_millis(1500));
        assert!(jittered <= Duration::from_millis(2500));

        let pacer = AimdPacer::new(
            Duration::from_millis(200),
            Duration::from_millis(50),
            Duration::from_secs(5),
        );
        assert_eq!(
            pacer.current_delay("example.com"),
            Duration::from_millis(200)
        );
        let d1 = pacer.on_throttle("example.com", None);
        assert_eq!(d1, Duration::from_millis(400));
        let d2 = pacer.on_throttle("example.com", Some(Duration::from_secs(3)));
        assert_eq!(d2, Duration::from_secs(3));
        pacer.on_success("example.com");
        assert_eq!(
            pacer.current_delay("example.com"),
            Duration::from_millis(2950)
        );
    }

    #[test]
    fn transient_retry_and_alternate_profile_helpers_are_conservative() {
        assert!(is_transient_retryable_status(500));
        assert!(is_transient_retryable_status(502));
        assert!(is_transient_retryable_status(503));
        assert!(is_transient_retryable_status(504));
        assert!(!is_transient_retryable_status(401));
        assert!(!is_transient_retryable_status(403));
        assert!(!is_transient_retryable_status(404));

        assert_eq!(
            alternate_impersonate_profiles(ImpersonateProfile::Chrome),
            &[ImpersonateProfile::Firefox, ImpersonateProfile::Safari]
        );
        assert_eq!(
            alternate_impersonate_profiles(ImpersonateProfile::Edge),
            &[ImpersonateProfile::Firefox, ImpersonateProfile::Safari]
        );
        assert_eq!(
            alternate_impersonate_profiles(ImpersonateProfile::Safari),
            &[ImpersonateProfile::Chrome, ImpersonateProfile::Firefox]
        );
        assert_eq!(
            alternate_impersonate_profiles(ImpersonateProfile::Firefox),
            &[ImpersonateProfile::Chrome, ImpersonateProfile::Safari]
        );
        assert_eq!(
            alternate_impersonate_profiles(ImpersonateProfile::Random),
            &[ImpersonateProfile::Chrome, ImpersonateProfile::Firefox]
        );
        assert!(alternate_impersonate_profiles(ImpersonateProfile::None).is_empty());

        for profile in [
            ImpersonateProfile::Chrome,
            ImpersonateProfile::Edge,
            ImpersonateProfile::Firefox,
            ImpersonateProfile::Safari,
            ImpersonateProfile::Random,
        ] {
            let alts = alternate_impersonate_profiles(profile);
            assert_eq!(alts.len(), 2);
            assert!(!alts.contains(&profile));
            assert_ne!(alts[0], alts[1]);
        }

        // Never rotate on 401/402 auth/paywall or 451 geo blocks.
        assert!(!should_try_alternate_profile(&BeastError::Blocked {
            status: Some(401),
            reason: "HTTP 401".to_string(),
        }));
        assert!(!should_try_alternate_profile(&BeastError::Blocked {
            status: Some(402),
            reason: "HTTP 402".to_string(),
        }));
        assert!(!should_try_alternate_profile(&BeastError::Blocked {
            status: Some(451),
            reason: "HTTP 451".to_string(),
        }));

        // Rotate on 403/429/525.
        assert!(should_try_alternate_profile(&BeastError::Blocked {
            status: Some(403),
            reason: "HTTP 403".to_string(),
        }));
        assert!(should_try_alternate_profile(&BeastError::Blocked {
            status: Some(429),
            reason: "HTTP 429".to_string(),
        }));
        assert!(should_try_alternate_profile(&BeastError::HttpStatus(525)));
    }

    #[test]
    fn strip_profile_bound_headers_clears_ua_and_client_hints_only() {
        let mut headers = vec![
            (
                "User-Agent".to_string(),
                "Mozilla/5.0 Chrome/149.0.0.0".to_string(),
            ),
            (
                "sec-ch-ua".to_string(),
                "\"Chromium\";v=\"149\"".to_string(),
            ),
            ("Sec-CH-UA-Mobile".to_string(), "?0".to_string()),
            ("SEC-CH-UA-PLATFORM".to_string(), "\"Windows\"".to_string()),
            ("sec-ch-ua-full-version-list".to_string(), "149".to_string()),
            ("Accept-Language".to_string(), "en-US,en;q=0.9".to_string()),
            ("Referer".to_string(), "https://example.com/".to_string()),
        ];

        strip_profile_bound_headers(&mut headers);

        assert_eq!(headers.len(), 2);
        assert_eq!(headers[0].0, "Accept-Language");
        assert_eq!(headers[1].0, "Referer");
    }
}

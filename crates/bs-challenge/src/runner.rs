//! Challenge runner, same-origin enforcement, form normalization, and replay loop.
//!
//! Implements [`bs_core::ChallengeSolver`] on [`QuickJsChallengeSolver`] and
//! provides [`replay_challenge_rounds`] over `&dyn Fetcher` with [`ROUNDS`] = 2
//! for bounded multi-round challenge execution.

use async_trait::async_trait;
use bs_core::error::Result;
use bs_core::traits::{
    ChallengeOutcome, ChallengeRequest, ChallengeSolver, FetchRequest, FetchResponse, Fetcher,
    HttpMethod,
};
use url::{Url, form_urlencoded};

use crate::dom::has_visible_text;
use crate::sandbox::QuickJsChallengeSolver;

/// Maximum challenge-solve replay rounds per fetch.
pub const ROUNDS: usize = 2;

const MAX_REPLAY_COOKIES: usize = 256;
const MAX_REPLAY_COOKIE_BYTES: usize = 4096;

#[async_trait]
impl ChallengeSolver for QuickJsChallengeSolver {
    async fn solve(&self, request: ChallengeRequest) -> Result<Option<ChallengeOutcome>> {
        if let Some(fast) = crate::pow_challenge::solve_pow_fast_path(&request) {
            return Ok(Some(fast));
        }

        let Some(raw) = self.run_sandbox(&request).await? else {
            return Ok(None);
        };

        let Some(resolved_url) = resolve_same_origin(&request.url, &raw.url) else {
            return Ok(None);
        };

        let method = parse_http_method(&raw.method);
        let (content_type, body) = if matches!(method, HttpMethod::Get | HttpMethod::Head) {
            (None, None)
        } else {
            normalize_multipart_form_data(raw.content_type.as_deref(), raw.body.as_deref())
        };

        Ok(Some(ChallengeOutcome {
            method,
            url: resolved_url,
            body,
            content_type,
            cookie: raw.cookie.filter(|c| !c.trim().is_empty()),
        }))
    }
}

/// Resolves `target_url` against `base_url` and enforces HTTP(S) same-origin.
///
/// Returns `None` if either URL is invalid, non-HTTP(S), or crosses scheme/host/port.
///
/// ```
/// use bs_challenge::runner::resolve_same_origin;
///
/// assert_eq!(
///     resolve_same_origin("https://site.test/check", "/next?ok=1").as_deref(),
///     Some("https://site.test/next?ok=1")
/// );
/// assert_eq!(
///     resolve_same_origin("https://site.test/check", "https://evil.example/steal"),
///     None
/// );
/// ```
#[must_use]
pub fn resolve_same_origin(base_url: &str, target_url: &str) -> Option<String> {
    let base = Url::parse(base_url).ok()?;
    let target = base.join(target_url).ok()?;
    if !matches!(target.scheme(), "http" | "https") {
        return None;
    }
    if target.origin() != base.origin() {
        return None;
    }
    Some(target.to_string())
}

/// Normalizes text-only `multipart/form-data` payloads to `application/x-www-form-urlencoded`.
///
/// Browsers serialize plain-text form submissions as `application/x-www-form-urlencoded`,
/// which bot challenges expect.
///
/// ```
/// use bs_challenge::runner::normalize_multipart_form_data;
///
/// let ct = "multipart/form-data; boundary=----b1";
/// let body = "------b1\r\nContent-Disposition: form-data; name=\"solution\"\r\n\r\nabab\r\n------b1--\r\n";
/// let (out_ct, out_body) = normalize_multipart_form_data(Some(ct), Some(body));
/// assert_eq!(out_ct.as_deref(), Some("application/x-www-form-urlencoded"));
/// assert_eq!(out_body.as_deref(), Some("solution=abab"));
/// ```
#[must_use]
pub fn normalize_multipart_form_data(
    content_type: Option<&str>,
    body: Option<&str>,
) -> (Option<String>, Option<String>) {
    let (Some(ct), Some(raw_body)) = (content_type, body) else {
        return (content_type.map(str::to_string), body.map(str::to_string));
    };
    if !ct.to_ascii_lowercase().starts_with("multipart/form-data") {
        return (Some(ct.to_string()), Some(raw_body.to_string()));
    }
    let Some(boundary) = extract_multipart_boundary(ct) else {
        return (Some(ct.to_string()), Some(raw_body.to_string()));
    };
    let Some(fields) = parse_multipart_text_fields(raw_body, &boundary) else {
        return (Some(ct.to_string()), Some(raw_body.to_string()));
    };
    if fields.is_empty() {
        return (Some(ct.to_string()), Some(raw_body.to_string()));
    }
    let mut serializer = form_urlencoded::Serializer::new(String::new());
    for (k, v) in fields {
        serializer.append_pair(&k, &v);
    }
    (
        Some("application/x-www-form-urlencoded".to_string()),
        Some(serializer.finish()),
    )
}

/// Parses a `document.cookie`-style string into `(name, value)` pairs.
///
/// ```
/// use bs_challenge::runner::parse_cookie_header;
///
/// assert_eq!(
///     parse_cookie_header("passed=1; token=abc=def"),
///     vec![
///         ("passed".to_string(), "1".to_string()),
///         ("token".to_string(), "abc=def".to_string()),
///     ]
/// );
/// ```
#[must_use]
pub fn parse_cookie_header(cookie_str: &str) -> Vec<(String, String)> {
    cookie_str
        .split(';')
        .filter_map(|pair| {
            let trimmed = pair.trim();
            let (name, value) = trimmed.split_once('=')?;
            let name = name.trim();
            if name.is_empty() {
                None
            } else {
                Some((name.to_string(), value.trim().to_string()))
            }
        })
        .collect()
}

/// Fetches a page via `fetcher` and replays up to [`ROUNDS`] JS bot-challenge rounds.
///
/// If an HTML page contains `<script>` tags and no visible text, runs `solver`
/// offline and follows the triggered same-origin navigation (carrying `document.cookie`
/// and response `Set-Cookie` entries) up to [`ROUNDS`] times, preserving the
/// original requested URL.
pub async fn replay_challenge_rounds(
    fetcher: &dyn Fetcher,
    solver: &dyn ChallengeSolver,
    initial_request: FetchRequest,
) -> Result<FetchResponse> {
    let mut request = initial_request;
    let mut cookie_jar = request.cookies.clone();
    let mut shown_url: Option<String> = None;

    for round in 0..=ROUNDS {
        let mut response = fetcher.fetch(request.clone()).await?;
        merge_set_cookie_headers(&response.headers, &mut cookie_jar);

        let is_html = matches!(
            response.content_type.as_str(),
            "text/html" | "application/xhtml+xml"
        );
        if !is_html || response.body.is_empty() {
            if let Some(original) = shown_url {
                response.url = original;
            }
            return Ok(response);
        }

        let html = String::from_utf8_lossy(&response.body);
        let has_text = match response.text.as_deref() {
            Some(t) => !t.trim().is_empty(),
            None => has_visible_text(&html),
        };
        let scripted = bs_core::fallback::contains_script_tag(&response.body);

        if has_text || round == ROUNDS || !scripted || !request.solve_challenges {
            if let Some(original) = shown_url {
                response.url = original;
            }
            return Ok(response);
        }

        let challenge_req = ChallengeRequest::new(response.url.clone(), html.into_owned());
        let outcome = match solver.solve(challenge_req).await {
            Ok(Some(step)) => step,
            Ok(None) | Err(_) => {
                if let Some(original) = shown_url {
                    response.url = original;
                }
                return Ok(response);
            }
        };

        if let Some(ref cookie_str) = outcome.cookie {
            merge_cookie_pairs(&parse_cookie_header(cookie_str), &mut cookie_jar);
        }

        shown_url.get_or_insert_with(|| response.url.clone());

        request.url = outcome.url;
        request.method = outcome.method;
        request.body = outcome.body.map(String::into_bytes);
        request.content_type = outcome.content_type;
        request.cookies = cookie_jar.clone();
    }

    Err(bs_core::error::BeastError::ChallengeFailed(
        "challenge replay exhausted".to_string(),
    ))
}

fn parse_http_method(raw: &str) -> HttpMethod {
    match raw.trim().to_ascii_uppercase().as_str() {
        "POST" => HttpMethod::Post,
        "PUT" => HttpMethod::Put,
        "DELETE" => HttpMethod::Delete,
        "HEAD" => HttpMethod::Head,
        _ => HttpMethod::Get,
    }
}

fn extract_multipart_boundary(content_type: &str) -> Option<String> {
    for param in content_type.split(';').skip(1) {
        let trimmed = param.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim().eq_ignore_ascii_case("boundary")
        {
            let b = v.trim().trim_matches('"');
            if !b.is_empty() {
                return Some(b.to_string());
            }
        }
    }
    None
}

fn parse_multipart_text_fields(body: &str, boundary: &str) -> Option<Vec<(String, String)>> {
    let delimiter = format!("--{boundary}");
    let mut fields = Vec::new();
    for segment in body.split(&delimiter).skip(1) {
        let segment = segment
            .strip_prefix("\r\n")
            .or_else(|| segment.strip_prefix('\n'))
            .unwrap_or(segment);
        if segment.starts_with("--") || segment.trim().is_empty() {
            continue;
        }
        let (headers, value) = segment
            .split_once("\r\n\r\n")
            .or_else(|| segment.split_once("\n\n"))?;
        let value = value
            .strip_suffix("\r\n")
            .or_else(|| value.strip_suffix('\n'))
            .unwrap_or(value);

        let disposition = headers.lines().find(|line| {
            line.to_ascii_lowercase()
                .starts_with("content-disposition:")
        })?;
        if disposition.to_ascii_lowercase().contains("filename=") {
            return None;
        }
        let name = extract_disposition_name(disposition)?;
        fields.push((name, value.to_string()));
    }
    Some(fields)
}

fn extract_disposition_name(disposition: &str) -> Option<String> {
    for part in disposition.split(';').skip(1) {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim().eq_ignore_ascii_case("name")
        {
            return Some(v.trim().trim_matches('"').to_string());
        }
    }
    None
}

fn merge_set_cookie_headers(headers: &[(String, String)], jar: &mut Vec<(String, String)>) {
    let mut pairs = Vec::new();
    for (name, val) in headers {
        if name.eq_ignore_ascii_case("set-cookie")
            && let Some(first) = val.split(';').next()
            && let Some((k, v)) = first.split_once('=')
        {
            let key = k.trim();
            if !key.is_empty() {
                pairs.push((key.to_string(), v.trim().to_string()));
            }
        }
    }
    merge_cookie_pairs(&pairs, jar);
}

fn merge_cookie_pairs(pairs: &[(String, String)], jar: &mut Vec<(String, String)>) {
    for (k, v) in pairs {
        if k.is_empty() || k.len() > MAX_REPLAY_COOKIE_BYTES || v.len() > MAX_REPLAY_COOKIE_BYTES {
            continue;
        }
        if let Some(existing) = jar.iter_mut().find(|(ek, _)| ek == k) {
            existing.1 = v.clone();
        } else if jar.len() < MAX_REPLAY_COOKIES {
            jar.push((k.clone(), v.clone()));
        }
    }
}

#![forbid(unsafe_code)]
//! Unified BYO custom source execution, auth resolution, and auto-detect response dispatcher.
//!
//! Reuses existing workspace parsers with zero new dependencies:
//! - `bs_extract::selector::eval_jq` (sandboxed `jaq-core` AST allowlist) + JSON fallback mapper
//! - `bs_social::parse_feed_xml` (`feed-rs` RSS 2.0 / Atom 1.0 / JSON Feed)
//! - `bs_extract::selector::Selector` & `bs_extract::BeastExtractor` (HTML CSS / Markdown)
//! - `bs_core::auth` (`SecretString`, `KeyringBackend`, `load_secret_for_id`)
//! - `bs_core::ssrf` (`validate_public_http_url`, `redact_url_with_params`)

use std::path::Path;

use bs_core::auth::{KeyringBackend, SecretString, load_secret_for_id};
use bs_core::error::{BeastError, Result};
use bs_core::overlay::{
    CustomSourceAuthMode, CustomSourceFormat, CustomSourceMethod, CustomSourceSpec,
    custom_source_cache_fingerprint, render_json_body_template, url_encode_component,
    validate_custom_source_spec,
};
use bs_core::ssrf::{redact_url_with_params, validate_public_http_url};
use bs_core::traits::{
    ExtractFormat, ExtractOptions, Extractor, FetchRequest, Fetcher, HttpMethod,
};
use bs_extract::BeastExtractor;
use bs_extract::selector::{JqLimits, Selector, eval_jq, validate_jq_filter};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Normalized item returned by a BYO custom source parser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomSourceItem {
    /// Item title (`title` / `name` / `headline`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Item link (`url` / `link` / `href`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Publication timestamp (`published` / `date` / `created_at` / `published_at` / `pubDate`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    /// Summary/body excerpt (`summary` / `description` / `body` / `snippet`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

/// Structured result produced by executing a [`CustomSourceSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomSourceResult {
    /// Custom source identifier.
    pub source_id: String,
    /// Redacted target URL (secret query params masked).
    pub url: String,
    /// Effective format chosen after auto-detection.
    pub detected_format: String,
    /// HTTP status code returned by origin.
    pub status: u16,
    /// Elapsed wall-clock time in milliseconds.
    pub elapsed_ms: u64,
    /// Non-secret cache fingerprint (`auth` mode + credential hash + format + filter).
    pub cache_fingerprint: String,
    /// Normalized items extracted from JSON / RSS / Atom / HTML.
    pub items: Vec<CustomSourceItem>,
    /// Optional extracted Markdown / plain text payload (HTML/Text responses).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Resolves the credential secret for `spec` from `auth_ref` (via `bs_core::auth`) or
/// `api_key_env` (via `env_lookup`). Never logs or exposes the raw secret.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if `auth_ref` fails to load or the keyring is unavailable.
pub fn resolve_custom_source_credential<F>(
    spec: &CustomSourceSpec,
    auth_dir: &Path,
    keyring: &dyn KeyringBackend,
    env_lookup: F,
) -> Result<Option<SecretString>>
where
    F: Fn(&str) -> Option<String>,
{
    if spec.auth == CustomSourceAuthMode::None {
        return Ok(None);
    }
    if let Some(auth_ref) = spec
        .auth_ref
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        match load_secret_for_id(auth_dir, auth_ref, keyring) {
            Ok(Some(secret)) => return Ok(Some(secret)),
            Ok(None) => {}
            Err(err) => {
                return Err(BeastError::Config(format!(
                    "failed to resolve auth_ref '{auth_ref}' for source '{}': {err}",
                    spec.id
                )));
            }
        }
    }
    if let Some(env_name) = spec
        .api_key_env
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && let Some(val) = env_lookup(env_name)
        && !val.trim().is_empty()
    {
        return Ok(Some(SecretString::new(val)));
    }
    Ok(None)
}

/// Encodes `input` using RFC 4648 standard Base64 (pure Rust, zero extra dependencies).
#[must_use]
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Applies resolved `secret` to `url` or `headers` according to `spec.auth`.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if required `header_name`/`param_name` is missing or the
/// secret is not valid UTF-8.
pub fn apply_custom_source_auth(
    spec: &CustomSourceSpec,
    secret: &SecretString,
    url: &mut String,
    headers: &mut Vec<(String, String)>,
) -> Result<()> {
    let raw = secret
        .expose_secret()
        .map_err(|_| BeastError::Config("custom source secret must be valid UTF-8".to_string()))?;
    match spec.auth {
        CustomSourceAuthMode::None => {}
        CustomSourceAuthMode::Bearer => {
            headers.retain(|(k, _)| !k.eq_ignore_ascii_case("authorization"));
            headers.push(("Authorization".to_string(), format!("Bearer {raw}")));
        }
        CustomSourceAuthMode::Basic => {
            headers.retain(|(k, _)| !k.eq_ignore_ascii_case("authorization"));
            let encoded = encode_base64(raw.as_bytes());
            headers.push(("Authorization".to_string(), format!("Basic {encoded}")));
        }
        CustomSourceAuthMode::Header => {
            let name = spec
                .header_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    BeastError::Config(format!(
                        "source '{}': auth='header' requires header_name",
                        spec.id
                    ))
                })?;
            headers.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
            headers.push((name.to_string(), raw.to_string()));
        }
        CustomSourceAuthMode::Cookie => {
            headers.retain(|(k, _)| !k.eq_ignore_ascii_case("cookie"));
            headers.push(("Cookie".to_string(), raw.to_string()));
        }
        CustomSourceAuthMode::ApiKeyPath => {
            let encoded = url_encode_component(raw);
            if url.contains("{api_key}") {
                *url = url.replace("{api_key}", &encoded);
            } else {
                return Err(BeastError::Config(format!(
                    "source '{}': auth='api_key_path' requires '{{api_key}}' placeholder in url/query_url",
                    spec.id
                )));
            }
        }
        CustomSourceAuthMode::ApiKeyBody => {
            // Applied directly to the POST JSON body in `execute_custom_source`.
        }
        CustomSourceAuthMode::QueryParam => {
            let param = spec
                .param_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    BeastError::Config(format!(
                        "source '{}': auth='query_param' requires param_name",
                        spec.id
                    ))
                })?;
            let pair = format!(
                "{}={}",
                url_encode_component(param),
                url_encode_component(raw)
            );
            let (base, fragment) = match url.split_once('#') {
                Some((b, f)) => (b.to_string(), Some(f.to_string())),
                None => (url.clone(), None),
            };
            let sep = if base.contains('?') { '&' } else { '?' };
            url.clear();
            url.push_str(&base);
            url.push(sep);
            url.push_str(&pair);
            if let Some(frag) = fragment {
                url.push('#');
                url.push_str(&frag);
            }
        }
    }
    Ok(())
}

/// Detects the effective response format from explicit `spec_format`, MIME `content_type`,
/// and leading payload bytes.
#[must_use]
pub fn detect_response_format(
    spec_format: CustomSourceFormat,
    content_type: &str,
    body: &[u8],
) -> CustomSourceFormat {
    if spec_format != CustomSourceFormat::Auto {
        return spec_format;
    }
    let ct = content_type.trim().to_ascii_lowercase();
    if ct.contains("application/json") || ct.contains("+json") {
        return CustomSourceFormat::Json;
    }
    if ct.contains("application/atom+xml") {
        return CustomSourceFormat::Atom;
    }
    if ct.contains("application/rss+xml") {
        return CustomSourceFormat::Rss;
    }
    if ct.contains("text/html") || ct.contains("application/xhtml+xml") {
        return CustomSourceFormat::Html;
    }
    if ct.contains("text/plain") || ct.contains("text/markdown") {
        return CustomSourceFormat::Text;
    }

    let trimmed = body.trim_ascii_start();
    if trimmed.starts_with(b"{") || trimmed.starts_with(b"[") {
        return CustomSourceFormat::Json;
    }
    if let Ok(head) = std::str::from_utf8(&trimmed[..trimmed.len().min(512)]) {
        let lower = head.to_ascii_lowercase();
        if lower.contains("<feed") {
            return CustomSourceFormat::Atom;
        }
        if lower.contains("<rss") || (lower.starts_with("<?xml") && lower.contains("<channel")) {
            return CustomSourceFormat::Rss;
        }
        if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
            return CustomSourceFormat::Html;
        }
    }
    CustomSourceFormat::Text
}

fn first_string_field(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for &key in keys {
        if let Some(val) = obj.get(key) {
            if let Some(s) = val.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            } else if val.is_number() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn map_json_value_to_item(val: &Value) -> Option<CustomSourceItem> {
    let obj = val.as_object()?;
    let item = CustomSourceItem {
        title: first_string_field(obj, &["title", "name", "headline"]),
        url: first_string_field(obj, &["url", "link", "href"]),
        published: first_string_field(
            obj,
            &["published", "date", "created_at", "published_at", "pubDate"],
        ),
        summary: first_string_field(obj, &["summary", "description", "body", "snippet"]),
    };
    if item.title.is_none()
        && item.url.is_none()
        && item.published.is_none()
        && item.summary.is_none()
    {
        return None;
    }
    Some(item)
}

fn extract_json_items(values: &[Value], limit: usize) -> Vec<CustomSourceItem> {
    let mut items = Vec::new();
    for val in values {
        if items.len() >= limit {
            break;
        }
        match val {
            Value::Array(arr) => {
                for elem in arr {
                    if items.len() >= limit {
                        break;
                    }
                    if let Some(mapped) = map_json_value_to_item(elem) {
                        items.push(mapped);
                    }
                }
            }
            Value::Object(obj) => {
                if let Some(mapped) = map_json_value_to_item(val) {
                    items.push(mapped);
                    continue;
                }
                for container_key in ["items", "results", "data", "entries", "articles", "hits"] {
                    if let Some(Value::Array(arr)) = obj.get(container_key) {
                        for elem in arr {
                            if items.len() >= limit {
                                break;
                            }
                            if let Some(mapped) = map_json_value_to_item(elem) {
                                items.push(mapped);
                            }
                        }
                        if !items.is_empty() {
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    items
}

/// Parses a custom source response body using the unified auto-detect dispatcher.
///
/// # Errors
///
/// Returns [`BeastError::ExtractionFailed`] if JSON/jq evaluation or selector compilation fails.
pub fn parse_custom_source_response(
    body: &[u8],
    content_type: &str,
    url: &str,
    spec: &CustomSourceSpec,
    limit: usize,
) -> Result<(CustomSourceFormat, Vec<CustomSourceItem>, Option<String>)> {
    let effective = detect_response_format(spec.format, content_type, body);
    let cap = limit.clamp(1, 100);
    let utf8 = String::from_utf8_lossy(body);

    match effective {
        CustomSourceFormat::Json => {
            let values: Vec<Value> =
                if let Some(filter) = spec.jq.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    eval_jq(&utf8, filter, &JqLimits::default())?
                } else {
                    let parsed: Value = serde_json::from_str(&utf8).map_err(|e| {
                        BeastError::ExtractionFailed(format!("invalid JSON response: {e}"))
                    })?;
                    vec![parsed]
                };
            let items = extract_json_items(&values, cap);
            let text = items.is_empty().then(|| {
                serde_json::to_string_pretty(&values).unwrap_or_else(|_| utf8.into_owned())
            });
            Ok((CustomSourceFormat::Json, items, text))
        }
        CustomSourceFormat::Rss | CustomSourceFormat::Atom => {
            let feed_items = bs_social::parse_feed_xml(&utf8, &spec.id);
            let items: Vec<CustomSourceItem> = feed_items
                .into_iter()
                .take(cap)
                .map(|e| CustomSourceItem {
                    title: (!e.title.is_empty()).then_some(e.title),
                    url: (!e.url.is_empty()).then_some(e.url),
                    published: e.published_at,
                    summary: e.summary,
                })
                .collect();
            Ok((effective, items, None))
        }
        CustomSourceFormat::Html => {
            if let Some(css) = spec
                .css_selector
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let sel = Selector::parse_bytes(body, url, None);
                let matched = sel.css(css)?;
                let items: Vec<CustomSourceItem> = matched
                    .into_iter()
                    .take(cap)
                    .map(|el| {
                        let txt = el.text();
                        let href = el.attr("href").map(str::to_string);
                        CustomSourceItem {
                            title: (!txt.trim().is_empty()).then(|| txt.trim().to_string()),
                            url: href,
                            published: None,
                            summary: None,
                        }
                    })
                    .collect();
                Ok((CustomSourceFormat::Html, items, None))
            } else {
                let mut opts = ExtractOptions::markdown(url);
                opts.format = ExtractFormat::Markdown;
                let page = BeastExtractor::new().extract(body, &opts)?;
                Ok((CustomSourceFormat::Html, Vec::new(), Some(page.text)))
            }
        }
        CustomSourceFormat::Text | CustomSourceFormat::Auto => Ok((
            CustomSourceFormat::Text,
            Vec::new(),
            Some(utf8.into_owned()),
        )),
    }
}

/// Validates a [`CustomSourceSpec`] including its optional `jq` filter AST allowlist.
///
/// # Errors
///
/// Returns collected validation errors if identifier, URL, headers, auth, or `jq` are invalid.
pub fn validate_custom_source_full(
    spec: &CustomSourceSpec,
) -> std::result::Result<(), Vec<String>> {
    let mut errors = match validate_custom_source_spec(spec) {
        Ok(()) => Vec::new(),
        Err(errs) => errs,
    };
    if let Some(jq) = spec.jq.as_deref().map(str::trim).filter(|s| !s.is_empty())
        && let Err(err) = validate_jq_filter(jq, &JqLimits::default())
    {
        errors.push(format!("invalid jq filter: {err}"));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Executes a validated [`CustomSourceSpec`] via an SSRF-safe [`Fetcher`] and returns a
/// structured, secret-redacted [`CustomSourceResult`].
///
/// # Errors
///
/// Returns [`BeastError`] on validation failure, SSRF rejection, auth resolution failure,
/// transport error, or response extraction error.
pub async fn execute_custom_source(
    spec: &CustomSourceSpec,
    query: &str,
    limit: usize,
    fetcher: &dyn Fetcher,
    auth_dir: &Path,
    keyring: &dyn KeyringBackend,
) -> Result<CustomSourceResult> {
    if let Err(errs) = validate_custom_source_full(spec) {
        return Err(BeastError::Config(format!(
            "invalid custom source '{}': {}",
            spec.id,
            errs.join("; ")
        )));
    }
    let cap = limit.clamp(1, 100);
    let mut target_url = spec.resolve_target_url(query, cap).ok_or_else(|| {
        BeastError::Config(format!(
            "custom source '{}' defines neither url nor query_url",
            spec.id
        ))
    })?;
    let _ = validate_public_http_url(&target_url)?;

    let mut headers: Vec<(String, String)> = spec
        .headers
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    let secret =
        resolve_custom_source_credential(spec, auth_dir, keyring, |name| std::env::var(name).ok())?;
    let cred_hash = if spec.auth != CustomSourceAuthMode::None {
        let Some(sec) = secret.as_ref() else {
            let mut sources_checked = Vec::new();
            if let Some(env_name) = spec
                .api_key_env
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                sources_checked.push(format!("env var '{env_name}'"));
            }
            if let Some(auth_ref) = spec
                .auth_ref
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                sources_checked.push(format!("auth_ref '{auth_ref}'"));
            }
            let detail = if sources_checked.is_empty() {
                "no auth_ref or api_key_env configured".to_string()
            } else {
                format!("missing or empty {}", sources_checked.join(" and "))
            };
            let env = bs_core::error_envelope::ErrorEnvelope::new(
                "MISSING_CREDENTIAL",
                format!(
                    "custom source '{}' requires auth='{}' ({detail})",
                    spec.id,
                    spec.auth.as_str()
                ),
                false,
                "Set the configured environment variable or store a credential with `bs auth set` before testing this source.",
            )
            .with_field("api_key_env")
            .with_exit_code(2);
            return Err(BeastError::Config(env.to_json_string()));
        };
        apply_custom_source_auth(spec, sec, &mut target_url, &mut headers)?;
        Some(bs_core::auth::account_hash(sec.as_bytes()))
    } else {
        None
    };

    let mut req = FetchRequest::get(target_url.clone());
    req.headers = headers;
    req.sensitive_headers = spec
        .sensitive_header_names()
        .into_iter()
        .map(str::to_string)
        .collect();
    req.sensitive_query_params = spec
        .sensitive_param_names()
        .into_iter()
        .map(str::to_string)
        .collect();
    req.method = match spec.method {
        CustomSourceMethod::Get => HttpMethod::Get,
        CustomSourceMethod::Post => HttpMethod::Post,
    };
    if req.method == HttpMethod::Post {
        let raw_body = spec
            .body_template
            .as_deref()
            .unwrap_or(r#"{"query":"{query}","limit":{limit}}"#);
        let mut rendered = render_json_body_template(raw_body, query, cap);
        if spec.auth == CustomSourceAuthMode::ApiKeyBody
            && let Some(ref sec) = secret
            && let Ok(raw_sec) = sec.expose_secret()
            && let Ok(mut json_val) = serde_json::from_str::<serde_json::Value>(&rendered)
            && let Some(obj) = json_val.as_object_mut()
        {
            let key_field = spec
                .param_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("api_key");
            obj.insert(
                key_field.to_string(),
                serde_json::Value::String(raw_sec.to_string()),
            );
            if let Ok(serialized) = serde_json::to_string(&json_val) {
                rendered = serialized;
            }
        }
        req.body = Some(rendered.into_bytes());
        req.content_type = Some(
            spec.content_type
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("application/json")
                .to_string(),
        );
    }

    let resp = fetcher.fetch(req).await?;
    let secret_params = spec.sensitive_param_names();
    let mut redacted_url = redact_url_with_params(&resp.url, &secret_params);
    if spec.auth == CustomSourceAuthMode::ApiKeyPath
        && let Some(ref sec) = secret
        && let Ok(raw_sec) = sec.expose_secret()
        && !raw_sec.is_empty()
    {
        let enc = url_encode_component(raw_sec);
        redacted_url = redacted_url
            .replace(&enc, "[REDACTED]")
            .replace(raw_sec, "[REDACTED]");
    }

    if matches!(resp.status, 401 | 403) {
        let env = bs_core::error_envelope::ErrorEnvelope::new(
            "AUTH_FAILED",
            format!(
                "custom source '{}' returned HTTP {} ({})",
                spec.id, resp.status, redacted_url
            ),
            false,
            format!(
                "Verify or update the credential with `bs auth set source:{}` and retry `bs source test {}`.",
                spec.id, spec.id
            ),
        )
        .with_exit_code(2);
        return Err(BeastError::Config(env.to_json_string()));
    }
    if resp.status == 429 {
        let retry_after = resp
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
            .map(|(_, v)| v.trim().to_string());
        let hint = match retry_after {
            Some(ra) if !ra.is_empty() && ra.chars().all(|c| c.is_ascii_digit()) => {
                format!("Wait {ra}s (Retry-After) before retrying.")
            }
            Some(ra) if !ra.is_empty() => format!("Retry after {ra} (Retry-After header)."),
            _ => "Rate limited by upstream API; wait and retry.".to_string(),
        };
        let env = bs_core::error_envelope::ErrorEnvelope::new(
            "RATE_LIMITED",
            format!(
                "custom source '{}' returned HTTP 429 ({})",
                spec.id, redacted_url
            ),
            true,
            hint,
        )
        .with_exit_code(3);
        return Err(BeastError::Config(env.to_json_string()));
    }
    if resp.status >= 500 {
        let env = bs_core::error_envelope::ErrorEnvelope::new(
            "UPSTREAM_ERROR",
            format!(
                "custom source '{}' returned HTTP {} ({})",
                spec.id, resp.status, redacted_url
            ),
            true,
            "Upstream API returned a server error; retry shortly.".to_string(),
        )
        .with_exit_code(4);
        return Err(BeastError::Config(env.to_json_string()));
    }
    if (400..500).contains(&resp.status) {
        let (code, hint) = match resp.status {
            404 => (
                "NOT_FOUND",
                "Check the endpoint URL, path parameters, and resource ID.",
            ),
            400 | 422 => (
                "BAD_REQUEST",
                "Check query parameters, HTTP method, and request body template.",
            ),
            _ => (
                "HTTP_ERROR",
                "Verify the endpoint URL, headers, and request parameters.",
            ),
        };
        let env = bs_core::error_envelope::ErrorEnvelope::new(
            code,
            format!(
                "custom source '{}' returned HTTP {} ({})",
                spec.id, resp.status, redacted_url
            ),
            false,
            hint.to_string(),
        )
        .with_exit_code(2);
        return Err(BeastError::Config(env.to_json_string()));
    }

    let (detected, items, text) =
        parse_custom_source_response(&resp.body, &resp.content_type, &redacted_url, spec, cap)?;
    let cache_fingerprint = custom_source_cache_fingerprint(spec, cred_hash.as_deref());

    Ok(CustomSourceResult {
        source_id: spec.id.clone(),
        url: redacted_url,
        detected_format: detected.as_str().to_string(),
        status: resp.status,
        elapsed_ms: resp.elapsed_ms,
        cache_fingerprint,
        items,
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_and_auth_application_work() {
        assert_eq!(encode_base64(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");

        let secret = SecretString::new("tok_123");
        let mut url = "https://api.example.com/v1?q=rust".to_string();
        let mut headers = Vec::new();
        let spec = CustomSourceSpec {
            id: "demo".to_string(),
            auth: CustomSourceAuthMode::QueryParam,
            param_name: Some("api_key".to_string()),
            ..CustomSourceSpec::default()
        };
        apply_custom_source_auth(&spec, &secret, &mut url, &mut headers).unwrap();
        assert_eq!(url, "https://api.example.com/v1?q=rust&api_key=tok_123");
    }

    #[test]
    fn auto_detect_and_json_jq_fallback_mapper() {
        let json_body = br#"{"results":[{"headline":"Rust 1.90","href":"https://rust-lang.org","created_at":"2026-01-01","snippet":"Fast"}]}"#;
        let spec = CustomSourceSpec {
            id: "demo-json".to_string(),
            format: CustomSourceFormat::Auto,
            jq: Some(".results[]".to_string()),
            ..CustomSourceSpec::default()
        };
        let (fmt, items, _) = parse_custom_source_response(
            json_body,
            "application/json",
            "https://example.com",
            &spec,
            10,
        )
        .unwrap();
        assert_eq!(fmt, CustomSourceFormat::Json);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title.as_deref(), Some("Rust 1.90"));
        assert_eq!(items[0].url.as_deref(), Some("https://rust-lang.org"));
        assert_eq!(items[0].published.as_deref(), Some("2026-01-01"));
        assert_eq!(items[0].summary.as_deref(), Some("Fast"));
    }

    #[test]
    fn auto_detect_rss_and_html_selector() {
        let rss = br#"<?xml version="1.0"?><rss version="2.0"><channel><title>T</title><item><title>Hello</title><link>https://example.com/1</link><description>World</description></item></channel></rss>"#;
        let spec_rss = CustomSourceSpec {
            id: "my-rss".to_string(),
            format: CustomSourceFormat::Auto,
            ..CustomSourceSpec::default()
        };
        let (fmt, items, _) = parse_custom_source_response(
            rss,
            "application/xml",
            "https://example.com/rss",
            &spec_rss,
            5,
        )
        .unwrap();
        assert_eq!(fmt, CustomSourceFormat::Rss);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title.as_deref(), Some("Hello"));

        let html = br#"<html><body><a class="post" href="https://example.com/p1">Post 1</a></body></html>"#;
        let spec_html = CustomSourceSpec {
            id: "my-html".to_string(),
            format: CustomSourceFormat::Auto,
            css_selector: Some("a.post".to_string()),
            ..CustomSourceSpec::default()
        };
        let (hfmt, hitems, _) =
            parse_custom_source_response(html, "text/html", "https://example.com", &spec_html, 5)
                .unwrap();
        assert_eq!(hfmt, CustomSourceFormat::Html);
        assert_eq!(hitems.len(), 1);
        assert_eq!(hitems[0].title.as_deref(), Some("Post 1"));
        assert_eq!(hitems[0].url.as_deref(), Some("https://example.com/p1"));
    }

    #[test]
    fn execute_custom_source_fails_closed_when_credential_missing() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct NoopKeyring;
        impl KeyringBackend for NoopKeyring {
            fn is_available(&self) -> bool {
                false
            }
            fn store_secret(
                &self,
                _service: &str,
                _account: &str,
                _secret: &SecretString,
            ) -> std::result::Result<(), bs_core::auth::AuthError> {
                Err(bs_core::auth::AuthError::KeyringUnavailable(
                    "unavailable in test".to_string(),
                ))
            }
            fn load_secret(
                &self,
                _service: &str,
                _account: &str,
            ) -> std::result::Result<Option<SecretString>, bs_core::auth::AuthError> {
                Ok(None)
            }
            fn delete_secret(
                &self,
                _service: &str,
                _account: &str,
            ) -> std::result::Result<bool, bs_core::auth::AuthError> {
                Ok(false)
            }
        }

        struct PanicFetcher(AtomicUsize);
        #[async_trait::async_trait]
        impl Fetcher for PanicFetcher {
            async fn fetch(&self, _req: FetchRequest) -> Result<bs_core::traits::FetchResponse> {
                self.0.fetch_add(1, Ordering::SeqCst);
                panic!("fetcher must not be called when required credential is missing");
            }
        }

        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async {
            let auth_dir =
                std::env::temp_dir().join(format!("bs_custom_src_auth_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&auth_dir);
            let spec = CustomSourceSpec {
                id: "qa-keyed".to_string(),
                query_url: Some("https://example.com/api?q={query}".to_string()),
                auth: CustomSourceAuthMode::Bearer,
                api_key_env: Some("BS_TEST_DEFINITELY_UNSET_TOKEN_12345".to_string()),
                format: CustomSourceFormat::Json,
                ..CustomSourceSpec::default()
            };
            let fetcher = PanicFetcher(AtomicUsize::new(0));
            let err = execute_custom_source(&spec, "rust", 5, &fetcher, &auth_dir, &NoopKeyring)
                .await
                .expect_err("must fail closed when auth credential is missing");
            assert_eq!(fetcher.0.load(Ordering::SeqCst), 0);
            let msg = err.to_string();
            assert!(
                msg.contains("MISSING_CREDENTIAL"),
                "expected MISSING_CREDENTIAL envelope, got: {msg}"
            );
            assert!(msg.contains("BS_TEST_DEFINITELY_UNSET_TOKEN_12345"));
        });
    }

    #[test]
    fn execute_custom_source_maps_http_error_statuses() {
        struct StatusFetcher {
            status: u16,
            retry_after: Option<&'static str>,
        }
        #[async_trait::async_trait]
        impl Fetcher for StatusFetcher {
            async fn fetch(&self, req: FetchRequest) -> Result<bs_core::traits::FetchResponse> {
                let mut headers = Vec::new();
                if let Some(ra) = self.retry_after {
                    headers.push(("Retry-After".to_string(), ra.to_string()));
                }
                Ok(bs_core::traits::FetchResponse {
                    url: req.url,
                    status: self.status,
                    content_type: "application/json".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers,
                    body: br#"{"error":"boom"}"#.as_slice().into(),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                })
            }
        }
        struct NoopKeyring;
        impl bs_core::auth::KeyringBackend for NoopKeyring {
            fn is_available(&self) -> bool {
                false
            }
            fn store_secret(
                &self,
                _service: &str,
                _account: &str,
                _secret: &SecretString,
            ) -> std::result::Result<(), bs_core::auth::AuthError> {
                Ok(())
            }
            fn load_secret(
                &self,
                _service: &str,
                _account: &str,
            ) -> std::result::Result<Option<SecretString>, bs_core::auth::AuthError> {
                Ok(None)
            }
            fn delete_secret(
                &self,
                _service: &str,
                _account: &str,
            ) -> std::result::Result<bool, bs_core::auth::AuthError> {
                Ok(false)
            }
        }

        let spec = CustomSourceSpec {
            id: "qa-status".to_string(),
            query_url: Some("https://example.com/api?q={query}".to_string()),
            auth: CustomSourceAuthMode::None,
            format: CustomSourceFormat::Json,
            ..CustomSourceSpec::default()
        };
        let auth_dir =
            std::env::temp_dir().join(format!("bs_custom_src_status_{}", std::process::id()));
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async {
            for (status, ra, expected_code) in [
                (401, None, "AUTH_FAILED"),
                (403, None, "AUTH_FAILED"),
                (404, None, "NOT_FOUND"),
                (422, None, "BAD_REQUEST"),
                (429, Some("30"), "RATE_LIMITED"),
                (500, None, "UPSTREAM_ERROR"),
            ] {
                let err = execute_custom_source(
                    &spec,
                    "rust",
                    5,
                    &StatusFetcher {
                        status,
                        retry_after: ra,
                    },
                    &auth_dir,
                    &NoopKeyring,
                )
                .await
                .expect_err("non-2xx must fail");
                assert!(
                    err.to_string().contains(expected_code),
                    "status {status}: expected {expected_code}, got {err}"
                );
            }
            let ra_date_err = execute_custom_source(
                &spec,
                "rust",
                5,
                &StatusFetcher {
                    status: 429,
                    retry_after: Some("Wed, 21 Oct 2026 07:28:00 GMT"),
                },
                &auth_dir,
                &NoopKeyring,
            )
            .await
            .expect_err("429 must fail");
            assert!(
                !ra_date_err.to_string().contains("GMTs"),
                "HTTP-date Retry-After must not append trailing s"
            );
        });
    }
}

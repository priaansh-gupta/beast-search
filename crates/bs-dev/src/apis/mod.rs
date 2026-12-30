//! Curated free and public API directory (`bs apis`).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::OnceLock;

use bs_core::{
    Result,
    overlay::{OverlayDiagnostic, OverlayEntry, load_overlay_dir, resolve_sources_dir},
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const APIS_JSON: &str = include_str!("../../data/apis.json");
const APIS_GURU_LIST_URL: &str = "https://api.apis.guru/v2/list.json";

static API_CATALOG: OnceLock<ApiCatalog> = OnceLock::new();

/// Embedded public API directory backing `bs apis`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiCatalog {
    /// Data version.
    pub version: String,
    /// Curated API entries.
    pub apis: Vec<ApiEntry>,
}

/// A single public or freemium API entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiEntry {
    /// Stable slug identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Domain category.
    #[serde(default)]
    pub category: String,
    /// Short description.
    #[serde(default)]
    pub description: String,
    /// Documentation or endpoint URL.
    pub url: String,
    /// Authentication requirement (`none`, `apiKey`, `OAuth`).
    #[serde(default)]
    pub auth: String,
    /// Whether HTTPS is supported.
    #[serde(default)]
    pub https: bool,
    /// CORS support (`yes`, `no`, `unknown`).
    #[serde(default)]
    pub cors: String,
    /// Pricing tier (`free` or `freemium`).
    #[serde(default)]
    pub tier: String,
}

impl OverlayEntry for ApiEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        vec![self.url.as_str()]
    }
}

/// Filter parameters for searching the API catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiSearchRequest {
    /// Free-text query matched against name, description, and category.
    pub query: Option<String>,
    /// Optional category filter.
    pub category: Option<String>,
    /// Optional auth filter (`none`, `apiKey`, `OAuth`).
    pub auth: Option<String>,
    /// Optional HTTPS-only filter.
    pub https: Option<bool>,
    /// Optional CORS filter (`yes`, `no`, `unknown`).
    pub cors: Option<String>,
    /// Maximum results to return (default 50 when 0).
    pub limit: usize,
}

impl ApiSearchRequest {
    /// Creates a new API search request for a query string.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: Some(query.into()),
            limit: 50,
            ..Default::default()
        }
    }
}

/// Search results from [`search_apis`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiSearchResult {
    /// Total matches before truncation.
    pub total_matches: usize,
    /// Returned API entries.
    pub apis: Vec<ApiEntry>,
}

/// Loads the embedded [`ApiCatalog`] merged with an optional `apis.toml` / `apis.json` overlay directory.
#[must_use]
#[optimize(size)]
pub fn load_api_catalog_from_dir(dir: Option<&Path>) -> (ApiCatalog, Vec<OverlayDiagnostic>) {
    let mut catalog: ApiCatalog =
        serde_json::from_str(APIS_JSON).expect("embedded apis.json must be valid JSON");
    let Some(dir) = dir else {
        return (catalog, Vec::new());
    };
    let overlay = load_overlay_dir(dir, "apis", "apis", catalog.apis);
    catalog.apis = overlay.items;
    (catalog, overlay.diagnostics)
}

/// Lazily loads and returns the embedded [`ApiCatalog`] merged with `apis.toml` / `apis.json` overlays.
#[must_use]
pub fn load_api_catalog() -> &'static ApiCatalog {
    API_CATALOG.get_or_init(|| load_api_catalog_from_dir(resolve_sources_dir().as_deref()).0)
}

/// Searches and filters the embedded curated public API directory.
#[must_use]
pub fn search_apis(req: &ApiSearchRequest) -> ApiSearchResult {
    let catalog = load_api_catalog();
    let tokens: Vec<String> = req
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.to_lowercase()
                .split_whitespace()
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let cat = req
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let auth = req
        .auth
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let cors = req
        .cors
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let mut matched: Vec<ApiEntry> = catalog
        .apis
        .iter()
        .filter(|api| {
            if let Some(ref c) = cat
                && !api.category.to_ascii_lowercase().contains(c)
            {
                return false;
            }
            if let Some(ref a) = auth
                && !api.auth.eq_ignore_ascii_case(a)
            {
                return false;
            }
            if let Some(https_req) = req.https
                && api.https != https_req
            {
                return false;
            }
            if let Some(ref co) = cors
                && !api.cors.eq_ignore_ascii_case(co)
            {
                return false;
            }
            if !tokens.is_empty() {
                let hay =
                    format!("{} {} {}", api.name, api.category, api.description).to_lowercase();
                if !tokens.iter().all(|tok| hay.contains(tok.as_str())) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();

    let total_matches = matched.len();
    let limit = if req.limit == 0 { 50 } else { req.limit };
    matched.truncate(limit);

    ApiSearchResult {
        total_matches,
        apis: matched,
    }
}

/// Returns all distinct sorted API categories.
#[must_use]
#[optimize(size)]
pub fn list_api_categories() -> Vec<String> {
    load_api_catalog()
        .apis
        .iter()
        .map(|a| a.category.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Projects curated `awesome-free-llm-apis` entries into [`ApiEntry`] records.
#[must_use]
pub fn free_llm_api_entries(zero_key_only: bool) -> Vec<ApiEntry> {
    crate::free::filter_free_llm_apis(None, zero_key_only)
        .into_iter()
        .map(|p| ApiEntry {
            id: format!("free-llm:{}", p.id),
            name: p.name.to_string(),
            category: "Free LLM APIs".to_string(),
            description: format!("{} — {}", p.auth_note, p.free_tier_limits),
            url: p.docs_url.to_string(),
            auth: if p.zero_key { "none" } else { "apiKey" }.to_string(),
            https: p.docs_url.starts_with("https://"),
            cors: "unknown".to_string(),
            tier: "free".to_string(),
        })
        .collect()
}

/// Optionally queries the live APIs.guru OpenAPI directory, falling back to the embedded catalog on failure.
pub async fn fetch_apis_guru_list(
    fetcher: &dyn Fetcher,
    query: Option<&str>,
    limit: usize,
) -> Result<Vec<ApiEntry>> {
    let max_items = if limit == 0 { 25 } else { limit };
    let req = FetchRequest {
        url: APIS_GURU_LIST_URL.to_string(),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        max_bytes: 8 * 1024 * 1024,
        ..Default::default()
    };

    let parsed = match fetcher.fetch(req).await {
        Ok(resp) if (200..300).contains(&resp.status) => {
            serde_json::from_slice::<Value>(&resp.body).ok()
        }
        _ => None,
    };

    let Some(Value::Object(map)) = parsed else {
        let fallback = search_apis(&ApiSearchRequest {
            query: query.map(str::to_string),
            limit: max_items,
            ..Default::default()
        });
        return Ok(fallback.apis);
    };

    let needle = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let mut out = Vec::new();
    for (id, meta) in map {
        let preferred = meta.get("preferred").and_then(Value::as_str);
        let version_obj = preferred
            .and_then(|v| meta.get("versions").and_then(|vs| vs.get(v)))
            .or_else(|| {
                meta.get("versions")
                    .and_then(Value::as_object)
                    .and_then(|vs| vs.values().next())
            });
        let info = version_obj.and_then(|v| v.get("info"));
        let title = info
            .and_then(|i| i.get("title"))
            .and_then(Value::as_str)
            .unwrap_or(&id);
        let description = info
            .and_then(|i| i.get("description"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let url = version_obj
            .and_then(|v| v.get("swaggerUrl"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let category = info
            .and_then(|i| i.get("x-apisguru-categories"))
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .unwrap_or("OpenAPI");

        if let Some(ref q) = needle {
            let hay = format!("{id} {title} {description} {category}").to_ascii_lowercase();
            if !hay.contains(q.as_str()) {
                continue;
            }
        }

        let name = title.to_string();
        let category = category.to_string();
        let description: String = description.chars().take(180).collect();
        let url_str = url.to_string();
        let https = url_str.starts_with("https://");

        out.push(ApiEntry {
            id,
            name,
            category,
            description,
            url: url_str,
            auth: "unknown".to_string(),
            https,
            cors: "unknown".to_string(),
            tier: "unknown".to_string(),
        });

        if out.len() >= max_items {
            break;
        }
    }

    Ok(out)
}

/// Result of an on-demand live HTTP probe against an API endpoint (`bs apis --check`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiProbeResult {
    /// Target URL that was probed.
    pub url: String,
    /// Whether the endpoint responded with HTTP 2xx or 3xx.
    pub ok: bool,
    /// HTTP status code if a response was received.
    pub status: Option<u16>,
    /// Round-trip latency in milliseconds.
    pub latency_ms: u64,
    /// Reported `Content-Type` header value.
    pub content_type: Option<String>,
    /// Whether the target URL uses HTTPS.
    pub https: bool,
    /// Transport scheme (`https` / `http` / `blocked`).
    pub tls_scheme: String,
    /// Error description if the probe failed or was blocked by SSRF guard.
    pub error: Option<String>,
}

/// Probes a single API endpoint with SSRF validation and bounded timeout.
///
/// Tries `HEAD` first and falls back to `GET` when a server responds with `405 Method Not Allowed`.
pub async fn probe_api_endpoint(
    fetcher: &dyn Fetcher,
    raw_url: &str,
    timeout_ms: u64,
) -> ApiProbeResult {
    let trimmed = raw_url.trim();
    if let Err(err) = bs_core::ssrf::validate_url(trimmed) {
        return ApiProbeResult {
            url: trimmed.to_string(),
            ok: false,
            status: None,
            latency_ms: 0,
            content_type: None,
            https: trimmed.starts_with("https://"),
            tls_scheme: "blocked".to_string(),
            error: Some(format!("blocked by SSRF guard: {err}")),
        };
    }

    let https = trimmed.starts_with("https://");
    let tls_scheme = if https { "https" } else { "http" }.to_string();
    let bounded_timeout = std::time::Duration::from_millis(timeout_ms.clamp(250, 30_000));
    let started = std::time::Instant::now();

    let head_req = FetchRequest {
        url: trimmed.to_string(),
        method: HttpMethod::Head,
        allow_fallbacks: false,
        solve_challenges: false,
        max_bytes: 64 * 1024,
        ..Default::default()
    };

    let outcome = tokio::time::timeout(bounded_timeout, fetcher.fetch(head_req)).await;
    let resp = match outcome {
        Ok(Ok(r)) if r.status == 405 => {
            let get_req = FetchRequest {
                url: trimmed.to_string(),
                method: HttpMethod::Get,
                allow_fallbacks: false,
                solve_challenges: false,
                max_bytes: 64 * 1024,
                ..Default::default()
            };
            tokio::time::timeout(bounded_timeout, fetcher.fetch(get_req)).await
        }
        Ok(Err(
            bs_core::BeastError::HttpStatus(405)
            | bs_core::BeastError::Blocked {
                status: Some(405), ..
            },
        )) => {
            let get_req = FetchRequest {
                url: trimmed.to_string(),
                method: HttpMethod::Get,
                allow_fallbacks: false,
                solve_challenges: false,
                max_bytes: 64 * 1024,
                ..Default::default()
            };
            tokio::time::timeout(bounded_timeout, fetcher.fetch(get_req)).await
        }
        other => other,
    };

    let latency_ms = started.elapsed().as_millis() as u64;
    match resp {
        Ok(Ok(r)) => {
            let ok = (200..400).contains(&r.status);
            let ct = if r.content_type.trim().is_empty() {
                None
            } else {
                Some(r.content_type)
            };
            ApiProbeResult {
                url: r.url,
                ok,
                status: Some(r.status),
                latency_ms,
                content_type: ct,
                https,
                tls_scheme,
                error: None,
            }
        }
        Ok(Err(err)) => ApiProbeResult {
            url: trimmed.to_string(),
            ok: false,
            status: None,
            latency_ms,
            content_type: None,
            https,
            tls_scheme,
            error: Some(err.to_string()),
        },
        Err(_) => ApiProbeResult {
            url: trimmed.to_string(),
            ok: false,
            status: None,
            latency_ms,
            content_type: None,
            https,
            tls_scheme,
            error: Some(format!(
                "probe timed out after {}ms",
                bounded_timeout.as_millis()
            )),
        },
    }
}

/// Probes multiple API entries sequentially within a bounded per-endpoint timeout.
pub async fn probe_api_entries(
    fetcher: &dyn Fetcher,
    entries: &[ApiEntry],
    timeout_ms: u64,
    max_items: usize,
) -> Vec<ApiProbeResult> {
    let limit = if max_items == 0 {
        10
    } else {
        max_items.min(50)
    };
    let mut results = Vec::with_capacity(entries.len().min(limit));
    for entry in entries.iter().take(limit) {
        results.push(probe_api_endpoint(fetcher, &entry.url, timeout_ms).await);
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_catalog_has_25_plus_categories() {
        let cats = list_api_categories();
        assert!(cats.len() >= 25, "categories={}", cats.len());
        assert!(load_api_catalog().apis.len() >= 100);
    }

    #[test]
    fn filter_no_auth_https_cors() {
        let res = search_apis(&ApiSearchRequest {
            query: Some("weather".to_string()),
            auth: Some("none".to_string()),
            https: Some(true),
            cors: Some("yes".to_string()),
            limit: 20,
            ..Default::default()
        });
        assert!(res.total_matches >= 1);
        assert!(
            res.apis
                .iter()
                .all(|a| a.auth == "none" && a.https && a.cors == "yes")
        );
    }

    #[test]
    fn category_filter_matches_science() {
        let res = search_apis(&ApiSearchRequest {
            category: Some("Science & Space".to_string()),
            limit: 20,
            ..Default::default()
        });
        assert!(res.total_matches >= 4);
    }

    #[tokio::test]
    async fn probe_blocks_private_ssrf_and_handles_405_fallback() {
        use async_trait::async_trait;
        use bs_core::traits::FetchResponse;
        use bytes::Bytes;

        struct ProbeMock;
        #[async_trait]
        impl Fetcher for ProbeMock {
            async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
                let status = if req.method == HttpMethod::Head {
                    405
                } else {
                    200
                };
                Ok(FetchResponse {
                    url: req.url,
                    status,
                    content_type: "application/json".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: Bytes::from_static(b"{}"),
                    title: None,
                    text: None,
                    elapsed_ms: 5,
                })
            }
        }

        let blocked = probe_api_endpoint(&ProbeMock, "http://127.0.0.1:8080/secret", 1_000).await;
        assert!(!blocked.ok);
        assert_eq!(blocked.tls_scheme, "blocked");
        assert!(blocked.error.is_some());

        let ok = probe_api_endpoint(&ProbeMock, "https://api.example.com/v1/health", 2_000).await;
        assert!(ok.ok);
        assert_eq!(ok.status, Some(200));
        assert!(ok.https);
        assert_eq!(ok.content_type.as_deref(), Some("application/json"));
    }

    #[test]
    fn apis_overlay_merges_disables_and_validates_urls() {
        let missing =
            std::env::temp_dir().join(format!("bs_dev_apis_missing_{}", std::process::id()));
        let (defaults, diags) = load_api_catalog_from_dir(Some(&missing));
        assert!(diags.is_empty());
        let first_id = defaults.apis[0].id.clone();

        let dir = std::env::temp_dir().join(format!("bs_dev_apis_overlay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let toml = format!(
            r#"
disable = ["{first_id}"]

[[apis]]
id = "custom-weather"
name = "Custom Weather"
category = "Weather"
url = "https://api.example.org/weather"
auth = "none"
https = true
cors = "yes"
tier = "free"

[[apis]]
id = "bad-api"
name = "Bad API"
url = "http://169.254.169.254/latest/meta-data"
"#
        );
        std::fs::write(dir.join("apis.toml"), toml).unwrap();

        let (merged, diags) = load_api_catalog_from_dir(Some(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!merged.apis.iter().any(|a| a.id == first_id));
        assert!(merged.apis.iter().any(|a| a.id == "custom-weather"));
        assert!(!merged.apis.iter().any(|a| a.id == "bad-api"));
        assert!(!diags.is_empty());
    }

    #[test]
    fn projects_zero_key_free_llm_entries() {
        let keyless = free_llm_api_entries(true);
        assert!(keyless.len() >= 2);
        assert!(keyless.iter().all(|e| e.auth == "none" && e.tier == "free"));
        let all = free_llm_api_entries(false);
        assert!(all.len() > keyless.len());
    }
}

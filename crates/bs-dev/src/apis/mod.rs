//! Curated free and public API directory (`bs apis`).

use std::collections::BTreeSet;
use std::sync::OnceLock;

use bs_core::{
    Result,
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
    pub category: String,
    /// Short description.
    pub description: String,
    /// Documentation or endpoint URL.
    pub url: String,
    /// Authentication requirement (`none`, `apiKey`, `OAuth`).
    pub auth: String,
    /// Whether HTTPS is supported.
    pub https: bool,
    /// CORS support (`yes`, `no`, `unknown`).
    pub cors: String,
    /// Pricing tier (`free` or `freemium`).
    pub tier: String,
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

/// Lazily loads and returns the embedded [`ApiCatalog`].
#[must_use]
pub fn load_api_catalog() -> &'static ApiCatalog {
    API_CATALOG.get_or_init(|| {
        serde_json::from_str(APIS_JSON).expect("embedded apis.json must be valid JSON")
    })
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
            s.to_ascii_lowercase()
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
                let hay = format!("{} {} {}", api.name, api.category, api.description)
                    .to_ascii_lowercase();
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
pub fn list_api_categories() -> Vec<String> {
    load_api_catalog()
        .apis
        .iter()
        .map(|a| a.category.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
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
}

//! Developer ecosystem search (`github`, `crates.io`, `npm`, `PyPI`) and `awesome-*` lists.

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Supported developer package and repository registries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EcosystemKind {
    /// GitHub repositories.
    Github,
    /// Rust crates.io registry.
    Crates,
    /// Node.js npm registry.
    Npm,
    /// Python Package Index (PyPI).
    Pypi,
}

/// Search request for developer registries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EcosystemSearchRequest {
    /// Registry to query.
    pub ecosystem: EcosystemKind,
    /// Search query or package name.
    pub query: String,
    /// Maximum results to return.
    pub limit: usize,
}

impl EcosystemSearchRequest {
    /// Creates a new ecosystem search request with a default limit of 10.
    #[must_use]
    pub fn new(ecosystem: EcosystemKind, query: impl Into<String>) -> Self {
        Self {
            ecosystem,
            query: query.into(),
            limit: 10,
        }
    }
}

/// Normalized package or repository search hit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EcosystemPackage {
    /// Package or repository name.
    pub name: String,
    /// Latest version or default branch.
    pub version: Option<String>,
    /// Short description.
    pub description: String,
    /// Canonical URL.
    pub url: String,
    /// Stars or download count when provided by the registry.
    pub popularity: Option<u64>,
}

/// Ecosystem search response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EcosystemSearchResult {
    /// Queried registry.
    pub ecosystem: EcosystemKind,
    /// Original query.
    pub query: String,
    /// Matching packages or repositories.
    pub items: Vec<EcosystemPackage>,
}

/// A curated item from an `awesome-*` list or GitHub topic search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwesomeEntry {
    /// Repository or tool name.
    pub name: String,
    /// URL to repository or resource.
    pub url: String,
    /// Description.
    pub description: String,
    /// Category or star count tag.
    pub category: Option<String>,
}

/// Result of an `awesome` directory search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwesomeResult {
    /// Query term.
    pub query: String,
    /// Matching curated entries.
    pub entries: Vec<AwesomeEntry>,
}

/// Queries GitHub, crates.io, npm, or PyPI using `req.allow_fallbacks = false`.
pub async fn search_ecosystem(
    fetcher: &dyn Fetcher,
    req: &EcosystemSearchRequest,
) -> Result<EcosystemSearchResult> {
    let query = req.query.trim();
    if query.is_empty() {
        return Err(BeastError::SearchEmptyQuery);
    }
    let limit = req.limit.clamp(1, 50);
    let encoded = url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();

    let url = match req.ecosystem {
        EcosystemKind::Github => {
            format!("https://api.github.com/search/repositories?q={encoded}&per_page={limit}")
        }
        EcosystemKind::Crates => {
            format!("https://crates.io/api/v1/crates?q={encoded}&per_page={limit}")
        }
        EcosystemKind::Npm => {
            format!("https://registry.npmjs.org/-/v1/search?text={encoded}&size={limit}")
        }
        EcosystemKind::Pypi => {
            format!("https://pypi.org/pypi/{encoded}/json")
        }
    };

    let json = fetch_structured_json(fetcher, &url).await?;
    let items = match req.ecosystem {
        EcosystemKind::Github => parse_github_items(&json, limit),
        EcosystemKind::Crates => parse_crates_items(&json, limit),
        EcosystemKind::Npm => parse_npm_items(&json, limit),
        EcosystemKind::Pypi => parse_pypi_item(&json),
    };

    Ok(EcosystemSearchResult {
        ecosystem: req.ecosystem,
        query: query.to_string(),
        items,
    })
}

/// Searches `awesome-*` GitHub repositories for a topic or keyword.
pub async fn search_awesome(
    fetcher: &dyn Fetcher,
    query: &str,
    category: Option<&str>,
) -> Result<AwesomeResult> {
    let q = query.trim();
    if q.is_empty() {
        return Err(BeastError::SearchEmptyQuery);
    }
    let full_q = match category {
        Some(cat) if !cat.trim().is_empty() => {
            format!("awesome {q} {cat} in:name,description,readme")
        }
        _ => format!("awesome {q} in:name,description"),
    };
    let encoded = url::form_urlencoded::byte_serialize(full_q.as_bytes()).collect::<String>();
    let url = format!(
        "https://api.github.com/search/repositories?q={encoded}&sort=stars&order=desc&per_page=15"
    );
    let json = fetch_structured_json(fetcher, &url).await?;
    let entries = json["items"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let name = item["full_name"].as_str()?.to_string();
                    let url = item["html_url"].as_str()?.to_string();
                    let description = item["description"].as_str().unwrap_or("").to_string();
                    let lang = item["language"].as_str().map(ToString::to_string);
                    Some(AwesomeEntry {
                        name,
                        url,
                        description,
                        category: lang,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(AwesomeResult {
        query: q.to_string(),
        entries,
    })
}

async fn fetch_structured_json(fetcher: &dyn Fetcher, url: &str) -> Result<Value> {
    let fetch_req = FetchRequest {
        url: url.to_string(),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        max_bytes: 4 * 1024 * 1024,
        headers: vec![
            ("Accept".to_string(), "application/json".to_string()),
            ("User-Agent".to_string(), bs_core::USER_AGENT.to_string()),
        ],
        ..Default::default()
    };

    let resp = fetcher.fetch(fetch_req).await?;
    if resp.status >= 400 {
        return Err(BeastError::HttpStatus(resp.status));
    }
    serde_json::from_slice(&resp.body)
        .map_err(|e| BeastError::ExtractionFailed(format!("invalid registry JSON: {e}")))
}

fn parse_github_items(json: &Value, limit: usize) -> Vec<EcosystemPackage> {
    json["items"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(limit)
                .filter_map(|item| {
                    Some(EcosystemPackage {
                        name: item["full_name"].as_str()?.to_string(),
                        version: item["default_branch"].as_str().map(ToString::to_string),
                        description: item["description"].as_str().unwrap_or("").to_string(),
                        url: item["html_url"].as_str()?.to_string(),
                        popularity: item["stargazers_count"].as_u64(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_crates_items(json: &Value, limit: usize) -> Vec<EcosystemPackage> {
    json["crates"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(limit)
                .filter_map(|item| {
                    let name = item["name"].as_str()?.to_string();
                    let url = item["repository"]
                        .as_str()
                        .map(ToString::to_string)
                        .unwrap_or_else(|| format!("https://crates.io/crates/{name}"));
                    Some(EcosystemPackage {
                        name,
                        version: item["max_stable_version"]
                            .as_str()
                            .or_else(|| item["newest_version"].as_str())
                            .map(ToString::to_string),
                        description: item["description"].as_str().unwrap_or("").to_string(),
                        url,
                        popularity: item["downloads"].as_u64(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_npm_items(json: &Value, limit: usize) -> Vec<EcosystemPackage> {
    json["objects"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(limit)
                .filter_map(|obj| {
                    let pkg = &obj["package"];
                    let name = pkg["name"].as_str()?.to_string();
                    let url = pkg["links"]["npm"]
                        .as_str()
                        .map(ToString::to_string)
                        .unwrap_or_else(|| format!("https://www.npmjs.com/package/{name}"));
                    Some(EcosystemPackage {
                        name,
                        version: pkg["version"].as_str().map(ToString::to_string),
                        description: pkg["description"].as_str().unwrap_or("").to_string(),
                        url,
                        popularity: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_pypi_item(json: &Value) -> Vec<EcosystemPackage> {
    let info = &json["info"];
    let Some(name) = info["name"].as_str() else {
        return Vec::new();
    };
    vec![EcosystemPackage {
        name: name.to_string(),
        version: info["version"].as_str().map(ToString::to_string),
        description: info["summary"].as_str().unwrap_or("").to_string(),
        url: info["project_url"]
            .as_str()
            .or_else(|| info["package_url"].as_str())
            .unwrap_or("https://pypi.org/")
            .to_string(),
        popularity: None,
    }]
}

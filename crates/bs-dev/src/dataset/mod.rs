//! Zero-key open dataset discovery (`bs dataset`) across Hugging Face Datasets,
//! Zenodo, OpenML, World Bank v2, Our World in Data (raw CSV catalog), and Data.gov (`DEMO_KEY`).

pub mod adapters;
pub mod parsers;

use std::path::Path;

use bs_core::{
    BeastError, Result,
    overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir},
    traits::Fetcher,
};
use serde::{Deserialize, Serialize};

pub use adapters::OWID_CATALOG_CSV_URL;

/// Supported zero-key open dataset catalogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DatasetSource {
    /// Hugging Face Datasets Hub.
    HuggingFace,
    /// Zenodo open research repository.
    Zenodo,
    /// OpenML machine-learning datasets.
    OpenMl,
    /// World Bank Open Data v2 indicators.
    WorldBank,
    /// Our World in Data raw GitHub CSV catalog.
    OurWorldInData,
    /// Data.gov Catalog API v4 (`DEMO_KEY` rate-aware).
    DataGov,
}

impl DatasetSource {
    /// All six built-in dataset sources.
    pub const ALL: [Self; 6] = [
        Self::HuggingFace,
        Self::Zenodo,
        Self::OpenMl,
        Self::WorldBank,
        Self::OurWorldInData,
        Self::DataGov,
    ];

    /// Stable snake_case identifier used by `datasets.toml` overlay tombstones.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HuggingFace => "hugging_face",
            Self::Zenodo => "zenodo",
            Self::OpenMl => "open_ml",
            Self::WorldBank => "world_bank",
            Self::OurWorldInData => "our_world_in_data",
            Self::DataGov => "data_gov",
        }
    }

    const fn default_url(self) -> &'static str {
        match self {
            Self::HuggingFace => "https://huggingface.co/api/datasets",
            Self::Zenodo => "https://zenodo.org/api/records",
            Self::OpenMl => "https://www.openml.org/api/v1/json/data/list",
            Self::WorldBank => "https://api.worldbank.org/v2/indicator",
            Self::OurWorldInData => OWID_CATALOG_CSV_URL,
            Self::DataGov => "https://api.gsa.gov/technology/datagov/v4/search",
        }
    }
}

/// Overlay entry representing a built-in or user-supplied dataset catalog in `datasets.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetOverlayEntry {
    /// Stable unique identifier (built-in snake_case name or custom slug).
    pub id: String,
    /// Human-readable catalog title.
    #[serde(default)]
    pub title: String,
    /// Public HTTP(S) catalog or endpoint URL.
    pub url: String,
    /// Optional catalog description.
    #[serde(default)]
    pub description: String,
    /// Optional topic tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Optional environment variable name supplying an API key (never a raw secret).
    #[serde(default)]
    pub api_key_env: Option<String>,
}

impl OverlayEntry for DatasetOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        vec![self.url.as_str()]
    }

    fn api_key_env(&self) -> Option<&str> {
        self.api_key_env.as_deref()
    }
}

/// Loads `datasets.toml` / `datasets.json` overlays merged over the six built-in dataset sources.
#[must_use]
pub fn load_dataset_overlay_from_dir(dir: Option<&Path>) -> LoadedOverlay<DatasetOverlayEntry> {
    let defaults: Vec<DatasetOverlayEntry> = DatasetSource::ALL
        .iter()
        .map(|s| DatasetOverlayEntry {
            id: s.as_str().to_string(),
            title: s.as_str().to_string(),
            url: s.default_url().to_string(),
            description: String::new(),
            tags: Vec::new(),
            api_key_env: None,
        })
        .collect();
    let Some(dir) = dir else {
        return LoadedOverlay {
            items: defaults,
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        };
    };
    load_overlay_dir(dir, "datasets", "datasets", defaults)
}

/// Rate-limit status reported by Data.gov headers (especially with `DEMO_KEY`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DataGovRateState {
    /// True when the default shared `DEMO_KEY` was used.
    pub using_demo_key: bool,
    /// `X-RateLimit-Limit` header value if returned.
    pub limit: Option<u64>,
    /// `X-RateLimit-Remaining` header value if returned.
    pub remaining: Option<u64>,
    /// `Retry-After` seconds if returned.
    pub retry_after_secs: Option<u64>,
    /// True when HTTP 429 was received.
    pub rate_limited: bool,
}

/// Normalized open dataset search hit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetEntry {
    /// Originating dataset catalog.
    pub source: DatasetSource,
    /// Catalog-specific identifier.
    pub id: String,
    /// Human-readable dataset title.
    pub title: String,
    /// Summary or description text.
    pub description: String,
    /// Canonical landing page or CSV URL.
    pub url: String,
    /// Download count when provided.
    pub downloads: Option<u64>,
    /// License identifier when provided.
    pub license: Option<String>,
    /// Last updated timestamp/date when provided.
    pub updated: Option<String>,
    /// Keywords, tags, or topics.
    pub tags: Vec<String>,
}

/// Request parameters for open dataset discovery (`bs dataset`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetSearchRequest {
    /// Search query string.
    pub query: String,
    /// Subset of sources to query (empty means all 6 sources).
    pub sources: Vec<DatasetSource>,
    /// Maximum entries per source (default: 10).
    pub limit_per_source: usize,
    /// Optional Data.gov API key (defaults to `DEMO_KEY`).
    pub data_gov_api_key: Option<String>,
}

impl DatasetSearchRequest {
    /// Creates a new [`DatasetSearchRequest`] searching all 6 open catalogs.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            sources: Vec::new(),
            limit_per_source: 10,
            data_gov_api_key: None,
        }
    }
}

/// Aggregated result of an open dataset search across catalogs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetSearchResult {
    /// Original query string.
    pub query: String,
    /// Combined dataset hits across queried sources.
    pub entries: Vec<DatasetEntry>,
    /// Per-source errors (e.g. timeouts or 429 rate limits).
    pub errors: Vec<(DatasetSource, String)>,
    /// Data.gov rate-limit snapshot when Data.gov was queried.
    pub data_gov_rate: Option<DataGovRateState>,
}

/// Searches one or all six zero-key dataset catalogs and returns aggregated results.
pub async fn search_datasets(
    fetcher: &dyn Fetcher,
    req: &DatasetSearchRequest,
) -> Result<DatasetSearchResult> {
    let query = req.query.trim();
    if query.is_empty() {
        return Err(BeastError::SearchEmptyQuery);
    }
    let overlay = load_dataset_overlay_from_dir(resolve_sources_dir().as_deref());
    let base_targets: Vec<DatasetSource> = if req.sources.is_empty() {
        DatasetSource::ALL.to_vec()
    } else {
        req.sources.clone()
    };
    let targets: Vec<DatasetSource> = base_targets
        .into_iter()
        .filter(|s| !overlay.disabled_ids.iter().any(|d| d == s.as_str()))
        .collect();

    let mut entries = Vec::new();
    let mut errors = Vec::new();
    let mut data_gov_rate = None;

    for source in targets {
        match adapters::fetch_source(
            fetcher,
            source,
            query,
            req.limit_per_source,
            req.data_gov_api_key.as_deref(),
        )
        .await
        {
            Ok((hits, rate)) => {
                if let Some(r) = rate {
                    data_gov_rate = Some(r);
                }
                entries.extend(hits);
            }
            Err(err) => {
                if source == DatasetSource::DataGov && err.to_string().contains("rate limit") {
                    data_gov_rate = Some(DataGovRateState {
                        using_demo_key: req
                            .data_gov_api_key
                            .as_deref()
                            .is_none_or(|k| k.trim().is_empty() || k == "DEMO_KEY"),
                        rate_limited: true,
                        ..Default::default()
                    });
                }
                errors.push((source, err.to_string()));
            }
        }
    }

    Ok(DatasetSearchResult {
        query: query.to_string(),
        entries,
        errors,
        data_gov_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::traits::{FetchRequest, FetchResponse};
    use bytes::Bytes;

    struct DatasetMockFetcher;

    #[async_trait]
    impl Fetcher for DatasetMockFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            let (status, ct, body, headers) = if req.url.contains("huggingface.co") {
                (
                    200,
                    "application/json",
                    r#"[{"id":"squad","description":"QA dataset","downloads":999,"tags":["nlp"]}]"#,
                    vec![],
                )
            } else if req.url.contains("zenodo.org") {
                (
                    200,
                    "application/json",
                    r#"{"hits":{"hits":[{"id":42,"metadata":{"title":"Climate","description":"Temps","license":{"id":"cc-by"}},"links":{"html":"https://zenodo.org/records/42"},"stats":{"downloads":12}}]}}"#,
                    vec![],
                )
            } else if req.url.contains("openml.org") {
                (
                    200,
                    "application/json",
                    r#"{"data":{"dataset":[{"did":61,"name":"iris","format":"ARFF","status":"active"}]}}"#,
                    vec![],
                )
            } else if req.url.contains("worldbank.org") {
                (
                    200,
                    "application/json",
                    r#"[{"page":1},[{"id":"SP.POP.TOTL","name":"Population, total","sourceNote":"Climate and population"}]]"#,
                    vec![],
                )
            } else if req.url.contains("ourworldindata.org/api/search") {
                (
                    200,
                    "application/json",
                    r#"{"query":"climate","results":[{"slug":"co2-emissions","title":"CO2 Emissions","subtitle":"Global climate emissions","type":"chart","url":"https://ourworldindata.org/grapher/co2-emissions","updatedAt":"2026-12-10T00:00:00.000Z"}]}"#,
                    vec![],
                )
            } else if req.url.contains("api.gsa.gov/technology/datagov/v4/search") {
                assert!(
                    req.headers
                        .iter()
                        .any(|(k, v)| k.eq_ignore_ascii_case("x-api-key") && v == "DEMO_KEY"),
                    "expected X-Api-Key: DEMO_KEY header"
                );
                (
                    200,
                    "application/json",
                    r#"{"results":[{"slug":"us-climate","title":"US Climate","description":"NOAA data","dcat":{"landingPage":"https://catalog.data.gov/dataset/us-climate","modified":"2026-12-01T00:00:00Z"},"keyword":["climate","weather"],"organization":{"name":"NOAA"}}]}"#,
                    vec![
                        ("X-RateLimit-Limit".to_string(), "30".to_string()),
                        ("X-RateLimit-Remaining".to_string(), "29".to_string()),
                    ],
                )
            } else {
                (404, "text/plain", "not found", vec![])
            };

            Ok(FetchResponse {
                url: req.url,
                status,
                content_type: ct.to_string(),
                charset: Some("utf-8".to_string()),
                headers,
                body: Bytes::from(body.as_bytes().to_vec()),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[tokio::test]
    async fn searches_all_six_dataset_sources() {
        let req = DatasetSearchRequest::new("climate");
        let res = search_datasets(&DatasetMockFetcher, &req).await.unwrap();
        assert!(res.errors.is_empty(), "errors: {:?}", res.errors);
        assert_eq!(res.entries.len(), 6);
        let rate = res.data_gov_rate.expect("data.gov rate state");
        assert!(rate.using_demo_key);
        assert_eq!(rate.remaining, Some(29));
        let dg = res
            .entries
            .iter()
            .find(|e| e.source == DatasetSource::DataGov)
            .expect("data.gov entry");
        assert_eq!(dg.id, "us-climate");
        assert_eq!(dg.url, "https://catalog.data.gov/dataset/us-climate");
        assert_eq!(dg.updated.as_deref(), Some("2026-12-01T00:00:00Z"));
        assert_eq!(dg.tags, vec!["climate", "weather", "NOAA"]);
    }

    #[test]
    fn parses_owid_csv_with_quotes() {
        let csv = "title,url,description,tags\n\"CO2, Global\",https://example.org/co2.csv,\"Annual emissions\",energy;co2\n";
        let rows = parsers::parse_owid_csv(csv, "co2", 10);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "CO2, Global");
        assert_eq!(rows[0].tags, vec!["energy", "co2"]);
    }

    #[test]
    fn datasets_overlay_merges_disables_and_validates_urls() {
        let missing =
            std::env::temp_dir().join(format!("bs_dev_ds_missing_{}", std::process::id()));
        let default_ov = load_dataset_overlay_from_dir(Some(&missing));
        assert!(default_ov.diagnostics.is_empty());
        assert_eq!(default_ov.items.len(), DatasetSource::ALL.len());

        let dir = std::env::temp_dir().join(format!("bs_dev_ds_overlay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let toml = r#"
disable = ["open_ml"]

[[datasets]]
id = "custom-stats"
title = "Custom Stats"
url = "https://example.org/datasets/stats"

[[datasets]]
id = "bad-local"
title = "Local SSRF"
url = "http://127.0.0.1:9000/data"
"#;
        std::fs::write(dir.join("datasets.toml"), toml).unwrap();

        let ov = load_dataset_overlay_from_dir(Some(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!ov.items.iter().any(|d| d.id == "open_ml"));
        assert!(ov.items.iter().any(|d| d.id == "custom-stats"));
        assert!(!ov.items.iter().any(|d| d.id == "bad-local"));
        assert!(!ov.diagnostics.is_empty());
    }
}

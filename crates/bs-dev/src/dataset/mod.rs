//! Zero-key open dataset discovery (`bs dataset`) across Hugging Face Datasets,
//! Zenodo, OpenML, World Bank v2, Our World in Data (raw CSV catalog), and Data.gov (`DEMO_KEY`).

pub mod adapters;
pub mod catalogs;
pub mod parsers;
pub mod quality;

use std::path::Path;

use bs_core::{
    BeastError, Result,
    overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir},
    traits::Fetcher,
};
use serde::{Deserialize, Serialize};

pub use adapters::OWID_CATALOG_CSV_URL;
pub use catalogs::{
    EXTENDED_DATASET_CATALOGS, ExtendedDatasetCatalog, ExtendedDatasetHit,
    aws_open_data_metadata_url, aws_open_data_registry_url, curated_extended_dataset_catalogs,
    data_europa_search_url, gbif_dataset_search_url, gbif_occurrence_search_url,
    open_africa_search_url, parse_data_europa_json, parse_gbif_datasets_json,
    parse_open_africa_json,
};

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
    /// Maximum entries per source and global cap after cross-source reranking (default: 10).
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

const PER_SOURCE_TIMEOUT_MS: u64 = 6_000;

/// Searches one or all six zero-key dataset catalogs and returns aggregated results.
pub async fn search_datasets(
    fetcher: &dyn Fetcher,
    req: &DatasetSearchRequest,
) -> Result<DatasetSearchResult> {
    search_datasets_with_timeout(fetcher, req, PER_SOURCE_TIMEOUT_MS).await
}

async fn search_datasets_with_timeout(
    fetcher: &dyn Fetcher,
    req: &DatasetSearchRequest,
    per_source_timeout_ms: u64,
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

    let timeout_dur = std::time::Duration::from_millis(per_source_timeout_ms);
    let futs: Vec<_> = targets
        .into_iter()
        .map(|source| async move {
            let outcome = tokio::time::timeout(
                timeout_dur,
                adapters::fetch_source(
                    fetcher,
                    source,
                    query,
                    req.limit_per_source,
                    req.data_gov_api_key.as_deref(),
                ),
            )
            .await;
            (source, outcome)
        })
        .collect();

    let results = join_all_concurrent(futs).await;

    let mut entries = Vec::new();
    let mut errors = Vec::new();
    let mut data_gov_rate = None;

    for (source, outcome) in results {
        match outcome {
            Ok(Ok((hits, rate))) => {
                if let Some(r) = rate {
                    data_gov_rate = Some(r);
                }
                entries.extend(hits);
            }
            Ok(Err(err)) => {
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
            Err(_) => {
                errors.push((
                    source,
                    format!("source request timed out after {per_source_timeout_ms}ms"),
                ));
            }
        }
    }

    rerank_entries(&mut entries, query);
    entries.truncate(req.limit_per_source);

    Ok(DatasetSearchResult {
        query: query.to_string(),
        entries,
        errors,
        data_gov_rate,
    })
}

async fn join_all_concurrent<T, F>(futures: Vec<F>) -> Vec<T>
where
    F: std::future::Future<Output = T>,
{
    let total = futures.len();
    let mut pending: Vec<Option<std::pin::Pin<Box<F>>>> =
        futures.into_iter().map(|f| Some(Box::pin(f))).collect();
    let mut results: Vec<Option<T>> = (0..total).map(|_| None).collect();

    std::future::poll_fn(|cx| {
        let mut all_done = true;
        for (idx, slot) in pending.iter_mut().enumerate() {
            if let Some(fut) = slot {
                match fut.as_mut().poll(cx) {
                    std::task::Poll::Ready(val) => {
                        results[idx] = Some(val);
                        *slot = None;
                    }
                    std::task::Poll::Pending => {
                        all_done = false;
                    }
                }
            }
        }
        if all_done {
            std::task::Poll::Ready(())
        } else {
            std::task::Poll::Pending
        }
    })
    .await;

    results.into_iter().flatten().collect()
}

/// Deterministic cross-source reranker:
/// exact `owner/repo` ID match > title match > log downloads.
pub fn rerank_entries(entries: &mut [DatasetEntry], query: &str) {
    let q = query.trim().to_ascii_lowercase();
    entries.sort_by(|a, b| {
        let sa = entry_rank_score(a, &q);
        let sb = entry_rank_score(b, &q);
        sb.total_cmp(&sa)
            .then_with(|| a.source.as_str().cmp(b.source.as_str()))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn entry_rank_score(entry: &DatasetEntry, query_lower: &str) -> f64 {
    let id_lower = entry.id.to_ascii_lowercase();
    let title_lower = entry.title.to_ascii_lowercase();

    let id_score = if !query_lower.is_empty() && id_lower == query_lower {
        1_000.0
    } else if !query_lower.is_empty() && id_lower.ends_with(&format!("/{query_lower}")) {
        800.0
    } else {
        0.0
    };

    let title_score = if !query_lower.is_empty() && title_lower == query_lower {
        400.0
    } else if !query_lower.is_empty() && title_lower.contains(query_lower) {
        200.0
    } else {
        0.0
    };

    let dl_score = entry
        .downloads
        .map(|d| (d as f64 + 1.0).ln())
        .unwrap_or(0.0);

    id_score + title_score + dl_score
}

/// Request parameters for previewing a Hugging Face dataset via the Datasets Server API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetPreviewRequest {
    /// Hugging Face dataset identifier (e.g. `"squad"` or `"allenai/c4"`).
    pub dataset: String,
    /// Optional dataset config/subset name.
    pub config: Option<String>,
    /// Optional split name (e.g. `"train"`).
    pub split: Option<String>,
    /// Starting row offset for `/rows`.
    pub offset: usize,
    /// Number of rows to fetch (clamped to `1..=100`).
    pub length: usize,
}

impl DatasetPreviewRequest {
    /// Creates a new preview request for the given Hugging Face dataset ID.
    #[must_use]
    pub fn new(dataset: impl Into<String>) -> Self {
        Self {
            dataset: dataset.into(),
            config: None,
            split: None,
            offset: 0,
            length: 10,
        }
    }
}

/// Preview payload returned from the Hugging Face Datasets Server (`/info`, `/first-rows`, `/rows`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetPreview {
    /// Hugging Face dataset identifier.
    pub dataset: String,
    /// Resolved config name if available.
    pub config: Option<String>,
    /// Resolved split name if available.
    pub split: Option<String>,
    /// Previewed row objects.
    pub rows: Vec<serde_json::Value>,
    /// Rough token estimate across previewed rows (`chars / 4`).
    pub tokens_estimate: usize,
    /// License identifier if exposed by `/info` or Hub tags.
    pub license: Option<String>,
    /// Paper URL (e.g. `https://arxiv.org/abs/...`) if available.
    pub paper_url: Option<String>,
}

/// Builds the Hugging Face Datasets Server URLs for `/info`, `/first-rows`, and `/rows`.
#[must_use]
pub fn hf_datasets_server_urls(req: &DatasetPreviewRequest) -> (String, String, String) {
    let enc_ds = url::form_urlencoded::byte_serialize(req.dataset.as_bytes()).collect::<String>();
    let info = format!("https://datasets-server.huggingface.co/info?dataset={enc_ds}");
    let mut query = format!("dataset={enc_ds}");
    if let Some(cfg) = req.config.as_deref().filter(|s| !s.trim().is_empty()) {
        let enc_cfg = url::form_urlencoded::byte_serialize(cfg.as_bytes()).collect::<String>();
        query.push_str(&format!("&config={enc_cfg}"));
    }
    if let Some(split) = req.split.as_deref().filter(|s| !s.trim().is_empty()) {
        let enc_split = url::form_urlencoded::byte_serialize(split.as_bytes()).collect::<String>();
        query.push_str(&format!("&split={enc_split}"));
    }
    let first_rows = format!("https://datasets-server.huggingface.co/first-rows?{query}");
    let length = req.length.clamp(1, 100);
    let rows = format!(
        "https://datasets-server.huggingface.co/rows?{query}&offset={}&length={length}",
        req.offset
    );
    (info, first_rows, rows)
}

/// Fetches a preview of a Hugging Face dataset via `/info`, `/first-rows`, and `/rows`.
pub async fn preview_hf_dataset(
    fetcher: &dyn Fetcher,
    req: &DatasetPreviewRequest,
) -> Result<DatasetPreview> {
    use bs_core::traits::{FetchRequest, HttpMethod};

    let (info_url, first_rows_url, rows_url) = hf_datasets_server_urls(req);

    let fetch_json = |url: String| async move {
        let r = FetchRequest {
            url,
            method: HttpMethod::Get,
            allow_fallbacks: false,
            solve_challenges: false,
            headers: vec![
                ("Accept".to_string(), "application/json".to_string()),
                ("User-Agent".to_string(), bs_core::USER_AGENT.to_string()),
            ],
            ..Default::default()
        };
        let resp = fetcher.fetch(r).await?;
        if resp.status >= 400 {
            return Err(BeastError::HttpStatus(resp.status));
        }
        serde_json::from_slice::<serde_json::Value>(&resp.body)
            .map_err(|e| BeastError::ExtractionFailed(format!("invalid preview JSON: {e}")))
    };

    let info_json = fetch_json(info_url).await.ok();
    let rows_json = match fetch_json(rows_url).await {
        Ok(v) => v,
        Err(_) => fetch_json(first_rows_url).await?,
    };

    let rows: Vec<serde_json::Value> = rows_json["rows"].as_array().cloned().unwrap_or_default();

    let total_chars: usize = rows.iter().map(|r| r.to_string().len()).sum();
    let tokens_estimate = total_chars / 4;

    let license = info_json.as_ref().and_then(|j| {
        j["dataset_info"]
            .as_object()
            .and_then(|m| m.values().next())
            .and_then(|v| v["license"].as_str())
            .filter(|s| !s.trim().is_empty())
            .map(ToString::to_string)
    });

    let paper_url = info_json.as_ref().and_then(|j| {
        j["dataset_info"]
            .as_object()
            .and_then(|m| m.values().next())
            .and_then(|v| v["citation"].as_str())
            .and_then(|cit| {
                let idx = cit.find("arxiv.org/abs/")?;
                let rest = &cit[idx..];
                let end = rest
                    .find(|c: char| c.is_whitespace() || c == '}' || c == ',' || c == '"')
                    .unwrap_or(rest.len());
                Some(format!("https://{}", &rest[..end]))
            })
    });

    Ok(DatasetPreview {
        dataset: req.dataset.clone(),
        config: req.config.clone(),
        split: req.split.clone(),
        rows,
        tokens_estimate,
        license,
        paper_url,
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
                assert!(
                    req.url.contains("sort=downloads&direction=-1"),
                    "expected HF sort=downloads&direction=-1, got {}",
                    req.url
                );
                (
                    200,
                    "application/json",
                    r#"[{"id":"squad","description":"QA dataset","downloads":999,"tags":["nlp","license:cc-by-sa-4.0","arxiv:1606.05250"]}]"#,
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

    #[test]
    fn parses_hf_license_and_arxiv_tags() {
        let json = serde_json::json!([
            {
                "id": "allenai/c4",
                "description": "Common Crawl",
                "downloads": 50000,
                "tags": ["en", "license:odc-by", "arxiv:1910.10683"]
            },
            {
                "id": "org/card-only",
                "description": "Card data fallback",
                "downloads": 10,
                "cardData": { "license": "mit" },
                "tags": ["text"]
            }
        ]);
        let entries = parsers::parse_huggingface(&json, 10);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].license.as_deref(), Some("odc-by"));
        assert_eq!(
            parsers::extract_hf_paper_url(&entries[0].tags).as_deref(),
            Some("https://arxiv.org/abs/1910.10683")
        );
        assert_eq!(entries[1].license.as_deref(), Some("mit"));
    }

    #[test]
    fn reranker_orders_exact_id_then_title_then_downloads() {
        let mk = |source, id: &str, title: &str, downloads| DatasetEntry {
            source,
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            url: "https://example.org".to_string(),
            downloads,
            license: None,
            updated: None,
            tags: Vec::new(),
        };
        let mut items = vec![
            mk(
                DatasetSource::Zenodo,
                "99",
                "Other dataset",
                Some(1_000_000),
            ),
            mk(DatasetSource::Zenodo, "100", "allenai/c4 mirror", Some(5)),
            mk(
                DatasetSource::HuggingFace,
                "allenai/c4",
                "allenai/c4",
                Some(1),
            ),
        ];
        rerank_entries(&mut items, "allenai/c4");
        assert_eq!(items[0].id, "allenai/c4");
        assert_eq!(items[1].id, "100");
        assert_eq!(items[2].id, "99");
    }

    #[tokio::test]
    async fn previews_hf_dataset_via_datasets_server() {
        struct PreviewMock;

        #[async_trait]
        impl Fetcher for PreviewMock {
            async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
                let body = if req.url.contains("/info?") {
                    r#"{"dataset_info":{"default":{"license":"apache-2.0","citation":"See https://arxiv.org/abs/2301.00001"}}}"#
                } else if req.url.contains("/rows?") {
                    r#"{"rows":[{"row":{"text":"Hello open dataset world!"}},{"row":{"text":"Second preview row."}}]}"#
                } else {
                    r#"{"rows":[]}"#
                };
                Ok(FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "application/json".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: vec![],
                    body: Bytes::from(body.as_bytes().to_vec()),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                })
            }
        }

        let mut req = DatasetPreviewRequest::new("allenai/c4");
        req.config = Some("en".to_string());
        req.split = Some("train".to_string());
        let preview = preview_hf_dataset(&PreviewMock, &req).await.unwrap();
        assert_eq!(preview.rows.len(), 2);
        assert!(preview.tokens_estimate > 0);
        assert_eq!(preview.license.as_deref(), Some("apache-2.0"));
        assert_eq!(
            preview.paper_url.as_deref(),
            Some("https://arxiv.org/abs/2301.00001")
        );
    }

    #[tokio::test]
    async fn search_datasets_times_out_slow_source_without_blocking_fast_source() {
        struct MixedSpeedMock;

        #[async_trait]
        impl Fetcher for MixedSpeedMock {
            async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
                if req.url.contains("zenodo.org") {
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                }
                let body = if req.url.contains("huggingface.co") {
                    r#"[{"id":"squad","description":"QA dataset","downloads":999,"tags":["nlp"]}]"#
                } else {
                    r#"{"hits":{"hits":[]}}"#
                };
                Ok(FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "application/json".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: vec![],
                    body: Bytes::from(body.as_bytes().to_vec()),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                })
            }
        }

        let mut req = DatasetSearchRequest::new("squad");
        req.sources = vec![DatasetSource::HuggingFace, DatasetSource::Zenodo];
        let res = search_datasets_with_timeout(&MixedSpeedMock, &req, 50)
            .await
            .expect("search should succeed with partial timeout");
        assert_eq!(res.entries.len(), 1);
        assert_eq!(res.entries[0].source, DatasetSource::HuggingFace);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].0, DatasetSource::Zenodo);
        assert!(res.errors[0].1.contains("timed out"));
    }

    #[tokio::test]
    async fn search_datasets_truncates_merged_results_globally_to_limit() {
        let mut req = DatasetSearchRequest::new("climate");
        req.limit_per_source = 2;
        let res = search_datasets(&DatasetMockFetcher, &req).await.unwrap();
        assert!(res.errors.is_empty(), "errors: {:?}", res.errors);
        assert_eq!(res.entries.len(), 2);
    }
}

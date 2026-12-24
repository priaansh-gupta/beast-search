//! Zero-key HTTP adapters for Hugging Face Datasets, Zenodo, OpenML,
//! World Bank v2, Our World in Data (raw CSV catalog), and Data.gov (`DEMO_KEY`).

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, FetchResponse, Fetcher, HttpMethod},
};
use serde_json::Value;

use super::{
    DataGovRateState, DatasetEntry, DatasetSource,
    parsers::{
        parse_data_gov_v4, parse_huggingface, parse_openml, parse_owid_search, parse_world_bank,
        parse_zenodo,
    },
};

/// Raw GitHub CSV catalog URL for Our World in Data datasets.
pub const OWID_CATALOG_CSV_URL: &str =
    "https://raw.githubusercontent.com/owid/owid-datasets/master/datasets/catalog.csv";

/// Queries a single [`DatasetSource`] and optionally returns updated [`DataGovRateState`].
pub async fn fetch_source(
    fetcher: &dyn Fetcher,
    source: DatasetSource,
    query: &str,
    limit: usize,
    data_gov_key: Option<&str>,
) -> Result<(Vec<DatasetEntry>, Option<DataGovRateState>)> {
    let encoded = url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
    let clamped = limit.clamp(1, 50);

    match source {
        DatasetSource::HuggingFace => {
            let url = format!(
                "https://huggingface.co/api/datasets?search={encoded}&limit={clamped}&sort=downloads&direction=-1"
            );
            let resp = get_raw(fetcher, &url, "application/json").await?;
            let json = parse_json(&resp)?;
            Ok((parse_huggingface(&json, clamped), None))
        }
        DatasetSource::Zenodo => {
            let url =
                format!("https://zenodo.org/api/records?q={encoded}&type=dataset&size={clamped}");
            let resp = get_raw(fetcher, &url, "application/json").await?;
            let json = parse_json(&resp)?;
            Ok((parse_zenodo(&json, clamped), None))
        }
        DatasetSource::OpenMl => {
            let token = query.split_whitespace().next().unwrap_or(query).trim();
            let enc_tok =
                url::form_urlencoded::byte_serialize(token.as_bytes()).collect::<String>();
            let url = format!(
                "https://www.openml.org/api/v1/json/data/list/data_name/{enc_tok}/limit/{clamped}"
            );
            let req = FetchRequest {
                url,
                method: HttpMethod::Get,
                allow_fallbacks: false,
                solve_challenges: false,
                max_bytes: 8 * 1024 * 1024,
                headers: vec![
                    ("Accept".to_string(), "application/json".to_string()),
                    ("User-Agent".to_string(), "beast-search/0.1".to_string()),
                ],
                ..Default::default()
            };
            let resp = fetcher.fetch(req).await?;
            // OpenML returns HTTP 412 when no datasets match the filter.
            if resp.status == 412 {
                return Ok((Vec::new(), None));
            }
            if resp.status >= 400 {
                return Err(BeastError::HttpStatus(resp.status));
            }
            let json = parse_json(&resp)?;
            Ok((parse_openml(&json, clamped), None))
        }
        DatasetSource::WorldBank => {
            let url = "https://api.worldbank.org/v2/indicator?format=json&per_page=100";
            let resp = get_raw(fetcher, url, "application/json").await?;
            let json = parse_json(&resp)?;
            Ok((parse_world_bank(&json, query, clamped), None))
        }
        DatasetSource::OurWorldInData => {
            let url = format!(
                "https://ourworldindata.org/api/search?q={encoded}&type=charts&hitsPerPage={clamped}"
            );
            let resp = get_raw(fetcher, &url, "application/json").await?;
            let json = parse_json(&resp)?;
            Ok((parse_owid_search(&json, clamped), None))
        }
        DatasetSource::DataGov => {
            let key = data_gov_key
                .map(str::trim)
                .filter(|k| !k.is_empty())
                .unwrap_or("DEMO_KEY");
            let url = format!(
                "https://api.gsa.gov/technology/datagov/v4/search?q={encoded}&per_page={clamped}"
            );
            let req = FetchRequest {
                url,
                method: HttpMethod::Get,
                allow_fallbacks: false,
                solve_challenges: false,
                max_bytes: 8 * 1024 * 1024,
                headers: vec![
                    ("Accept".to_string(), "application/json".to_string()),
                    ("User-Agent".to_string(), "beast-search/0.1".to_string()),
                    ("X-Api-Key".to_string(), key.to_string()),
                ],
                ..Default::default()
            };
            let resp = fetcher.fetch(req).await?;
            let rate = extract_rate_state(&resp, key == "DEMO_KEY");
            if resp.status == 429 {
                return Err(BeastError::ExtractionFailed(format!(
                    "Data.gov rate limit exceeded (retry_after={:?}, demo_key={})",
                    rate.retry_after_secs, rate.using_demo_key
                )));
            }
            if resp.status >= 400 {
                return Err(BeastError::HttpStatus(resp.status));
            }
            let json = parse_json(&resp)?;
            Ok((parse_data_gov_v4(&json, clamped), Some(rate)))
        }
    }
}

fn extract_rate_state(resp: &FetchResponse, using_demo_key: bool) -> DataGovRateState {
    let header_val = |name: &str| {
        resp.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .and_then(|(_, v)| v.trim().parse::<u64>().ok())
    };
    DataGovRateState {
        using_demo_key,
        limit: header_val("x-ratelimit-limit"),
        remaining: header_val("x-ratelimit-remaining"),
        retry_after_secs: header_val("retry-after"),
        rate_limited: resp.status == 429,
    }
}

async fn get_raw(fetcher: &dyn Fetcher, url: &str, accept: &str) -> Result<FetchResponse> {
    let req = FetchRequest {
        url: url.to_string(),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        headers: vec![
            ("Accept".to_string(), accept.to_string()),
            ("User-Agent".to_string(), "beast-search/0.1".to_string()),
        ],
        ..Default::default()
    };
    let resp = fetcher.fetch(req).await?;
    if resp.status >= 400 {
        return Err(BeastError::HttpStatus(resp.status));
    }
    Ok(resp)
}

fn parse_json(resp: &FetchResponse) -> Result<Value> {
    serde_json::from_slice(&resp.body)
        .map_err(|e| BeastError::ExtractionFailed(format!("invalid dataset JSON: {e}")))
}

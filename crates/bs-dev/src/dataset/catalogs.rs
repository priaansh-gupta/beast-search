#![forbid(unsafe_code)]
//! Extended zero-key open dataset catalog descriptors, URL builders, and lightweight parsers
//! for `data.europa.eu`, `GBIF`, `AWS Open Data`, and `OpenAFRICA`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Descriptor for an additional zero-key public dataset catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtendedDatasetCatalog {
    /// Stable lowercase slug identifier.
    pub id: &'static str,
    /// Human-readable catalog name.
    pub name: &'static str,
    /// Homepage / portal URL.
    pub portal_url: &'static str,
    /// Public zero-key API or machine-readable index URL.
    pub api_url: &'static str,
    /// Concise summary of dataset coverage.
    pub description: &'static str,
    /// True when no API key is required.
    pub zero_key: bool,
    /// Primary format or protocol hint (`json`, `ckan`, `yaml`, `gbif-rest`).
    pub protocol: &'static str,
}

/// Curated extended zero-key dataset catalogs (`data.europa.eu`, `GBIF`, `AWS Open Data`, `OpenAFRICA`).
pub const EXTENDED_DATASET_CATALOGS: &[ExtendedDatasetCatalog] = &[
    ExtendedDatasetCatalog {
        id: "data-europa-eu",
        name: "data.europa.eu",
        portal_url: "https://data.europa.eu/en",
        api_url: "https://data.europa.eu/api/hub/search/search",
        description: "Official portal for European open public-sector datasets.",
        zero_key: true,
        protocol: "json",
    },
    ExtendedDatasetCatalog {
        id: "gbif",
        name: "GBIF",
        portal_url: "https://www.gbif.org/",
        api_url: "https://api.gbif.org/v1/dataset/search",
        description: "Global Biodiversity Information Facility occurrence and dataset APIs.",
        zero_key: true,
        protocol: "gbif-rest",
    },
    ExtendedDatasetCatalog {
        id: "aws-open-data",
        name: "AWS Open Data",
        portal_url: "https://registry.opendata.aws/",
        api_url: "https://raw.githubusercontent.com/awslabs/open-data-registry/main/datasets/",
        description: "Registry of Open Data on AWS (public S3 datasets and YAML metadata).",
        zero_key: true,
        protocol: "yaml",
    },
    ExtendedDatasetCatalog {
        id: "open-africa",
        name: "OpenAFRICA",
        portal_url: "https://open.africa/",
        api_url: "https://open.africa/api/3/action/package_search",
        description: "Independent open data platform hosting African civic and research datasets (CKAN).",
        zero_key: true,
        protocol: "ckan",
    },
];

/// Compact dataset hit parsed from extended catalog JSON payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtendedDatasetHit {
    /// Catalog ID (`data-europa-eu`, `gbif`, `aws-open-data`, `open-africa`).
    pub catalog_id: String,
    /// Dataset identifier.
    pub id: String,
    /// Dataset title.
    pub title: String,
    /// Short description.
    pub description: String,
    /// Canonical landing or download URL.
    pub url: String,
    /// License string when reported.
    pub license: Option<String>,
}

/// Returns all curated extended zero-key dataset catalog descriptors.
#[must_use]
#[optimize(size)]
pub const fn curated_extended_dataset_catalogs() -> &'static [ExtendedDatasetCatalog] {
    EXTENDED_DATASET_CATALOGS
}

fn encode_query(raw: &str) -> String {
    url::form_urlencoded::byte_serialize(raw.trim().as_bytes()).collect()
}

/// Builds a zero-key `data.europa.eu` hub search URL.
#[must_use]
pub fn data_europa_search_url(query: &str, limit: usize) -> String {
    let q = encode_query(query);
    let size = limit.clamp(1, 50);
    format!("https://data.europa.eu/api/hub/search/search?q={q}&filter=dataset&limit={size}")
}

/// Builds a zero-key GBIF dataset search URL.
#[must_use]
pub fn gbif_dataset_search_url(query: &str, limit: usize) -> String {
    let q = encode_query(query);
    let size = limit.clamp(1, 100);
    format!("https://api.gbif.org/v1/dataset/search?q={q}&limit={size}")
}

/// Builds a zero-key GBIF species occurrence search URL.
#[must_use]
pub fn gbif_occurrence_search_url(query: &str, limit: usize) -> String {
    let q = encode_query(query);
    let size = limit.clamp(1, 100);
    format!("https://api.gbif.org/v1/occurrence/search?q={q}&limit={size}")
}

/// Builds the AWS Open Data registry URL for a query or dataset slug.
#[must_use]
pub fn aws_open_data_registry_url(query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return "https://registry.opendata.aws/".to_string();
    }
    let q = encode_query(trimmed);
    format!("https://registry.opendata.aws/?search={q}")
}

/// Builds the raw YAML metadata URL in `awslabs/open-data-registry` for a dataset slug.
#[must_use]
pub fn aws_open_data_metadata_url(slug: &str) -> String {
    let clean = slug.trim().trim_end_matches(".yaml").trim_matches('/');
    format!(
        "https://raw.githubusercontent.com/awslabs/open-data-registry/main/datasets/{clean}.yaml"
    )
}

/// Builds a zero-key OpenAFRICA CKAN `package_search` URL.
#[must_use]
pub fn open_africa_search_url(query: &str, limit: usize) -> String {
    let q = encode_query(query);
    let rows = limit.clamp(1, 100);
    format!("https://open.africa/api/3/action/package_search?q={q}&rows={rows}")
}

/// Parses a `data.europa.eu` hub search JSON payload into compact hits.
#[must_use]
pub fn parse_data_europa_json(value: &Value, limit: usize) -> Vec<ExtendedDatasetHit> {
    let items = value
        .pointer("/result/results")
        .or_else(|| value.get("results"))
        .and_then(Value::as_array);
    let Some(items) = items else {
        return Vec::new();
    };
    let cap = limit.max(1);
    items
        .iter()
        .take(cap)
        .filter_map(|item| {
            let id = item.get("id").and_then(Value::as_str)?.to_string();
            let title = localized_str(item.get("title")).unwrap_or_else(|| id.clone());
            let description = localized_str(item.get("description")).unwrap_or_default();
            let url = format!("https://data.europa.eu/data/datasets/{id}");
            let license = item
                .pointer("/license/id")
                .or_else(|| item.get("license"))
                .and_then(Value::as_str)
                .map(str::to_string);
            Some(ExtendedDatasetHit {
                catalog_id: "data-europa-eu".to_string(),
                id,
                title,
                description,
                url,
                license,
            })
        })
        .collect()
}

/// Parses a GBIF `/v1/dataset/search` JSON response into compact hits.
#[must_use]
pub fn parse_gbif_datasets_json(value: &Value, limit: usize) -> Vec<ExtendedDatasetHit> {
    let Some(items) = value.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let cap = limit.max(1);
    items
        .iter()
        .take(cap)
        .filter_map(|item| {
            let key = item.get("key").and_then(Value::as_str)?.to_string();
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(&key)
                .to_string();
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let license = item
                .get("license")
                .and_then(Value::as_str)
                .map(str::to_string);
            let url = format!("https://www.gbif.org/dataset/{key}");
            Some(ExtendedDatasetHit {
                catalog_id: "gbif".to_string(),
                id: key,
                title,
                description,
                url,
                license,
            })
        })
        .collect()
}

/// Parses an OpenAFRICA (CKAN v3) `package_search` JSON response into compact hits.
#[must_use]
pub fn parse_open_africa_json(value: &Value, limit: usize) -> Vec<ExtendedDatasetHit> {
    let Some(items) = value.pointer("/result/results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let cap = limit.max(1);
    items
        .iter()
        .take(cap)
        .filter_map(|item| {
            let id = item
                .get("name")
                .or_else(|| item.get("id"))
                .and_then(Value::as_str)?
                .to_string();
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_string();
            let description = item
                .get("notes")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let license = item
                .get("license_id")
                .or_else(|| item.get("license_title"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let url = format!("https://open.africa/dataset/{id}");
            Some(ExtendedDatasetHit {
                catalog_id: "open-africa".to_string(),
                id,
                title,
                description,
                url,
                license,
            })
        })
        .collect()
}

/// Normalized dataset metadata profile inspired by Amundsen table/resource discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetMetadataProfile {
    /// Dataset slug or identifier.
    pub id: String,
    /// Human-readable title.
    pub title: String,
    /// Owning organization or maintainer when reported.
    pub owner: Option<String>,
    /// Reported license identifier.
    pub license: Option<String>,
    /// Deduplicated lowercase tags for search/faceting.
    pub tags: Vec<String>,
    /// Distinct resource formats (e.g. `csv`, `json`, `parquet`).
    pub formats: Vec<String>,
}

/// Extracts a normalized [`DatasetMetadataProfile`] from a CKAN package object.
#[must_use]
#[optimize(size)]
pub fn extract_metadata_profile_from_ckan(item: &Value) -> Option<DatasetMetadataProfile> {
    let id = item
        .get("name")
        .or_else(|| item.get("id"))
        .and_then(Value::as_str)?
        .trim();
    if id.is_empty() {
        return None;
    }
    let title = item
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(id)
        .to_string();
    let owner = item
        .pointer("/organization/title")
        .or_else(|| item.pointer("/organization/name"))
        .or_else(|| item.get("maintainer"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let license = item
        .get("license_id")
        .or_else(|| item.get("license_title"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut tags: Vec<String> = item
        .get("tags")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    t.get("name")
                        .or_else(|| t.get("display_name"))
                        .and_then(Value::as_str)
                })
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    tags.sort();
    tags.dedup();

    let mut formats: Vec<String> = item
        .get("resources")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r.get("format").and_then(Value::as_str))
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    formats.sort();
    formats.dedup();

    Some(DatasetMetadataProfile {
        id: id.to_string(),
        title,
        owner,
        license,
        tags,
        formats,
    })
}

fn localized_str(val: Option<&Value>) -> Option<String> {
    let v = val?;
    if let Some(s) = v.as_str() {
        return Some(s.to_string());
    }
    if let Some(obj) = v.as_object() {
        if let Some(en) = obj.get("en").and_then(Value::as_str) {
            return Some(en.to_string());
        }
        return obj.values().find_map(Value::as_str).map(str::to_string);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn catalogs_are_zero_key_and_https() {
        let all = curated_extended_dataset_catalogs();
        assert_eq!(all.len(), 4);
        assert!(all.iter().all(|c| c.zero_key));
        assert!(
            all.iter()
                .all(|c| c.portal_url.starts_with("https://") && c.api_url.starts_with("https://"))
        );
    }

    #[test]
    fn builds_urls_for_all_four_catalogs() {
        assert_eq!(
            data_europa_search_url("air quality", 10),
            "https://data.europa.eu/api/hub/search/search?q=air+quality&filter=dataset&limit=10"
        );
        assert_eq!(
            gbif_dataset_search_url("birds", 5),
            "https://api.gbif.org/v1/dataset/search?q=birds&limit=5"
        );
        assert_eq!(
            gbif_occurrence_search_url("puma concolor", 5),
            "https://api.gbif.org/v1/occurrence/search?q=puma+concolor&limit=5"
        );
        assert_eq!(
            aws_open_data_registry_url("landsat"),
            "https://registry.opendata.aws/?search=landsat"
        );
        assert_eq!(
            aws_open_data_metadata_url("noaa-goes16"),
            "https://raw.githubusercontent.com/awslabs/open-data-registry/main/datasets/noaa-goes16.yaml"
        );
        assert_eq!(
            open_africa_search_url("census", 10),
            "https://open.africa/api/3/action/package_search?q=census&rows=10"
        );
    }

    #[test]
    fn parses_europa_gbif_and_open_africa_payloads() {
        let eu = json!({
            "result": {
                "results": [{
                    "id": "eu-air-1",
                    "title": { "en": "EU Air Quality" },
                    "description": { "de": "Luftdaten", "en": "Air quality stations" },
                    "license": { "id": "cc-by-4.0" }
                }]
            }
        });
        let eu_hits = parse_data_europa_json(&eu, 5);
        assert_eq!(eu_hits.len(), 1);
        assert_eq!(eu_hits[0].title, "EU Air Quality");
        assert_eq!(eu_hits[0].license.as_deref(), Some("cc-by-4.0"));

        let gbif = json!({
            "results": [{
                "key": "abc-123",
                "title": "Alpine Flora",
                "description": "Botanical observations",
                "license": "CC0_1_0"
            }]
        });
        let gbif_hits = parse_gbif_datasets_json(&gbif, 5);
        assert_eq!(gbif_hits.len(), 1);
        assert_eq!(gbif_hits[0].url, "https://www.gbif.org/dataset/abc-123");

        let africa = json!({
            "result": {
                "results": [{
                    "name": "kenya-census",
                    "title": "Kenya Census",
                    "notes": "Population counts",
                    "license_id": "cc-by"
                }]
            }
        });
        let af_hits = parse_open_africa_json(&africa, 5);
        assert_eq!(af_hits.len(), 1);
        assert_eq!(af_hits[0].url, "https://open.africa/dataset/kenya-census");
    }

    #[test]
    fn extracts_amundsen_style_metadata_profile_from_ckan() {
        let pkg = json!({
            "name": "city-transit",
            "title": "City Transit GTFS",
            "organization": { "title": "Transit Authority" },
            "license_id": "cc-by-4.0",
            "tags": [{ "name": "Transit" }, { "name": "GTFS" }, { "name": "transit" }],
            "resources": [{ "format": "CSV" }, { "format": "JSON" }, { "format": "csv" }]
        });
        let profile = extract_metadata_profile_from_ckan(&pkg).expect("valid profile");
        assert_eq!(profile.id, "city-transit");
        assert_eq!(profile.owner.as_deref(), Some("Transit Authority"));
        assert_eq!(profile.license.as_deref(), Some("cc-by-4.0"));
        assert_eq!(profile.tags, vec!["gtfs", "transit"]);
        assert_eq!(profile.formats, vec!["csv", "json"]);
        assert!(extract_metadata_profile_from_ckan(&json!({})).is_none());
    }
}

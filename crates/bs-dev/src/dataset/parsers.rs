//! Pure JSON/CSV parsers for the 6 open dataset discovery adapters.

use serde_json::Value;

use super::{DatasetEntry, DatasetSource};

/// Extracts a normalized license string from Hugging Face `tags` or `cardData.license`.
fn extract_hf_license(item: &Value) -> Option<String> {
    if let Some(tags) = item["tags"].as_array() {
        for tag in tags.iter().filter_map(Value::as_str) {
            if let Some(lic) = tag.strip_prefix("license:") {
                let trimmed = lic.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    let card_lic = &item["cardData"]["license"];
    if let Some(s) = card_lic.as_str().map(str::trim).filter(|s| !s.is_empty()) {
        return Some(s.to_string());
    }
    if let Some(arr) = card_lic.as_array() {
        if let Some(s) = arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .find(|s| !s.is_empty())
        {
            return Some(s.to_string());
        }
    }
    None
}

/// Extracts an arXiv paper URL (`https://arxiv.org/abs/<id>`) from Hugging Face `tags`.
#[must_use]
pub fn extract_hf_paper_url(tags: &[String]) -> Option<String> {
    tags.iter().find_map(|tag| {
        let id = tag.strip_prefix("arxiv:")?.trim();
        if id.is_empty() {
            None
        } else {
            Some(format!("https://arxiv.org/abs/{id}"))
        }
    })
}

/// Parses Hugging Face Datasets API response (`/api/datasets?search=...`).
#[must_use]
pub fn parse_huggingface(json: &Value, limit: usize) -> Vec<DatasetEntry> {
    json.as_array()
        .map(|arr| {
            arr.iter()
                .take(limit)
                .filter_map(|item| {
                    let id = item["id"].as_str()?;
                    let license = extract_hf_license(item);
                    let mut tags: Vec<String> = Vec::new();
                    if let Some(raw_tags) = item["tags"].as_array() {
                        for tag in raw_tags.iter().filter_map(Value::as_str) {
                            if tag.starts_with("arxiv:") || tag.starts_with("license:") {
                                if !tags.iter().any(|t| t == tag) {
                                    tags.push(tag.to_string());
                                }
                            } else if tags.len() < 8 {
                                tags.push(tag.to_string());
                            }
                        }
                    }
                    Some(DatasetEntry {
                        source: DatasetSource::HuggingFace,
                        id: id.to_string(),
                        title: id.to_string(),
                        description: item["description"].as_str().unwrap_or("").to_string(),
                        url: format!("https://huggingface.co/datasets/{id}"),
                        downloads: item["downloads"].as_u64(),
                        license,
                        updated: item["lastModified"].as_str().map(ToString::to_string),
                        tags,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parses Zenodo records API response (`/api/records?type=dataset&q=...`).
#[must_use]
pub fn parse_zenodo(json: &Value, limit: usize) -> Vec<DatasetEntry> {
    json["hits"]["hits"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(limit)
                .filter_map(|hit| {
                    let id = hit["id"]
                        .as_u64()
                        .map(|n| n.to_string())
                        .or_else(|| hit["id"].as_str().map(ToString::to_string))?;
                    let meta = &hit["metadata"];
                    let title = meta["title"].as_str().unwrap_or(&id).to_string();
                    let url = hit["links"]["html"]
                        .as_str()
                        .or_else(|| hit["links"]["self"].as_str())
                        .map(ToString::to_string)
                        .unwrap_or_else(|| format!("https://zenodo.org/records/{id}"));
                    let tags = meta["keywords"]
                        .as_array()
                        .map(|k| {
                            k.iter()
                                .filter_map(Value::as_str)
                                .take(8)
                                .map(ToString::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(DatasetEntry {
                        source: DatasetSource::Zenodo,
                        id,
                        title,
                        description: meta["description"].as_str().unwrap_or("").to_string(),
                        url,
                        downloads: hit["stats"]["downloads"].as_u64(),
                        license: meta["license"]["id"].as_str().map(ToString::to_string),
                        updated: hit["updated"].as_str().map(ToString::to_string),
                        tags,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parses OpenML dataset list JSON response (`/api/v1/json/data/list/...`).
#[must_use]
pub fn parse_openml(json: &Value, limit: usize) -> Vec<DatasetEntry> {
    json["data"]["dataset"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(limit)
                .filter_map(|item| {
                    let did = item["did"]
                        .as_u64()
                        .map(|n| n.to_string())
                        .or_else(|| item["did"].as_str().map(ToString::to_string))?;
                    let name = item["name"].as_str().unwrap_or(&did).to_string();
                    let format = item["format"].as_str().unwrap_or("");
                    let tags = if format.is_empty() {
                        Vec::new()
                    } else {
                        vec![format.to_string()]
                    };
                    Some(DatasetEntry {
                        source: DatasetSource::OpenMl,
                        id: did.clone(),
                        title: name,
                        description: item["status"].as_str().unwrap_or("").to_string(),
                        url: format!("https://www.openml.org/d/{did}"),
                        downloads: None,
                        license: None,
                        updated: None,
                        tags,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parses World Bank v2 indicator JSON response (`[metadata, [indicators...]]`)
/// and filters indicators by `query` terms.
#[must_use]
pub fn parse_world_bank(json: &Value, query: &str, limit: usize) -> Vec<DatasetEntry> {
    let Some(items) = json
        .as_array()
        .and_then(|arr| arr.get(1))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let terms = lower_terms(query);

    items
        .iter()
        .filter_map(|item| {
            let id = item["id"].as_str()?;
            let name = item["name"].as_str().unwrap_or(id);
            let note = item["sourceNote"].as_str().unwrap_or("");
            if !terms.is_empty() && !matches_any(name, note, id, &terms) {
                return None;
            }
            let tags = item["topics"]
                .as_array()
                .map(|t| {
                    t.iter()
                        .filter_map(|v| v["value"].as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .take(6)
                        .map(ToString::to_string)
                        .collect()
                })
                .unwrap_or_default();
            Some(DatasetEntry {
                source: DatasetSource::WorldBank,
                id: id.to_string(),
                title: name.to_string(),
                description: note.to_string(),
                url: format!("https://data.worldbank.org/indicator/{id}"),
                downloads: None,
                license: Some("CC-BY-4.0".to_string()),
                updated: None,
                tags,
            })
        })
        .take(limit)
        .collect()
}

/// Parses the Our World in Data live search API JSON response (`/api/search`).
#[must_use]
pub fn parse_owid_search(json: &Value, limit: usize) -> Vec<DatasetEntry> {
    json["results"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(limit)
                .filter_map(|item| {
                    let slug = item["slug"].as_str().or_else(|| item["title"].as_str())?;
                    let title = item["title"].as_str().unwrap_or(slug).to_string();
                    let url = item["url"]
                        .as_str()
                        .map(ToString::to_string)
                        .unwrap_or_else(|| format!("https://ourworldindata.org/grapher/{slug}"));
                    let tags = item["type"]
                        .as_str()
                        .map(|t| vec![t.to_string()])
                        .unwrap_or_default();
                    Some(DatasetEntry {
                        source: DatasetSource::OurWorldInData,
                        id: slug.to_string(),
                        title,
                        description: item["subtitle"].as_str().unwrap_or("").to_string(),
                        url,
                        downloads: None,
                        license: Some("CC-BY-4.0".to_string()),
                        updated: item["updatedAt"].as_str().map(ToString::to_string),
                        tags,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parses an Our World in Data raw CSV catalog and filters rows by `query` terms.
/// Supports RFC-4180 quoted CSV fields (including embedded commas, doubled quotes, and newlines)
/// with flexible header names (`title`/`name`, `url`/`path`, `description`, `tags`).
#[must_use]
pub fn parse_owid_csv(csv: &str, query: &str, limit: usize) -> Vec<DatasetEntry> {
    let cleaned = csv.strip_prefix('\u{feff}').unwrap_or(csv);
    let mut rows = parse_csv_records(cleaned).into_iter();
    let Some(header_row) = rows.next() else {
        return Vec::new();
    };
    let headers: Vec<String> = header_row
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let col = |names: &[&str]| headers.iter().position(|h| names.contains(&h.as_str()));
    let title_idx = col(&["title", "name", "dataset", "slug"]).unwrap_or(0);
    let url_idx = col(&["url", "path", "csv_url", "raw_url"]);
    let desc_idx = col(&["description", "summary", "subtitle"]);
    let tags_idx = col(&["tags", "categories", "channel"]);

    let terms = lower_terms(query);
    let mut out = Vec::new();

    for cols in rows {
        let Some(title) = cols
            .get(title_idx)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let description = desc_idx
            .and_then(|i| cols.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let raw_url = url_idx
            .and_then(|i| cols.get(i))
            .map(|s| s.trim())
            .unwrap_or("");
        if !terms.is_empty() && !matches_any(title, &description, raw_url, &terms) {
            continue;
        }
        let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
            raw_url.to_string()
        } else if !raw_url.is_empty() {
            format!(
                "https://raw.githubusercontent.com/owid/owid-datasets/master/{}",
                raw_url.trim_start_matches('/')
            )
        } else {
            format!(
                "https://ourworldindata.org/search?q={}",
                url::form_urlencoded::byte_serialize(title.as_bytes()).collect::<String>()
            )
        };
        let tags = tags_idx
            .and_then(|i| cols.get(i))
            .map(|s| {
                s.split([';', '|', ','])
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .take(6)
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default();
        out.push(DatasetEntry {
            source: DatasetSource::OurWorldInData,
            id: title.to_string(),
            title: title.to_string(),
            description,
            url,
            downloads: None,
            license: Some("CC-BY-4.0".to_string()),
            updated: None,
            tags,
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// Parses Data.gov CKAN `package_search` JSON response.
#[must_use]
pub fn parse_data_gov(json: &Value, limit: usize) -> Vec<DatasetEntry> {
    json["result"]["results"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(limit)
                .filter_map(|item| {
                    let name = item["name"].as_str()?;
                    let title = item["title"].as_str().unwrap_or(name).to_string();
                    let tags = item["tags"]
                        .as_array()
                        .map(|t| {
                            t.iter()
                                .filter_map(|v| {
                                    v["display_name"].as_str().or_else(|| v["name"].as_str())
                                })
                                .take(8)
                                .map(ToString::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(DatasetEntry {
                        source: DatasetSource::DataGov,
                        id: name.to_string(),
                        title,
                        description: item["notes"].as_str().unwrap_or("").to_string(),
                        url: format!("https://catalog.data.gov/dataset/{name}"),
                        downloads: None,
                        license: item["license_title"].as_str().map(ToString::to_string),
                        updated: item["metadata_modified"].as_str().map(ToString::to_string),
                        tags,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parses Data.gov Catalog API v4 `/v4/search` JSON response.
#[must_use]
pub fn parse_data_gov_v4(json: &Value, limit: usize) -> Vec<DatasetEntry> {
    json["results"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(limit)
                .filter_map(|item| {
                    let slug = item["slug"].as_str().or_else(|| item["id"].as_str())?;
                    let title = item["title"].as_str().unwrap_or(slug).to_string();
                    let dcat = &item["dcat"];
                    let url = dcat["landingPage"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string)
                        .unwrap_or_else(|| format!("https://catalog.data.gov/dataset/{slug}"));
                    let updated = dcat["modified"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string);
                    let mut tags: Vec<String> = item["keyword"]
                        .as_array()
                        .map(|k| {
                            k.iter()
                                .filter_map(Value::as_str)
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .take(8)
                                .map(ToString::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(org) = item["organization"]["name"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        && !tags.iter().any(|t| t.eq_ignore_ascii_case(org))
                    {
                        tags.push(org.to_string());
                    }
                    Some(DatasetEntry {
                        source: DatasetSource::DataGov,
                        id: slug.to_string(),
                        title,
                        description: item["description"].as_str().unwrap_or("").to_string(),
                        url,
                        downloads: None,
                        license: dcat["license"]
                            .as_str()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(ToString::to_string),
                        updated,
                        tags,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn lower_terms(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .filter(|s| s.chars().count() >= 2)
        .map(str::to_lowercase)
        .collect()
}

fn matches_any(title: &str, desc: &str, id: &str, terms: &[String]) -> bool {
    let haystack = format!("{title} {desc} {id}").to_lowercase();
    terms.iter().any(|t| haystack.contains(t.as_str()))
}

fn parse_csv_records(csv: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = csv.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                row.push(std::mem::take(&mut cur));
            }
            '\r' if !in_quotes => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(std::mem::take(&mut cur));
                if row.iter().any(|f| !f.trim().is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            '\n' if !in_quotes => {
                row.push(std::mem::take(&mut cur));
                if row.iter().any(|f| !f.trim().is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() || !row.is_empty() {
        row.push(cur);
        if row.iter().any(|f| !f.trim().is_empty()) {
            rows.push(row);
        }
    }
    rows
}

#![forbid(unsafe_code)]
//! Wikidata zero-key entity disambiguation adapter (`wbsearchentities`).

use bs_core::traits::{SearchHit, SearchInfobox};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

use crate::{engines::EngineOutput, format::clean_snippet};

/// Builds the Wikidata `wbsearchentities` JSON API URL.
#[must_use]
pub fn wikidata_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!(
        "https://www.wikidata.org/w/api.php?action=wbsearchentities&search={encoded}&language=en&format=json&limit=5"
    )
}

#[derive(Debug, Deserialize)]
struct WikidataResponse {
    #[serde(default)]
    search: Vec<WikidataItem>,
}

#[derive(Debug, Deserialize)]
struct WikidataItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    concepturi: String,
}

/// Parses Wikidata `wbsearchentities` JSON into [`SearchHit`] entries and a lead infobox.
#[must_use]
pub fn parse_wikidata_json(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(parsed) = serde_json::from_slice::<WikidataResponse>(body) else {
        return out;
    };

    for (idx, item) in parsed.search.into_iter().enumerate() {
        let id = item.id.trim();
        let label = clean_snippet(&item.label);
        if id.is_empty() || label.is_empty() {
            continue;
        }
        let url =
            if item.concepturi.starts_with("https://") || item.concepturi.starts_with("http://") {
                item.concepturi
            } else {
                format!("https://www.wikidata.org/wiki/{id}")
            };
        let description = clean_snippet(&item.description);
        if idx == 0 && !description.is_empty() {
            out.infoboxes.push(SearchInfobox {
                title: format!("{label} ({id})"),
                content: description.clone(),
            });
        }
        out.hits.push(SearchHit {
            title: format!("{label} ({id}) - Wikidata"),
            url,
            snippet: description,
            engine: "wikidata".to_string(),
            score: 0.0,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wikidata_json() {
        let json = br#"{
          "search": [
            {
              "id": "Q575650",
              "label": "Rust",
              "description": "multi-paradigm programming language",
              "concepturi": "https://www.wikidata.org/entity/Q575650"
            }
          ]
        }"#;
        let out = parse_wikidata_json(json);
        assert_eq!(out.hits.len(), 1);
        assert_eq!(out.infoboxes.len(), 1);
        assert_eq!(out.hits[0].engine, "wikidata");
        assert!(out.hits[0].title.contains("Q575650"));
    }
}

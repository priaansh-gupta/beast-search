#![forbid(unsafe_code)]
//! Wikipedia MediaWiki search and summary adapter for hits and infoboxes.

use std::collections::BTreeMap;

use bs_core::traits::{SearchHit, SearchInfobox};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

use crate::{engines::EngineOutput, format::clean_snippet};

/// Builds the Wikipedia MediaWiki `generator=search` + intro extract API URL.
#[must_use]
pub fn wikipedia_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!(
        "https://en.wikipedia.org/w/api.php?action=query&generator=search&gsrsearch={encoded}&gsrlimit=3&prop=extracts|info&exintro=1&explaintext=1&exsentences=2&inprop=url&format=json"
    )
}

#[derive(Debug, Deserialize)]
struct WikiApiResponse {
    query: Option<WikiQueryBlock>,
}

#[derive(Debug, Deserialize)]
struct WikiQueryBlock {
    #[serde(default)]
    pages: BTreeMap<String, WikiPage>,
}

#[derive(Debug, Deserialize)]
struct WikiPage {
    #[serde(default)]
    index: usize,
    #[serde(default)]
    title: String,
    #[serde(default)]
    fullurl: String,
    #[serde(default)]
    extract: String,
}

/// Parses Wikipedia `generator=search` JSON into ranked hits and a lead infobox.
#[must_use]
pub fn parse_wikipedia_json(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(parsed) = serde_json::from_slice::<WikiApiResponse>(body) else {
        return out;
    };
    let Some(query) = parsed.query else {
        return out;
    };

    let mut pages: Vec<WikiPage> = query.pages.into_values().collect();
    pages.sort_by_key(|p| p.index);

    for (idx, page) in pages.into_iter().enumerate() {
        let title = clean_snippet(&page.title);
        if title.is_empty() {
            continue;
        }
        let url = if page.fullurl.starts_with("http://") || page.fullurl.starts_with("https://") {
            page.fullurl
        } else {
            let slug = title.replace(' ', "_");
            let encoded: String = utf8_percent_encode(&slug, NON_ALPHANUMERIC).collect();
            format!("https://en.wikipedia.org/wiki/{encoded}")
        };
        let snippet = clean_snippet(&page.extract);
        if idx == 0 && !snippet.is_empty() {
            out.infoboxes.push(SearchInfobox {
                title: title.clone(),
                content: snippet.clone(),
            });
        }
        out.hits.push(SearchHit {
            title: format!("{title} - Wikipedia"),
            url,
            snippet,
            engine: "wikipedia".to_string(),
            score: 0.0,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wikipedia_generator_search_json() {
        let json = br#"{
          "query": {
            "pages": {
              "29414838": {
                "index": 1,
                "title": "Rust (programming language)",
                "fullurl": "https://en.wikipedia.org/wiki/Rust_(programming_language)",
                "extract": "Rust is a general-purpose programming language."
              },
              "100": {
                "index": 2,
                "title": "Rust",
                "fullurl": "https://en.wikipedia.org/wiki/Rust",
                "extract": "Rust is an iron oxide."
              }
            }
          }
        }"#;

        let out = parse_wikipedia_json(json);
        assert_eq!(out.hits.len(), 2);
        assert_eq!(out.hits[0].title, "Rust (programming language) - Wikipedia");
        assert_eq!(out.infoboxes.len(), 1);
        assert_eq!(out.infoboxes[0].title, "Rust (programming language)");
    }
}

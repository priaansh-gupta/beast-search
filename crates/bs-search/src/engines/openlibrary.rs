#![forbid(unsafe_code)]
//! Open Library public zero-key JSON search adapter (`openlibrary.org/search.json`).

use bs_core::traits::SearchHit;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

use crate::{engines::EngineOutput, format::clean_snippet};

/// Builds the Open Library `search.json` query URL.
#[must_use]
pub fn openlibrary_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://openlibrary.org/search.json?q={encoded}&limit=10")
}

#[derive(Debug, Deserialize)]
struct OpenLibraryResponse {
    #[serde(default)]
    docs: Vec<OpenLibraryDoc>,
}

#[derive(Debug, Deserialize)]
struct OpenLibraryDoc {
    #[serde(default)]
    key: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    author_name: Vec<String>,
    first_publish_year: Option<i64>,
}

/// Parses Open Library `search.json` into [`SearchHit`] entries.
#[must_use]
pub fn parse_openlibrary_json(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(parsed) = serde_json::from_slice::<OpenLibraryResponse>(body) else {
        return out;
    };
    for doc in parsed.docs {
        let title = clean_snippet(&doc.title);
        if title.is_empty() || doc.key.trim().is_empty() {
            continue;
        }
        let author = if doc.author_name.is_empty() {
            String::new()
        } else {
            format!(" by {}", doc.author_name.join(", "))
        };
        let year = doc
            .first_publish_year
            .map(|y| format!(" ({y})"))
            .unwrap_or_default();
        let path = if doc.key.starts_with('/') {
            doc.key.clone()
        } else {
            format!("/{}", doc.key)
        };
        out.hits.push(SearchHit {
            title: format!("{title} - Open Library"),
            url: format!("https://openlibrary.org{path}"),
            snippet: format!("Book{author}{year}"),
            engine: "openlibrary".to_string(),
            score: 0.0,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_openlibrary_search_json() {
        let json = br#"{
          "docs": [
            {
              "key": "/works/OL123W",
              "title": "The Rust Programming Language",
              "author_name": ["Steve Klabnik", "Carol Nichols"],
              "first_publish_year": 2018
            }
          ]
        }"#;
        let out = parse_openlibrary_json(json);
        assert_eq!(out.hits.len(), 1);
        assert_eq!(out.hits[0].engine, "openlibrary");
        assert_eq!(out.hits[0].url, "https://openlibrary.org/works/OL123W");
        assert!(out.hits[0].snippet.contains("2018"));
    }
}

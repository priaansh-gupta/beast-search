#![forbid(unsafe_code)]
//! Marginalia Search v2 JSON API adapter (`api2.marginalia-search.com`).
//!
//! Uses the official public zero-key `API-Key: public` header by default (or an
//! optional user override via `MARGINALIA_API_KEY` / `bs auth`). HTTP 503 when the
//! shared public pool saturates trips the existing engine circuit breaker.

use bs_core::traits::SearchHit;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

use crate::{engines::EngineOutput, format::clean_snippet};

/// Official Marginalia v2 public API-Key header value.
pub const PUBLIC_API_KEY: &str = "public";

/// Builds the Marginalia Search v2 JSON endpoint URL.
#[must_use]
pub fn marginalia_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://api2.marginalia-search.com/search?query={encoded}&count=10")
}

/// Resolves the Marginalia API key: optional user env override, else `"public"`.
#[must_use]
pub fn marginalia_api_key() -> String {
    std::env::var("MARGINALIA_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| PUBLIC_API_KEY.to_string())
}

#[derive(Debug, Deserialize)]
struct MarginaliaResponse {
    #[serde(default)]
    results: Vec<MarginaliaResult>,
}

#[derive(Debug, Deserialize)]
struct MarginaliaResult {
    #[serde(default)]
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
}

/// Parses Marginalia Search v2 JSON into ranked [`SearchHit`] entries.
#[must_use]
pub fn parse_marginalia_json(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(parsed) = serde_json::from_slice::<MarginaliaResponse>(body) else {
        return out;
    };

    for item in parsed.results {
        if !(item.url.starts_with("https://") || item.url.starts_with("http://")) {
            continue;
        }
        let title = clean_snippet(&item.title);
        if title.is_empty() {
            continue;
        }
        let snippet = clean_snippet(&item.description);
        out.hits.push(SearchHit {
            title,
            url: item.url,
            snippet,
            engine: "marginalia".to_string(),
            score: 0.0,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_marginalia_v2_json() {
        let json = br#"{
          "results": [
            {
              "url": "https://indie.example.org/rust-notes",
              "title": "Minimalist Rust Notes",
              "description": "A small independent guide to zero-cost abstractions."
            },
            {
              "url": "ftp://invalid.example.org/file",
              "title": "Skip Me",
              "description": "Non-HTTP URL should be skipped."
            }
          ]
        }"#;
        let out = parse_marginalia_json(json);
        assert_eq!(out.hits.len(), 1);
        assert_eq!(out.hits[0].engine, "marginalia");
        assert_eq!(out.hits[0].title, "Minimalist Rust Notes");
    }

    #[test]
    fn builds_encoded_marginalia_url() {
        let url = marginalia_search_url("rust async guide");
        assert!(
            url.starts_with("https://api2.marginalia-search.com/search?query=rust%20async%20guide")
        );
    }
}

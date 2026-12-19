#![forbid(unsafe_code)]
//! Optional self-hosted SearXNG JSON API adapter (`BS_SEARXNG_URL`).

use bs_core::traits::{SearchHit, SearchInfobox};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use url::Url;

use crate::{engines::EngineOutput, format::clean_snippet};

/// Optional environment variable pointing to a user-provided SearXNG base URL.
pub const SEARXNG_URL_ENV: &str = "BS_SEARXNG_URL";

/// Reads and validates `BS_SEARXNG_URL` when set by the user.
///
/// Returns `None` when unset, empty, or not a valid `http://` / `https://` URL.
#[must_use]
pub fn configured_searxng_url() -> Option<String> {
    let raw = std::env::var(SEARXNG_URL_ENV).ok()?;
    normalize_searxng_base(&raw)
}

/// Normalizes a SearXNG base URL, stripping trailing slashes and validating scheme.
#[must_use]
pub fn normalize_searxng_base(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return None;
    }
    Some(trimmed.to_string())
}

/// Builds the SearXNG JSON search URL (`GET {base}/search?q=...&format=json`).
#[must_use]
pub fn searxng_search_url(base_url: &str, query: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("{base}/search?q={encoded}&format=json")
}

#[derive(Debug, Deserialize)]
struct SearxngResponse {
    #[serde(default)]
    results: Vec<SearxngResult>,
    #[serde(default)]
    answers: Vec<serde_json::Value>,
    #[serde(default)]
    infoboxes: Vec<SearxngInfobox>,
}

#[derive(Debug, Deserialize)]
struct SearxngResult {
    #[serde(default)]
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    content: String,
}

#[derive(Debug, Deserialize)]
struct SearxngInfobox {
    #[serde(default)]
    infobox: String,
    #[serde(default)]
    content: String,
}

/// Parses a SearXNG JSON API response into [`EngineOutput`].
#[must_use]
pub fn parse_searxng_json(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(parsed) = serde_json::from_slice::<SearxngResponse>(body) else {
        return out;
    };

    for raw_ans in parsed.answers {
        let text = match raw_ans {
            serde_json::Value::String(s) => s,
            serde_json::Value::Object(map) => map
                .get("answer")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string(),
            _ => continue,
        };
        let cleaned = clean_snippet(&text);
        if !cleaned.is_empty() {
            out.answers.push(cleaned);
        }
    }

    for ib in parsed.infoboxes {
        let content = clean_snippet(&ib.content);
        if !content.is_empty() {
            out.infoboxes.push(SearchInfobox {
                title: clean_snippet(&ib.infobox),
                content,
            });
        }
    }

    for item in parsed.results {
        if !(item.url.starts_with("http://") || item.url.starts_with("https://")) {
            continue;
        }
        out.hits.push(SearchHit {
            title: clean_snippet(&item.title),
            url: item.url,
            snippet: clean_snippet(&item.content),
            engine: "searxng".to_string(),
            score: 0.0,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses_searxng_json() {
        assert_eq!(
            normalize_searxng_base("https://searx.example.com/").as_deref(),
            Some("https://searx.example.com")
        );
        assert!(normalize_searxng_base("   ").is_none());
        assert!(normalize_searxng_base("ftp://searx.example.com").is_none());
        assert_eq!(
            searxng_search_url("https://searx.example.com/", "rust lang"),
            "https://searx.example.com/search?q=rust%20lang&format=json"
        );

        let body = br#"{
            "answers": ["42"],
            "infoboxes": [{"infobox": "Rust", "content": "Systems language."}],
            "results": [
                {"url": "https://www.rust-lang.org/", "title": "Rust", "content": "Empowering everyone."},
                {"url": "javascript:void(0)", "title": "Bad", "content": "Skip"}
            ]
        }"#;
        let out = parse_searxng_json(body);
        assert_eq!(out.answers, vec!["42"]);
        assert_eq!(out.infoboxes.len(), 1);
        assert_eq!(out.hits.len(), 1);
        assert_eq!(out.hits[0].engine, "searxng");
        assert_eq!(out.hits[0].url, "https://www.rust-lang.org/");
    }
}

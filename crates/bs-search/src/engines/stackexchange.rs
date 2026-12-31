#![forbid(unsafe_code)]
//! Stack Exchange public zero-key JSON search adapter (`api.stackexchange.com/2.3`).

use bs_core::traits::SearchHit;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

use crate::{engines::EngineOutput, format::clean_snippet};

/// Builds the Stack Overflow / Stack Exchange v2.3 `/search/advanced` JSON URL.
#[must_use]
pub fn stackexchange_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!(
        "https://api.stackexchange.com/2.3/search/advanced?order=desc&sort=relevance&q={encoded}&site=stackoverflow&pagesize=10"
    )
}

#[derive(Debug, Deserialize)]
struct StackResponse {
    #[serde(default)]
    items: Vec<StackItem>,
}

#[derive(Debug, Deserialize)]
struct StackItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    link: String,
    #[serde(default)]
    score: i64,
    #[serde(default)]
    answer_count: u64,
    #[serde(default)]
    is_answered: bool,
    #[serde(default)]
    tags: Vec<String>,
}

/// Parses Stack Exchange `/2.3/search/advanced` JSON into [`SearchHit`] entries.
#[must_use]
pub fn parse_stackexchange_json(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(parsed) = serde_json::from_slice::<StackResponse>(body) else {
        return out;
    };

    for item in parsed.items {
        if !(item.link.starts_with("https://") || item.link.starts_with("http://")) {
            continue;
        }
        let title = clean_snippet(&item.title);
        if title.is_empty() {
            continue;
        }
        let status = if item.is_answered { "answered" } else { "open" };
        let tags = if item.tags.is_empty() {
            String::new()
        } else {
            format!(" | tags: {}", item.tags.join(", "))
        };
        let snippet = format!(
            "score {} · {} answers ({status}){tags}",
            item.score, item.answer_count
        );
        out.hits.push(SearchHit {
            title,
            url: item.link,
            snippet,
            engine: "stackexchange".to_string(),
            score: 0.0,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stackexchange_json() {
        let json = br#"{
          "items": [
            {
              "title": "How to use async traits in Rust?",
              "link": "https://stackoverflow.com/questions/12345/async-traits-rust",
              "score": 42,
              "answer_count": 3,
              "is_answered": true,
              "tags": ["rust", "async-await"]
            }
          ]
        }"#;
        let out = parse_stackexchange_json(json);
        assert_eq!(out.hits.len(), 1);
        assert_eq!(out.hits[0].engine, "stackexchange");
        assert!(out.hits[0].snippet.contains("score 42"));
        assert!(out.hits[0].snippet.contains("answered"));
    }
}

#![forbid(unsafe_code)]
//! Internet Archive zero-key JSON search adapter (`archive.org/advancedsearch.php`).

use bs_core::traits::SearchHit;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

use crate::{engines::EngineOutput, format::clean_snippet};

/// Builds the Internet Archive `advancedsearch.php` JSON query URL.
#[must_use]
pub fn archive_org_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!(
        "https://archive.org/advancedsearch.php?q={encoded}&fl%5B%5D=identifier&fl%5B%5D=title&fl%5B%5D=description&fl%5B%5D=creator&fl%5B%5D=year&rows=10&page=1&output=json"
    )
}

#[derive(Debug, Deserialize)]
struct ArchiveResponse {
    response: Option<ArchiveResponseBody>,
}

#[derive(Debug, Deserialize)]
struct ArchiveResponseBody {
    #[serde(default)]
    docs: Vec<ArchiveDoc>,
}

#[derive(Debug, Deserialize)]
struct ArchiveDoc {
    #[serde(default)]
    identifier: String,
    title: Option<serde_json::Value>,
    description: Option<serde_json::Value>,
    year: Option<serde_json::Value>,
}

fn value_to_text(v: Option<&serde_json::Value>) -> String {
    match v {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// Parses Internet Archive `advancedsearch.php` JSON into [`SearchHit`] entries.
#[must_use]
pub fn parse_archive_org_json(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(parsed) = serde_json::from_slice::<ArchiveResponse>(body) else {
        return out;
    };
    let Some(resp) = parsed.response else {
        return out;
    };

    for doc in resp.docs {
        let id = doc.identifier.trim();
        if id.is_empty() {
            continue;
        }
        let title_raw = value_to_text(doc.title.as_ref());
        let title = clean_snippet(&title_raw);
        let display_title = if title.is_empty() {
            id.to_string()
        } else {
            title
        };
        let year = value_to_text(doc.year.as_ref());
        let desc = clean_snippet(&value_to_text(doc.description.as_ref()));
        let snippet = if !year.is_empty() && !desc.is_empty() {
            format!("({year}) {desc}")
        } else if !desc.is_empty() {
            desc
        } else if !year.is_empty() {
            format!("Published {year}")
        } else {
            "Internet Archive item".to_string()
        };
        let enc_id: String = utf8_percent_encode(id, NON_ALPHANUMERIC).collect();
        out.hits.push(SearchHit {
            title: display_title,
            url: format!("https://archive.org/details/{enc_id}"),
            snippet,
            engine: "archive_org".to_string(),
            score: 0.0,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_archive_org_json() {
        let json = br#"{
          "response": {
            "docs": [
              {
                "identifier": "the-rust-programming-language",
                "title": "The Rust Programming Language",
                "description": ["Official Rust book archive."],
                "year": 2024
              }
            ]
          }
        }"#;
        let out = parse_archive_org_json(json);
        assert_eq!(out.hits.len(), 1);
        assert_eq!(
            out.hits[0].url,
            "https://archive.org/details/the%2Drust%2Dprogramming%2Dlanguage"
        );
        assert!(out.hits[0].snippet.contains("2024"));
    }
}

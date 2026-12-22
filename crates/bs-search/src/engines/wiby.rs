#![forbid(unsafe_code)]
//! Wiby independent zero-key JSON web search adapter.

use bs_core::traits::SearchHit;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

use crate::{engines::EngineOutput, format::clean_snippet};

/// Builds the Wiby JSON search API URL for `query`.
#[must_use]
pub fn wiby_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://wiby.me/json/?q={encoded}")
}

#[derive(Debug, Deserialize)]
struct WibyItem {
    #[serde(rename = "URL", default)]
    url: String,
    #[serde(rename = "Title", default)]
    title: String,
    #[serde(rename = "Snippet", default)]
    snippet: String,
    #[serde(rename = "Description", default)]
    description: String,
}

fn decode_basic_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    input
        .replace("&#39;", "'")
        .replace("&#34;", "\"")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Parses a Wiby JSON array response into [`EngineOutput`].
#[must_use]
pub fn parse_wiby_json(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(items) = serde_json::from_slice::<Vec<WibyItem>>(body) else {
        return out;
    };

    for item in items {
        let url = item.url.trim().to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            continue;
        }
        let raw_title = decode_basic_entities(&item.title);
        let raw_snippet = if !item.description.trim().is_empty() {
            decode_basic_entities(&item.description)
        } else {
            decode_basic_entities(&item.snippet)
        };
        let title = clean_snippet(&raw_title);
        let snippet = clean_snippet(&raw_snippet);
        out.hits.push(SearchHit {
            title,
            url,
            snippet,
            engine: "wiby".to_string(),
            score: 0.0,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses_wiby_json() {
        assert_eq!(
            wiby_search_url("linux kernel"),
            "https://wiby.me/json/?q=linux%20kernel"
        );
        let json = br#"[
            {"URL":"https://www.kernel.org/","Title":"The Linux Kernel Archives","Snippet":"It&#39;s &#34;Linux&#34; &amp; friends.","Description":""},
            {"URL":"javascript:void(0)","Title":"Skip","Snippet":"","Description":""}
        ]"#;
        let out = parse_wiby_json(json);
        assert_eq!(out.hits.len(), 1);
        assert_eq!(out.hits[0].engine, "wiby");
        assert_eq!(out.hits[0].url, "https://www.kernel.org/");
        assert_eq!(out.hits[0].snippet, "It's \"Linux\" & friends.");
    }
}

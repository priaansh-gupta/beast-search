#![forbid(unsafe_code)]
//! DuckDuckGo HTML, Lite, and Instant Answer API adapters.

use bs_core::traits::{SearchHit, SearchInfobox};
use bs_extract::Selector;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

use crate::{engines::EngineOutput, format::clean_snippet, url_norm::unwrap_tracking_url};

/// Builds the DuckDuckGo HTML search URL for `query`.
#[must_use]
pub fn ddg_html_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://html.duckduckgo.com/html/?q={encoded}")
}

/// Endpoint URL for DuckDuckGo Lite POST form fallback.
pub const DDG_LITE_POST_URL: &str = "https://lite.duckduckgo.com/lite/";

/// Builds the DuckDuckGo Lite search URL for `query`.
#[must_use]
pub fn ddg_lite_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://lite.duckduckgo.com/lite/?q={encoded}")
}

/// Builds the `application/x-www-form-urlencoded` body for a DuckDuckGo Lite POST query.
#[must_use]
pub fn ddg_lite_form_body(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("q={encoded}")
}

/// Builds the DuckDuckGo Instant Answer JSON API URL for `query`.
#[must_use]
pub fn ddg_instant_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://api.duckduckgo.com/?q={encoded}&format=json&no_html=1&skip_disambig=1")
}

/// Parses DuckDuckGo HTML SERP (`html.duckduckgo.com/html/`) into [`SearchHit`]s.
#[must_use]
pub fn parse_ddg_html(html: &str, base_url: &str) -> Vec<SearchHit> {
    let sel = Selector::parse(html, base_url);
    let mut hits = Vec::new();

    let containers = sel
        .css(".web-result")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| sel.css(".result").ok());

    let Some(nodes) = containers else {
        return hits;
    };

    for node in nodes {
        let Ok(links) = node.css("a.result__a") else {
            continue;
        };
        let Some(link) = links.first() else {
            continue;
        };
        let Some(raw_href) = link.attr("href") else {
            continue;
        };
        let Some(url) = unwrap_tracking_url(raw_href, base_url) else {
            continue;
        };
        let title = clean_snippet(&link.all_text_spaced());
        let snippet = node
            .css(".result__snippet")
            .ok()
            .and_then(|v| v.first().map(|el| clean_snippet(&el.all_text_spaced())))
            .unwrap_or_default();

        hits.push(SearchHit {
            title,
            url,
            snippet,
            engine: "duckduckgo".to_string(),
            score: 0.0,
        });
    }

    hits
}

/// Parses DuckDuckGo Lite SERP (`lite.duckduckgo.com/lite/`) into [`SearchHit`]s.
#[must_use]
pub fn parse_ddg_lite(html: &str, base_url: &str) -> Vec<SearchHit> {
    let sel = Selector::parse(html, base_url);
    let Ok(links) = sel.css("a.result-link") else {
        return Vec::new();
    };
    let snippets = sel.css("td.result-snippet").unwrap_or_default();
    let mut hits = Vec::new();

    for (idx, link) in links.iter().enumerate() {
        let Some(raw_href) = link.attr("href") else {
            continue;
        };
        let Some(url) = unwrap_tracking_url(raw_href, base_url) else {
            continue;
        };
        let title = clean_snippet(&link.all_text_spaced());
        let snippet = snippets
            .get(idx)
            .map(|el| clean_snippet(&el.all_text_spaced()))
            .unwrap_or_default();

        hits.push(SearchHit {
            title,
            url,
            snippet,
            engine: "duckduckgo".to_string(),
            score: 0.0,
        });
    }

    hits
}

#[derive(Debug, Deserialize)]
struct DdgInstantResponse {
    #[serde(rename = "Answer", default)]
    answer: String,
    #[serde(rename = "Heading", default)]
    heading: String,
    #[serde(rename = "AbstractText", default)]
    abstract_text: String,
    #[serde(rename = "AbstractURL", default)]
    abstract_url: String,
    #[serde(rename = "Definition", default)]
    definition: String,
}

/// Parses DuckDuckGo Instant Answer API JSON into `answers`, `infoboxes`, and hits.
#[must_use]
pub fn parse_ddg_instant(body: &[u8]) -> EngineOutput {
    let mut out = EngineOutput::default();
    let Ok(parsed) = serde_json::from_slice::<DdgInstantResponse>(body) else {
        return out;
    };

    let answer = clean_snippet(&parsed.answer);
    if !answer.is_empty() {
        out.answers.push(answer);
    }

    let abstract_text = clean_snippet(&parsed.abstract_text);
    let definition = clean_snippet(&parsed.definition);
    let body_text = if !abstract_text.is_empty() {
        abstract_text
    } else {
        definition
    };

    if !body_text.is_empty() {
        let title = clean_snippet(&parsed.heading);
        out.infoboxes.push(SearchInfobox {
            title,
            content: body_text.clone(),
        });
        if parsed.abstract_url.starts_with("http://") || parsed.abstract_url.starts_with("https://")
        {
            out.hits.push(SearchHit {
                title: clean_snippet(&parsed.heading),
                url: parsed.abstract_url,
                snippet: body_text,
                engine: "ddg_instant".to_string(),
                score: 0.0,
            });
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ddg_html_and_unwraps_uddg() {
        let html = r#"
        <html><body>
          <div class="result results_links web-result">
            <a class="result__a" href="https://duckduckgo.com/l/?uddg=https%3A%2F%2Frust-lang.org%2F&rut=1">Rust Lang</a>
            <a class="result__snippet">Systems programming language.</a>
          </div>
          <div class="result results_links web-result">
            <a class="result__a" href="https://duckduckgo.com/y.js?ad_domain=ad.example">Ad</a>
            <a class="result__snippet">Sponsored</a>
          </div>
        </body></html>"#;

        let hits = parse_ddg_html(html, "https://html.duckduckgo.com/html/");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Rust Lang");
        assert_eq!(hits[0].url, "https://rust-lang.org/");
        assert_eq!(hits[0].snippet, "Systems programming language.");
    }

    #[test]
    fn parses_ddg_instant_json() {
        let json = br#"{"Answer":"42","Heading":"Rust","AbstractText":"Rust is a language.","AbstractURL":"https://en.wikipedia.org/wiki/Rust"}"#;
        let out = parse_ddg_instant(json);
        assert_eq!(out.answers, vec!["42"]);
        assert_eq!(out.infoboxes.len(), 1);
        assert_eq!(out.infoboxes[0].title, "Rust");
        assert_eq!(out.hits.len(), 1);
    }

    #[test]
    fn separates_glued_breadcrumbs_in_ddg_html() {
        let html = r#"
        <html><body>
          <div class="result results_links web-result">
            <a class="result__a" href="https://rust-lang.org/"><span>Rust</span><span>Lang</span></a>
            <a class="result__snippet"><span>Systems</span><span>programming</span> language.</a>
          </div>
        </body></html>"#;

        let hits = parse_ddg_html(html, "https://html.duckduckgo.com/html/");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Rust Lang");
        assert_eq!(hits[0].snippet, "Systems programming language.");
    }
}

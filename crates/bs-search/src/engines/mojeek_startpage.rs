#![forbid(unsafe_code)]
//! Startpage and Mojeek SERP HTML adapters.

use bs_core::traits::SearchHit;
use bs_extract::Selector;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::{format::clean_snippet, url_norm::unwrap_tracking_url};

/// Builds the Startpage search URL for `query`.
#[must_use]
pub fn startpage_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://www.startpage.com/sp/search?query={encoded}&cat=web")
}

/// Builds the Mojeek search URL for `query`.
#[must_use]
pub fn mojeek_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://www.mojeek.com/search?q={encoded}")
}

/// Parses Startpage SERP HTML (`.w-gl__result` / `.result`) into [`SearchHit`]s.
#[must_use]
pub fn parse_startpage_html(html: &str, base_url: &str) -> Vec<SearchHit> {
    let sel = Selector::parse(html, base_url);
    let containers = sel
        .css(".w-gl__result, div.result")
        .ok()
        .unwrap_or_default();

    let mut hits = Vec::new();
    for item in containers {
        let link = item
            .css("a.w-gl__result-title, h3 a, a.result-link")
            .ok()
            .and_then(|v| v.into_iter().next());
        let Some(link) = link else {
            continue;
        };
        let Some(raw_href) = link.attr("href") else {
            continue;
        };
        let Some(url) = unwrap_tracking_url(raw_href, base_url) else {
            continue;
        };
        let title = clean_snippet(&link.all_text_spaced());
        let snippet = item
            .css("p.w-gl__description, .description, p:not(.b_attribution):not(.tpcn):not(cite)")
            .ok()
            .and_then(|v| v.first().map(|el| clean_snippet(&el.all_text_spaced())))
            .unwrap_or_default();

        hits.push(SearchHit {
            title,
            url,
            snippet,
            engine: "startpage".to_string(),
            score: 0.0,
        });
    }
    hits
}

/// Parses Mojeek SERP HTML (`ul.results-standard li`) into [`SearchHit`]s.
#[must_use]
pub fn parse_mojeek_html(html: &str, base_url: &str) -> Vec<SearchHit> {
    let sel = Selector::parse(html, base_url);
    let containers = sel
        .css("ul.results-standard > li, .results-standard li")
        .ok()
        .unwrap_or_default();

    let mut hits = Vec::new();
    for item in containers {
        let link = item
            .css("a.title, h2 a")
            .ok()
            .and_then(|v| v.into_iter().next());
        let Some(link) = link else {
            continue;
        };
        let Some(raw_href) = link.attr("href") else {
            continue;
        };
        let Some(url) = unwrap_tracking_url(raw_href, base_url) else {
            continue;
        };
        let title = clean_snippet(&link.all_text_spaced());
        let snippet = item
            .css("p.s, p")
            .ok()
            .and_then(|v| v.first().map(|el| clean_snippet(&el.all_text_spaced())))
            .unwrap_or_default();

        hits.push(SearchHit {
            title,
            url,
            snippet,
            engine: "mojeek".to_string(),
            score: 0.0,
        });
    }
    hits
}

/// Diagnoses an empty Startpage/Mojeek HTTP 200 HTML response, distinguishing true
/// zero-result pages from possible DOM/selector drift or soft interstitials.
#[must_use]
pub fn diagnose_empty_html(engine: &str, html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let true_empty = lower.contains("no results found")
        || lower.contains("did not match any documents")
        || lower.contains("0 results")
        || lower.contains("we couldn't find any")
        || lower.contains("try different keywords");
    if true_empty {
        return "no results".to_string();
    }
    let body_len = html.len();
    if body_len < 1200 {
        return format!(
            "no results (possible soft interstitial or empty shell from {engine}: {body_len}B HTTP 200)"
        );
    }
    format!(
        "no results (possible selector drift from {engine}: {body_len}B HTTP 200 without block signature)"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_startpage_and_mojeek_serps() {
        let sp_html = r#"
        <div class="w-gl__result">
          <a class="w-gl__result-title" href="https://tokio.rs/">Tokio</a>
          <p class="w-gl__description">Async runtime for Rust.</p>
        </div>"#;
        let sp_hits = parse_startpage_html(sp_html, "https://www.startpage.com/sp/search");
        assert_eq!(sp_hits.len(), 1);
        assert_eq!(sp_hits[0].url, "https://tokio.rs/");

        let mj_html = r#"
        <ul class="results-standard"><li>
          <h2><a class="title" href="https://serde.rs/">Serde</a></h2>
          <p class="s">Serialization framework for Rust.</p>
        </li></ul>"#;
        let mj_hits = parse_mojeek_html(mj_html, "https://www.mojeek.com/search");
        assert_eq!(mj_hits.len(), 1);
        assert_eq!(mj_hits[0].url, "https://serde.rs/");
    }

    #[test]
    fn separates_glued_breadcrumbs_and_excludes_startpage_attributions() {
        let sp_html = r#"
        <div class="w-gl__result">
          <p class="tpcn"><cite>https://tokio.rs</cite></p>
          <a class="w-gl__result-title" href="https://tokio.rs/"><span>Tokio</span><span>Runtime</span></a>
          <p class="w-gl__description"><span>Async</span><span>runtime</span> for Rust.</p>
        </div>"#;
        let sp_hits = parse_startpage_html(sp_html, "https://www.startpage.com/sp/search");
        assert_eq!(sp_hits.len(), 1);
        assert_eq!(sp_hits[0].title, "Tokio Runtime");
        assert_eq!(sp_hits[0].snippet, "Async runtime for Rust.");
    }

    #[test]
    fn diagnoses_empty_html_drift_vs_true_zero_results() {
        assert_eq!(
            diagnose_empty_html(
                "mojeek",
                "<html><body>No results found for xyzzy</body></html>"
            ),
            "no results"
        );
        let shell = diagnose_empty_html("startpage", "<html><body></body></html>");
        assert!(shell.contains("soft interstitial") && shell.contains("startpage"));
        let large = format!("<html><body>{}</body></html>", "x".repeat(1500));
        let drift = diagnose_empty_html("mojeek", &large);
        assert!(drift.contains("selector drift") && drift.contains("mojeek"));
    }
}

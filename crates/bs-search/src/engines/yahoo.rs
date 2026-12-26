#![forbid(unsafe_code)]
//! Yahoo Search web SERP HTML adapter.

use bs_core::traits::SearchHit;
use bs_extract::Selector;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::{format::clean_snippet, url_norm::unwrap_tracking_url};

/// Builds the Yahoo search URL for `query`.
#[must_use]
pub fn yahoo_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://search.yahoo.com/search?p={encoded}")
}

/// Parses Yahoo SERP HTML (`#web div.algo`, `ol.searchCenterMiddle li`) into [`SearchHit`]s.
#[must_use]
pub fn parse_yahoo_html(html: &str, base_url: &str) -> Vec<SearchHit> {
    let sel = Selector::parse(html, base_url);
    let containers = sel
        .css("#web div.algo")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| sel.css("ol.searchCenterMiddle > li").ok())
        .unwrap_or_default();

    let mut hits = Vec::new();
    for item in containers {
        let link = item
            .css("h3.title a, .compTitle h3 a, .compTitle a")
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
        // Skip Yahoo internal property/navigation links.
        if url.contains("search.yahoo.com") || url.contains("help.yahoo.com") {
            continue;
        }
        let title = clean_snippet(&link.all_text_spaced());
        let snippet = item
            .css(".compText p:not(.b_attribution):not(.tpcn):not(cite), .compText:not(.b_attribution):not(.tpcn):not(cite), p:not(.b_attribution):not(.tpcn):not(cite)")
            .ok()
            .and_then(|v| v.first().map(|el| clean_snippet(&el.all_text_spaced())))
            .unwrap_or_default();

        hits.push(SearchHit {
            title,
            url,
            snippet,
            engine: "yahoo".to_string(),
            score: 0.0,
        });
    }

    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yahoo_algo_and_unwraps_ru_redirect() {
        let html = r#"
        <html><body><div id="web"><ol class="searchCenterMiddle">
          <li><div class="dd algo algo-sr">
            <div class="compTitle"><h3 class="title"><a href="https://r.search.yahoo.com/_ylt=1/RV=2/RE=3/RO=10/RU=https%3a%2f%2fwww.python.org%2f/RK=2/RS=abc">Python.org</a></h3></div>
            <div class="compText"><p>The official home of the Python Programming Language.</p></div>
          </div></li>
        </ol></div></body></html>"#;

        let hits = parse_yahoo_html(html, "https://search.yahoo.com/search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Python.org");
        assert_eq!(hits[0].url, "https://www.python.org/");
        assert_eq!(
            hits[0].snippet,
            "The official home of the Python Programming Language."
        );
    }

    #[test]
    fn separates_glued_breadcrumbs_and_excludes_yahoo_attributions() {
        let html = r#"
        <html><body><div id="web"><ol class="searchCenterMiddle">
          <li><div class="dd algo algo-sr">
            <div class="compTitle"><h3 class="title"><a href="https://www.python.org/"><span>Python</span><span>Docs</span></a></h3></div>
            <p class="b_attribution"><cite>https://www.python.org</cite></p>
            <div class="compText"><p><span>Official</span><span>home</span> of Python.</p></div>
          </div></li>
        </ol></div></body></html>"#;

        let hits = parse_yahoo_html(html, "https://search.yahoo.com/search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Python Docs");
        assert_eq!(hits[0].snippet, "Official home of Python.");
    }
}

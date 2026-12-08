#![forbid(unsafe_code)]
//! Bing web SERP HTML adapter.

use bs_core::traits::SearchHit;
use bs_extract::Selector;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::{format::clean_snippet, url_norm::unwrap_tracking_url};

/// Builds the Bing search URL for `query`.
#[must_use]
pub fn bing_search_url(query: &str) -> String {
    let encoded: String = utf8_percent_encode(query, NON_ALPHANUMERIC).collect();
    format!("https://www.bing.com/search?q={encoded}&FORM=QBLH&setlang=en")
}

/// Parses Bing SERP HTML (`li.b_algo`) into [`SearchHit`]s, unwrapping `u=a1...` redirects.
#[must_use]
pub fn parse_bing_html(html: &str, base_url: &str) -> Vec<SearchHit> {
    let sel = Selector::parse(html, base_url);
    let Ok(items) = sel.css("li.b_algo") else {
        return Vec::new();
    };

    let mut hits = Vec::new();
    for item in items {
        let Ok(links) = item.css("h2 a") else {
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
        let title = clean_snippet(&link.all_text());
        let snippet = item
            .css(".b_caption p")
            .ok()
            .and_then(|v| v.first().map(|el| clean_snippet(&el.all_text())))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                item.css(".b_algoSlug, p")
                    .ok()
                    .and_then(|v| v.first().map(|el| clean_snippet(&el.all_text())))
            })
            .unwrap_or_default();

        hits.push(SearchHit {
            title,
            url,
            snippet,
            engine: "bing".to_string(),
            score: 0.0,
        });
    }

    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bing_serp_and_unwraps_base64_redirect() {
        let html = r#"
        <html><body><ol id="b_results">
          <li class="b_algo">
            <h2><a href="https://www.bing.com/ck/a?!&&p=1&u=a1aHR0cHM6Ly9kb2NzLnJzLw&ntb=1">Docs.rs</a></h2>
            <div class="b_caption"><p>Rust crate documentation host.</p></div>
          </li>
        </ol></body></html>"#;

        let hits = parse_bing_html(html, "https://www.bing.com/search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Docs.rs");
        assert_eq!(hits[0].url, "https://docs.rs/");
        assert_eq!(hits[0].snippet, "Rust crate documentation host.");
    }
}

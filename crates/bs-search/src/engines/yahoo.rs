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

fn is_yahoo_crumb(el: &bs_extract::Element<'_>) -> bool {
    if el.tag() == "cite"
        || el.has_class("fc-obsidian")
        || el.has_class("s-url")
        || el.has_class("tri")
    {
        return true;
    }
    if el.has_class("d-ib") {
        let t = el.all_text_spaced();
        let lower = t.to_ascii_lowercase();
        return lower.contains("http://")
            || lower.contains("https://")
            || lower.contains("www.")
            || t.contains('›')
            || el
                .css("cite, .fc-obsidian, .s-url, .tri")
                .is_ok_and(|v| !v.is_empty());
    }
    false
}

fn has_yahoo_crumb_descendant(el: &bs_extract::Element<'_>) -> bool {
    el.children()
        .iter()
        .any(|c| is_yahoo_crumb(c) || has_yahoo_crumb_descendant(c))
}

fn collect_non_crumb_title_parts(el: &bs_extract::Element<'_>, parts: &mut Vec<String>) {
    if is_yahoo_crumb(el) {
        return;
    }
    if !has_yahoo_crumb_descendant(el) {
        let text = clean_snippet(&el.all_text_spaced());
        if !text.is_empty() {
            parts.push(text);
        }
        return;
    }
    let direct = clean_snippet(&el.text());
    if !direct.is_empty() {
        parts.push(direct);
    }
    for child in el.children() {
        collect_non_crumb_title_parts(&child, parts);
    }
}

fn extract_yahoo_title(link: &bs_extract::Element<'_>) -> String {
    if !has_yahoo_crumb_descendant(link) {
        return clean_snippet(&link.all_text_spaced());
    }
    let mut parts = Vec::new();
    collect_non_crumb_title_parts(link, &mut parts);
    let cleaned = clean_snippet(&parts.join(" "));
    if cleaned.is_empty() {
        clean_snippet(&link.all_text_spaced())
    } else {
        cleaned
    }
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
        let title = extract_yahoo_title(&link);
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

/// Diagnoses an empty Yahoo HTTP 200 HTML response, distinguishing true zero-result
/// pages from possible DOM/selector drift or soft interstitials.
#[must_use]
pub fn diagnose_empty_yahoo_html(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let true_empty = lower.contains("we did not find results for")
        || lower.contains("no results found")
        || lower.contains("try a different search")
        || lower.contains("did not match any documents");
    if true_empty {
        return "no results".to_string();
    }
    let body_len = html.len();
    if body_len < 1200 {
        return format!(
            "no results (possible soft interstitial or empty shell from yahoo: {body_len}B HTTP 200)"
        );
    }
    format!(
        "no results (possible selector drift from yahoo: {body_len}B HTTP 200 without block signature)"
    )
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

    #[test]
    fn strips_embedded_breadcrumb_url_spans_from_yahoo_title() {
        let html = r#"
        <html><body><div id="web"><ol class="searchCenterMiddle">
          <li><div class="dd algo algo-sr">
            <div class="compTitle"><h3 class="title"><a href="https://docs.rs/tokio/">
              <span class="d-ib"><span class="fc-obsidian">https://docs.rs</span><span class="tri">›</span><span class="s-url">tokio</span></span>
              <cite>docs.rs/tokio</cite>
              <span>Tokio</span> <span>Documentation</span>
            </a></h3></div>
            <div class="compText"><p>An asynchronous runtime for Rust.</p></div>
          </div></li>
        </ol></div></body></html>"#;

        let hits = parse_yahoo_html(html, "https://search.yahoo.com/search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Tokio Documentation");
        assert_eq!(hits[0].url, "https://docs.rs/tokio/");
        assert_eq!(hits[0].snippet, "An asynchronous runtime for Rust.");
    }

    #[test]
    fn diagnoses_empty_yahoo_html_drift_vs_true_zero_results() {
        assert_eq!(
            diagnose_empty_yahoo_html(
                "<html><body>We did not find results for xyzzy</body></html>"
            ),
            "no results"
        );
        let shell = diagnose_empty_yahoo_html("<html><body></body></html>");
        assert!(shell.contains("soft interstitial") && shell.contains("yahoo"));
        let large = format!("<html><body>{}</body></html>", "y".repeat(1500));
        let drift = diagnose_empty_yahoo_html(&large);
        assert!(drift.contains("selector drift") && drift.contains("yahoo"));
    }
}

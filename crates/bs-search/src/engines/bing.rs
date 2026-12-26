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
    format!("https://www.bing.com/search?q={encoded}&cc=us&mkt=en-US&setlang=en-US")
}

/// Returns `true` when Bing returned a grossly off-topic cached/poisoned SERP
/// (HTTP 200 with `li.b_algo` items sharing zero meaningful query tokens).
#[must_use]
pub fn looks_like_poisoned_serp(query: &str, hits: &[SearchHit]) -> bool {
    const STOPWORDS: &[&str] = &[
        "the",
        "and",
        "for",
        "with",
        "from",
        "that",
        "this",
        "what",
        "how",
        "why",
        "are",
        "was",
        "were",
        "have",
        "has",
        "not",
        "but",
        "you",
        "your",
        "can",
        "will",
        "all",
        "into",
        "about",
        "doc",
        "docs",
        "documentation",
        "guide",
        "tutorial",
        "reference",
        "official",
        "site",
    ];
    let tokens: Vec<String> = query
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|t| t.len() >= 3 && !STOPWORDS.contains(&t.as_str()))
        .collect();
    if tokens.is_empty() || (tokens.len() == 1 && tokens[0].len() < 4) || hits.is_empty() {
        return false;
    }

    let any_match = hits.iter().take(5).any(|hit| {
        let url_no_scheme = hit
            .url
            .strip_prefix("https://")
            .or_else(|| hit.url.strip_prefix("http://"))
            .unwrap_or(&hit.url);
        let hay = format!("{} {} {}", hit.title, url_no_scheme, hit.snippet).to_ascii_lowercase();
        hay.split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .any(|word| {
                tokens.iter().any(|tok| {
                    word == tok.as_str()
                        || (tok.bytes().all(|b| b.is_ascii_digit()) && word.contains(tok.as_str()))
                })
            })
    });
    !any_match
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
        let title = clean_snippet(&link.all_text_spaced());
        let snippet = item
            .css(".b_caption p:not(.b_attribution):not(.tpcn):not(cite)")
            .ok()
            .and_then(|v| v.first().map(|el| clean_snippet(&el.all_text_spaced())))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                item.css(".b_algoSlug, p:not(.b_attribution):not(.tpcn):not(cite)")
                    .ok()
                    .and_then(|v| v.first().map(|el| clean_snippet(&el.all_text_spaced())))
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

    #[test]
    fn bing_url_pins_us_english_locale() {
        let url = bing_search_url("ietf json rfc 8259");
        assert!(url.contains("cc=us"));
        assert!(url.contains("mkt=en-US"));
        assert!(url.contains("setlang=en-US"));
    }

    #[test]
    fn detects_grossly_off_topic_poisoned_serp() {
        let poisoned = vec![SearchHit {
            title: "Market News".to_string(),
            url: "https://economictimes.indiatimes.com/markets".to_string(),
            snippet: "Stock market updates today.".to_string(),
            engine: "bing".to_string(),
            score: 0.0,
        }];
        assert!(looks_like_poisoned_serp("ietf json rfc 8259", &poisoned));

        let relevant = vec![SearchHit {
            title: "RFC 8259".to_string(),
            url: "https://www.rfc-editor.org/info/rfc8259/".to_string(),
            snippet: "The JavaScript Object Notation Data Interchange Format.".to_string(),
            engine: "bing".to_string(),
            score: 0.0,
        }];
        assert!(!looks_like_poisoned_serp("ietf json rfc 8259", &relevant));

        // Single-token queries with length >= 4 (e.g. "nginx documentation") catch poisoned SERPs.
        assert!(looks_like_poisoned_serp("nginx documentation", &poisoned));
        // Very short single-token queries (< 4 chars) are never flagged as poisoned.
        assert!(!looks_like_poisoned_serp("go docs", &poisoned));

        // URL scheme "https://" must not match query token "http".
        let wallpaper = vec![SearchHit {
            title: "4K Live Wallpapers".to_string(),
            url: "https://mylivewallpapers.com/category/4k-3840x2160".to_string(),
            snippet: "Desktop backgrounds.".to_string(),
            engine: "bing".to_string(),
            score: 0.0,
        }];
        assert!(looks_like_poisoned_serp(
            "rfc 9110 http semantics",
            &wallpaper
        ));

        // Substring "mit" inside "commits" must not count as a word-boundary match.
        let vscode_commits = vec![SearchHit {
            title: "Compare non-consecutive commits in GitLens".to_string(),
            url: "https://stackoverflow.com/questions/57087860/vscode-commits".to_string(),
            snippet: "Use git commits in VS Code.".to_string(),
            engine: "bing".to_string(),
            score: 0.0,
        }];
        assert!(looks_like_poisoned_serp(
            "mit license opensource",
            &vscode_commits
        ));

        // Numeric RFC token "8259" still matches joined identifiers like "rfc8259".
        let joined_rfc = vec![SearchHit {
            title: "Memo".to_string(),
            url: "https://example.org/info/rfc8259/".to_string(),
            snippet: "Format spec.".to_string(),
            engine: "bing".to_string(),
            score: 0.0,
        }];
        assert!(!looks_like_poisoned_serp("ietf json rfc 8259", &joined_rfc));
    }

    #[test]
    fn separates_glued_breadcrumbs_and_excludes_bing_attributions() {
        let html = r#"
        <html><body><ol id="b_results">
          <li class="b_algo">
            <div class="tpcn"><cite>https://docs.rs › serde</cite></div>
            <h2><a href="https://docs.rs/serde"><span>Serde</span><span>Docs.rs</span></a></h2>
            <p class="b_attribution"><cite>docs.rs/serde</cite></p>
            <div class="b_caption">
              <p class="tpcn">Ignored tpcn text</p>
              <p><span>Serialization</span><span>framework</span> for Rust.</p>
            </div>
          </li>
        </ol></body></html>"#;

        let hits = parse_bing_html(html, "https://www.bing.com/search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Serde Docs.rs");
        assert_eq!(hits[0].snippet, "Serialization framework for Rust.");
    }
}

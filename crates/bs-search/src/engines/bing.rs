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
    const ADULT_SPAM_HOSTS: &[&str] = &[
        "xvideos.",
        "xhamster",
        "xnxx.",
        "sexvid.",
        "pornhub.",
        "redtube.",
        "youporn.",
        "tube8.",
        "spankbang.",
        "brazzers.",
    ];
    const ADULT_INTENT_TOKENS: &[&str] = &[
        "porn",
        "porno",
        "sex",
        "sexy",
        "nsfw",
        "xxx",
        "nude",
        "nudes",
        "erotic",
        "adult",
        "hentai",
        "xvideos",
        "xhamster",
        "xnxx",
        "pornhub",
        "redtube",
        "youporn",
        "tube8",
        "spankbang",
        "brazzers",
    ];
    const GENERIC_FILLER_DOMAINS: &[&str] = &[
        "bestbuy.com",
        "merriam-webster.com",
        "dictionary.com",
        "cambridge.org",
        "thesaurus.com",
        "collinsdictionary.com",
        "vocabulary.com",
        "amazon.com",
        "walmart.com",
        "target.com",
        "ebay.com",
    ];
    const NON_FILLER_INTENT_TOKENS: &[&str] = &[
        "define",
        "definition",
        "meaning",
        "synonym",
        "dictionary",
        "word",
        "thesaurus",
        "buy",
        "price",
        "shop",
        "store",
        "bestbuy",
        "amazon",
        "walmart",
        "target",
        "ebay",
        "review",
        "laptop",
        "sale",
        "deal",
    ];
    const TOOL_QUERY_TOKENS: &[&str] = &[
        "search",
        "cli",
        "api",
        "sdk",
        "mcp",
        "rust",
        "python",
        "library",
        "framework",
        "tool",
        "engine",
        "plugin",
        "package",
        "crate",
    ];
    let query_tokens: Vec<String> = query
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|t| !t.is_empty())
        .collect();
    if !hits.is_empty() {
        let host_of = |url: &str| -> String {
            let no_scheme = url
                .strip_prefix("https://")
                .or_else(|| url.strip_prefix("http://"))
                .unwrap_or(url);
            no_scheme
                .split(['/', '?', '#'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
        };
        let has_adult_intent = query_tokens
            .iter()
            .any(|t| ADULT_INTENT_TOKENS.contains(&t.as_str()));
        if !has_adult_intent
            && hits.iter().take(5).any(|hit| {
                let host = host_of(&hit.url);
                ADULT_SPAM_HOSTS.iter().any(|bad| host.contains(bad))
            })
        {
            return true;
        }
        let is_tool_query = query_tokens
            .iter()
            .any(|t| TOOL_QUERY_TOKENS.contains(&t.as_str()));
        let has_filler_intent = query_tokens
            .iter()
            .any(|t| NON_FILLER_INTENT_TOKENS.contains(&t.as_str()));
        if is_tool_query && !has_filler_intent {
            let filler_count = hits
                .iter()
                .take(5)
                .filter(|hit| {
                    let host = host_of(&hit.url);
                    GENERIC_FILLER_DOMAINS
                        .iter()
                        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
                })
                .count();
            if filler_count >= 3 {
                return true;
            }
        }
    }
    let tokens: Vec<String> = query_tokens
        .into_iter()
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
    fn detects_adult_spam_and_generic_filler_poisoning_without_false_positives() {
        let adult_spam = vec![
            SearchHit {
                title: "Beast Search Videos".to_string(),
                url: "https://www.xvideos.com/tags/beast-search".to_string(),
                snippet: "Spam result.".to_string(),
                engine: "bing".to_string(),
                score: 0.0,
            },
            SearchHit {
                title: "Beast".to_string(),
                url: "https://www.merriam-webster.com/dictionary/beast".to_string(),
                snippet: "Dictionary definition.".to_string(),
                engine: "bing".to_string(),
                score: 0.0,
            },
        ];
        assert!(looks_like_poisoned_serp("beast search", &adult_spam));

        let generic_filler = vec![
            SearchHit {
                title: "Beast at Best Buy".to_string(),
                url: "https://www.bestbuy.com/site/searchpage.jsp?st=beast".to_string(),
                snippet: "Shop Beast.".to_string(),
                engine: "bing".to_string(),
                score: 0.0,
            },
            SearchHit {
                title: "Beast Definition".to_string(),
                url: "https://www.merriam-webster.com/dictionary/beast".to_string(),
                snippet: "Meaning of beast.".to_string(),
                engine: "bing".to_string(),
                score: 0.0,
            },
            SearchHit {
                title: "Beast | Definition".to_string(),
                url: "https://www.dictionary.com/browse/beast".to_string(),
                snippet: "Search dictionary.".to_string(),
                engine: "bing".to_string(),
                score: 0.0,
            },
        ];
        assert!(looks_like_poisoned_serp("beast search", &generic_filler));

        let normal_rust_tokio = vec![
            SearchHit {
                title: "Tokio - An asynchronous Rust runtime".to_string(),
                url: "https://tokio.rs/".to_string(),
                snippet: "Build reliable network applications with Rust and Tokio.".to_string(),
                engine: "bing".to_string(),
                score: 0.0,
            },
            SearchHit {
                title: "tokio - Rust - Docs.rs".to_string(),
                url: "https://docs.rs/tokio/latest/tokio/".to_string(),
                snippet: "API documentation for the Rust tokio crate.".to_string(),
                engine: "bing".to_string(),
                score: 0.0,
            },
        ];
        assert!(!looks_like_poisoned_serp("rust tokio", &normal_rust_tokio));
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

#![forbid(unsafe_code)]
//! Declarative global and country-level direct RSS news feed registry.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const RAW_NEWS_FEEDS: &str = include_str!("../data/news_feeds.json");

/// A single curated RSS news channel entry in `data/news_feeds.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewsFeedEntry {
    /// Outlet display name (e.g. `"The Hindu"`, `"BBC World News"`).
    pub name: String,
    /// Uppercase ISO-2 country code (e.g. `"IN"`, `"US"`) or `"GLOBAL"`.
    pub country: String,
    /// Optional topic/category tag (`"world"`, `"nation"`, `"business"`, `"technology"`, `"general"`).
    pub category: String,
    /// Direct RSS/Atom feed URL.
    pub url: String,
}

/// Returns all embedded direct RSS news feeds.
#[must_use]
pub fn news_feeds() -> &'static [NewsFeedEntry] {
    static FEEDS: OnceLock<Vec<NewsFeedEntry>> = OnceLock::new();
    FEEDS
        .get_or_init(|| serde_json::from_str(RAW_NEWS_FEEDS).unwrap_or_default())
        .as_slice()
}

/// Selects up to `limit` direct RSS feeds matching an optional ISO-2 country and topic.
///
/// Falls back to `"GLOBAL"` feeds when a country is not specified or has fewer feeds.
#[must_use]
pub fn select_news_feeds(
    country: Option<&str>,
    topic: Option<&str>,
    limit: usize,
) -> Vec<&'static NewsFeedEntry> {
    if limit == 0 {
        return Vec::new();
    }
    let cc = country
        .map(|c| c.trim().to_ascii_uppercase())
        .filter(|c| !c.is_empty());
    let tp = topic
        .map(|t| t.trim().to_ascii_lowercase())
        .filter(|t| !t.is_empty());

    let mut out = Vec::new();
    let all = news_feeds();

    // Pass 1: exact country (and topic if present)
    if let Some(ref target_cc) = cc {
        for f in all {
            if f.country.eq_ignore_ascii_case(target_cc)
                && tp.as_deref().is_none_or(|t| {
                    f.category == t || f.category == "general" || f.category == "nation"
                })
            {
                out.push(f);
                if out.len() >= limit {
                    return out;
                }
            }
        }
    }

    // Pass 2: GLOBAL feeds (matching topic first, then any)
    if let Some(ref t) = tp {
        for f in all {
            if f.country == "GLOBAL" && f.category == *t && !out.iter().any(|x| x.url == f.url) {
                out.push(f);
                if out.len() >= limit {
                    return out;
                }
            }
        }
    }
    for f in all {
        if f.country == "GLOBAL" && !out.iter().any(|x| x.url == f.url) {
            out.push(f);
            if out.len() >= limit {
                return out;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_news_feeds_cover_global_and_india() {
        let all = news_feeds();
        assert!(all.len() >= 100, "expected >= 100 feeds, got {}", all.len());
        let in_feeds = select_news_feeds(Some("IN"), None, 6);
        assert_eq!(in_feeds.len(), 6);
        assert!(in_feeds.iter().all(|f| f.country == "IN"));
        let global = select_news_feeds(None, Some("technology"), 3);
        assert_eq!(global.len(), 3);
        assert!(global.iter().all(|f| f.country == "GLOBAL"));
    }
}

#![forbid(unsafe_code)]
//! Declarative global and country-level direct RSS news feed registry.

use std::path::Path;
use std::sync::OnceLock;

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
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

/// Overlay entry schema for user-defined `news.toml` / `news.json` (`[[feeds]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewsFeedOverlayEntry {
    /// Stable unique identifier (used for override and `disable` tombstones).
    pub id: String,
    /// Outlet display name.
    pub name: String,
    /// Uppercase ISO-2 country code or `"GLOBAL"`.
    #[serde(default = "default_global")]
    pub country: String,
    /// Topic/category tag.
    #[serde(default = "default_general")]
    pub category: String,
    /// Direct RSS/Atom feed URL.
    pub url: String,
}

fn default_global() -> String {
    "GLOBAL".to_string()
}

fn default_general() -> String {
    "general".to_string()
}

impl OverlayEntry for NewsFeedOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        vec![self.url.as_str()]
    }
}

/// Loads `news.toml` / `news.json` from the active sources directory (fail-safe).
#[must_use]
pub fn load_news_overlay() -> LoadedOverlay<NewsFeedOverlayEntry> {
    match resolve_sources_dir() {
        Some(dir) => load_news_overlay_from(&dir),
        None => LoadedOverlay {
            items: Vec::new(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        },
    }
}

/// Loads `news.toml` / `news.json` from an explicit directory (fail-safe).
#[must_use]
pub fn load_news_overlay_from(dir: &Path) -> LoadedOverlay<NewsFeedOverlayEntry> {
    let defaults: Vec<NewsFeedOverlayEntry> = news_feeds()
        .iter()
        .map(|f| NewsFeedOverlayEntry {
            id: f.url.clone(),
            name: f.name.clone(),
            country: f.country.clone(),
            category: f.category.clone(),
            url: f.url.clone(),
        })
        .collect();
    load_overlay_dir(dir, "news", "feeds", defaults)
}

/// Returns embedded news feeds merged with optional user overlay from `dir`.
#[must_use]
pub fn news_feeds_with_overlay(dir: Option<&Path>) -> Vec<NewsFeedEntry> {
    let overlay = match dir {
        Some(d) => load_news_overlay_from(d),
        None => load_news_overlay(),
    };
    overlay
        .items
        .into_iter()
        .map(|e| NewsFeedEntry {
            name: e.name,
            country: e.country,
            category: e.category,
            url: e.url,
        })
        .collect()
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

    #[test]
    fn expanded_catalog_covers_topics_and_major_countries() {
        let all = news_feeds();
        assert!(all.len() >= 250, "expected >= 250 feeds, got {}", all.len());
        for topic in [
            "world",
            "technology",
            "ai",
            "business",
            "finance",
            "markets",
            "forex",
            "crypto",
            "science",
            "health",
            "sports",
        ] {
            let selected = select_news_feeds(None, Some(topic), 3);
            assert!(
                selected.iter().any(|f| f.category == topic),
                "expected at least one GLOBAL feed for topic {topic}"
            );
        }
        let ch = select_news_feeds(Some("CH"), None, 3);
        assert_eq!(ch.len(), 3);
        assert!(ch.iter().all(|f| f.country == "CH"));
    }

    #[test]
    fn news_overlay_adds_and_disables_feeds_failsafe() {
        let dir = std::env::temp_dir().join(format!("bs_news_overlay_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let first_url = news_feeds()[0].url.clone();
        let toml = format!(
            "disable = [\"{first_url}\"]\n\n\
             [[feeds]]\n\
             id = \"custom-rust\"\n\
             name = \"Custom Rust Feed\"\n\
             country = \"GLOBAL\"\n\
             category = \"technology\"\n\
             url = \"https://blog.rust-lang.org/feed.xml\"\n\n\
             [[feeds]]\n\
             id = \"ssrf-bad\"\n\
             name = \"Bad Local\"\n\
             url = \"http://127.0.0.1/feed.xml\"\n"
        );
        std::fs::write(dir.join("news.toml"), toml).expect("write");

        let loaded = load_news_overlay_from(&dir);
        assert!(loaded.items.iter().any(|f| f.id == "custom-rust"));
        assert!(!loaded.items.iter().any(|f| f.url == first_url));
        assert!(!loaded.items.iter().any(|f| f.id == "ssrf-bad"));
        assert!(!loaded.diagnostics.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}

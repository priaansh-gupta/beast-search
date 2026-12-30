#![forbid(unsafe_code)]
//! Declarative global and country-level direct RSS news feed registry.

use std::path::Path;
use std::sync::OnceLock;

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};
use serde::{Deserialize, Serialize};

use crate::types::{SocialError, SocialResult};
use crate::util::{FeedEntry, decode_xml_entities, strip_html_tags, truncate_chars};

/// Hard per-query cap on selected/parsed RSS feeds.
pub const MAX_FEEDS_PER_QUERY: usize = 25;

/// Maximum permitted `<outline>` nesting depth inside an OPML document.
pub const MAX_OPML_DEPTH: usize = 16;

/// Maximum accepted raw feed payload size in bytes for [`parse_feed_entries_rs`].
pub const MAX_FEED_BYTES: usize = 4 * 1024 * 1024;

/// Maximum number of entries returned by a single [`parse_feed_entries_rs`] call.
pub const MAX_FEED_ENTRIES: usize = 100;

const RAW_NEWS_FEEDS: &str = include_str!("../data/news_feeds.json");

/// Result of bounded feed selection enforcing [`MAX_FEEDS_PER_QUERY`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundedFeedSelection {
    /// Selected curated feed entries (at most [`MAX_FEEDS_PER_QUERY`]).
    pub feeds: Vec<&'static NewsFeedEntry>,
    /// Populated with the applied cap when the requested limit exceeded [`MAX_FEEDS_PER_QUERY`].
    pub truncated_feed_cap: Option<usize>,
}

/// Single feed entry extracted by [`parse_opml_bounded`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpmlFeedEntry {
    /// Feed title or text label.
    pub title: String,
    /// Feed URL (`xmlUrl`, or `htmlUrl` when [`Self::url_is_fallback`] is `true`).
    pub url: String,
    /// Optional website HTML URL (`htmlUrl`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html_url: Option<String>,
    /// Inherited parent `<outline>` category label.
    pub category: String,
    /// `true` when `url` fell back to `htmlUrl` because `xmlUrl` was absent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub url_is_fallback: bool,
}

/// Result returned by [`parse_opml_bounded`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpmlParseResult {
    /// Extracted feeds (at most [`MAX_FEEDS_PER_QUERY`]).
    pub feeds: Vec<OpmlFeedEntry>,
    /// Populated with [`MAX_FEEDS_PER_QUERY`] when more feeds were present than the cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated_feed_cap: Option<usize>,
}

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

/// Resolves the active feed overlay stem: prefers `feeds` (`feeds.toml`/`feeds.json`)
/// when present in `dir`, falling back cleanly to legacy `news` (`news.toml`/`news.json`).
#[must_use]
pub fn resolve_feed_overlay_name(dir: &Path) -> &'static str {
    if dir.join("feeds.toml").is_file() || dir.join("feeds.json").is_file() {
        "feeds"
    } else {
        "news"
    }
}

/// Loads `feeds.toml` / `feeds.json` (falling back to legacy `news.toml` / `news.json`)
/// from the active sources directory (fail-safe).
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

/// Loads `feeds.toml` / `feeds.json` (falling back to legacy `news.toml` / `news.json`)
/// from an explicit directory (fail-safe).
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
    let stem = resolve_feed_overlay_name(dir);
    load_overlay_dir(dir, stem, "feeds", defaults)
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

/// Selects up to `limit.min(MAX_FEEDS_PER_QUERY)` direct RSS feeds and records
/// `truncated_feed_cap` when the caller requested more than [`MAX_FEEDS_PER_QUERY`].
#[must_use]
pub fn select_news_feeds_bounded(
    country: Option<&str>,
    topic: Option<&str>,
    limit: usize,
) -> BoundedFeedSelection {
    let truncated_feed_cap = (limit > MAX_FEEDS_PER_QUERY).then_some(MAX_FEEDS_PER_QUERY);
    let capped = limit.min(MAX_FEEDS_PER_QUERY);
    BoundedFeedSelection {
        feeds: select_news_feeds(country, topic, capped),
        truncated_feed_cap,
    }
}

/// Parses an OPML XML document using a streaming `quick-xml 0.42` reader.
///
/// Security invariants:
/// - Rejects `<!DOCTYPE` (`Event::DocType`) and non-standard entity references
///   (`Event::GeneralRef` / attribute normalization) to prevent DTD/XXE expansion.
/// - Enforces `<outline>` nesting depth `<= MAX_OPML_DEPTH` (16).
/// - Caps extracted feeds at [`MAX_FEEDS_PER_QUERY`] (25), reporting
///   `truncated_feed_cap: Some(MAX_FEEDS_PER_QUERY)` when additional feeds are truncated.
/// - Tags entries missing `xmlUrl` (falling back to `htmlUrl`) with `url_is_fallback: true`.
pub fn parse_opml_bounded(xml: &str) -> SocialResult<OpmlParseResult> {
    let input = xml.trim_start_matches('\u{feff}');
    reject_xml_dtd_entities(input)?;
    let mut reader = Reader::from_str(input);
    reader.config_mut().trim_text(false);

    let mut depth = 0usize;
    let mut category_stack: Vec<String> = Vec::new();
    let mut feeds: Vec<OpmlFeedEntry> = Vec::new();
    let mut truncated_feed_cap: Option<usize> = None;

    loop {
        let event = reader
            .read_event()
            .map_err(|e| SocialError::InvalidInput(format!("OPML XML parse error: {e}")))?;

        match event {
            Event::Eof => break,
            Event::DocType(_) => {
                return Err(SocialError::InvalidInput(
                    "OPML rejected: <!DOCTYPE declarations are forbidden".to_string(),
                ));
            }
            Event::GeneralRef(eref) => {
                if !is_allowed_opml_entity(eref.as_ref()) {
                    return Err(SocialError::InvalidInput(format!(
                        "OPML rejected: non-standard <!ENTITY reference '&{};' is forbidden",
                        eref.as_ref()
                    )));
                }
            }
            Event::Start(ref e) => {
                if e.name().as_ref().eq_ignore_ascii_case("outline") {
                    let next_depth = depth + 1;
                    if next_depth > MAX_OPML_DEPTH {
                        return Err(SocialError::InvalidInput(format!(
                            "OPML nesting depth exceeded maximum of {MAX_OPML_DEPTH}"
                        )));
                    }
                    let label = handle_opml_outline(
                        e,
                        &category_stack,
                        &mut feeds,
                        &mut truncated_feed_cap,
                    )?;
                    depth = next_depth;
                    category_stack.push(label);
                }
            }
            Event::Empty(ref e) => {
                if e.name().as_ref().eq_ignore_ascii_case("outline") {
                    let next_depth = depth + 1;
                    if next_depth > MAX_OPML_DEPTH {
                        return Err(SocialError::InvalidInput(format!(
                            "OPML nesting depth exceeded maximum of {MAX_OPML_DEPTH}"
                        )));
                    }
                    let _ = handle_opml_outline(
                        e,
                        &category_stack,
                        &mut feeds,
                        &mut truncated_feed_cap,
                    )?;
                }
            }
            Event::End(ref e) => {
                if e.name().as_ref().eq_ignore_ascii_case("outline") && depth > 0 {
                    depth -= 1;
                    category_stack.pop();
                }
            }
            Event::Text(_)
            | Event::CData(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_) => {}
        }
    }

    Ok(OpmlParseResult {
        feeds,
        truncated_feed_cap,
    })
}

fn is_allowed_opml_entity(name: &str) -> bool {
    matches!(name, "amp" | "lt" | "gt" | "quot" | "apos") || name.starts_with('#')
}

fn handle_opml_outline(
    e: &BytesStart<'_>,
    category_stack: &[String],
    feeds: &mut Vec<OpmlFeedEntry>,
    truncated_feed_cap: &mut Option<usize>,
) -> SocialResult<String> {
    let mut xml_url: Option<String> = None;
    let mut html_url: Option<String> = None;
    let mut title_attr: Option<String> = None;
    let mut text_attr: Option<String> = None;

    for attr_res in e.attributes() {
        let attr = attr_res
            .map_err(|err| SocialError::InvalidInput(format!("invalid OPML attribute: {err}")))?;
        let value = attr
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|err| {
                SocialError::InvalidInput(format!(
                    "OPML rejected: forbidden entity or invalid attribute value ({err})"
                ))
            })?;
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = attr.key.as_ref();
        if key.eq_ignore_ascii_case("xmlurl") {
            xml_url = Some(trimmed.to_string());
        } else if key.eq_ignore_ascii_case("htmlurl") {
            html_url = Some(trimmed.to_string());
        } else if key.eq_ignore_ascii_case("title") {
            title_attr = Some(trimmed.to_string());
        } else if key.eq_ignore_ascii_case("text") {
            text_attr = Some(trimmed.to_string());
        }
    }

    let label = text_attr
        .clone()
        .or_else(|| title_attr.clone())
        .unwrap_or_default();
    let title = title_attr.or(text_attr).unwrap_or_default();

    let (resolved_url, url_is_fallback) = match (xml_url, html_url.as_deref()) {
        (Some(u), _) if is_http_url(&u) => (Some(u), false),
        (None, Some(h)) if is_http_url(h) => (Some(h.to_string()), true),
        _ => (None, false),
    };

    if let Some(url) = resolved_url {
        if feeds.len() >= MAX_FEEDS_PER_QUERY {
            *truncated_feed_cap = Some(MAX_FEEDS_PER_QUERY);
        } else {
            let category = category_stack
                .last()
                .filter(|c| !c.is_empty())
                .cloned()
                .unwrap_or_else(|| "general".to_string());
            feeds.push(OpmlFeedEntry {
                title: if title.is_empty() { url.clone() } else { title },
                url,
                html_url: html_url.filter(|h| is_http_url(h)),
                category,
                url_is_fallback,
            });
        }
    }

    Ok(label)
}

fn is_http_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Rejects XML feeds containing `<!DOCTYPE` or `<!ENTITY` declarations to prevent DTD/entity expansion.
fn reject_xml_dtd_entities(raw: &str) -> SocialResult<()> {
    let trimmed = raw.trim_start_matches('\u{feff}').trim_start();
    if !trimmed.starts_with('<') {
        return Ok(());
    }
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'<' && bytes[i + 1] == b'!' {
            let after = &trimmed[i + 2..];
            let decl = after.trim_start();
            let prefix: String = decl
                .chars()
                .take(8)
                .map(|c| c.to_ascii_uppercase())
                .collect();
            if prefix.starts_with("DOCTYPE") {
                return Err(SocialError::InvalidInput(
                    "feed rejected: <!DOCTYPE declarations are forbidden".to_string(),
                ));
            }
            if prefix.starts_with("ENTITY") {
                return Err(SocialError::InvalidInput(
                    "feed rejected: <!ENTITY declarations are forbidden".to_string(),
                ));
            }
        }
        i += 1;
    }
    Ok(())
}

/// Parses an RSS (0.9x/1.0/2.0), Atom, or JSON Feed document using `feed-rs`.
///
/// Security and resource invariants:
/// - Rejects payloads exceeding [`MAX_FEED_BYTES`] (4 MiB).
/// - Rejects XML documents containing `<!DOCTYPE` or `<!ENTITY` declarations.
/// - Caps returned entries at [`MAX_FEED_ENTRIES`] (100).
/// - Strips HTML from summaries and truncates them to 400 characters.
pub fn parse_feed_entries_rs(raw: &str, source: &str) -> SocialResult<Vec<FeedEntry>> {
    if raw.len() > MAX_FEED_BYTES {
        return Err(SocialError::InvalidInput(format!(
            "feed payload exceeds maximum size of {MAX_FEED_BYTES} bytes"
        )));
    }
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(SocialError::Parse {
            source_name: source.to_string(),
            detail: "feed payload is empty".to_string(),
        });
    }
    reject_xml_dtd_entities(trimmed)?;

    let feed = feed_rs::parser::parse(trimmed.as_bytes()).map_err(|e| SocialError::Parse {
        source_name: source.to_string(),
        detail: e.to_string(),
    })?;

    let mut out = Vec::new();
    for entry in feed.entries.into_iter().take(MAX_FEED_ENTRIES) {
        let title = entry
            .title
            .map(|t| decode_xml_entities(&t.content).trim().to_string())
            .unwrap_or_default();
        let url = entry
            .links
            .into_iter()
            .map(|l| decode_xml_entities(&l.href).trim().to_string())
            .find(|u| !u.is_empty())
            .unwrap_or_default();
        if title.is_empty() && url.is_empty() {
            continue;
        }
        let raw_summary = entry
            .summary
            .map(|s| s.content)
            .or_else(|| entry.content.and_then(|c| c.body))
            .unwrap_or_default();
        let summary = truncate_chars(&decode_xml_entities(&strip_html_tags(&raw_summary)), 400);
        let published = entry
            .published
            .or(entry.updated)
            .map(|dt| dt.timestamp().to_string());
        let author = entry
            .authors
            .into_iter()
            .filter_map(|p| p.name.or(p.email))
            .map(|s| decode_xml_entities(&s).trim().to_string())
            .find(|s| !s.is_empty());
        out.push(FeedEntry {
            title,
            url,
            summary,
            published,
            author,
            source: source.to_string(),
        });
    }
    Ok(out)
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

    #[test]
    fn feeds_toml_overlay_takes_precedence_over_legacy_news_toml() {
        let dir =
            std::env::temp_dir().join(format!("bs_feeds_overlay_prec_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        // Legacy news.toml only -> resolves to "news".
        std::fs::write(
            dir.join("news.toml"),
            "[[feeds]]\n\
             id = \"legacy-news\"\n\
             name = \"Legacy News\"\n\
             url = \"https://legacy.example.com/feed.xml\"\n",
        )
        .expect("write news.toml");
        assert_eq!(resolve_feed_overlay_name(&dir), "news");
        let legacy_loaded = load_news_overlay_from(&dir);
        assert!(legacy_loaded.items.iter().any(|f| f.id == "legacy-news"));

        // Adding feeds.toml -> takes precedence over news.toml.
        std::fs::write(
            dir.join("feeds.toml"),
            "[[feeds]]\n\
             id = \"preferred-feeds\"\n\
             name = \"Preferred Feeds\"\n\
             url = \"https://feeds.example.com/rss.xml\"\n",
        )
        .expect("write feeds.toml");
        assert_eq!(resolve_feed_overlay_name(&dir), "feeds");
        let preferred_loaded = load_news_overlay_from(&dir);
        assert!(
            preferred_loaded
                .items
                .iter()
                .any(|f| f.id == "preferred-feeds")
        );
        assert!(!preferred_loaded.items.iter().any(|f| f.id == "legacy-news"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_opml_bounded_rejects_doctype_and_entity() {
        let with_doctype =
            r#"<!DOCTYPE opml SYSTEM "http://evil.example/dtd"><opml><body/></opml>"#;
        let err = parse_opml_bounded(with_doctype).expect_err("DOCTYPE must be rejected");
        assert!(err.to_string().contains("DOCTYPE"));

        let with_entity = r#"<opml><body>&xxe;</body></opml>"#;
        let err = parse_opml_bounded(with_entity).expect_err("custom entity must be rejected");
        assert!(err.to_string().contains("ENTITY") || err.to_string().contains("entity"));

        let with_attr_entity = r#"<opml><body><outline text="&xxe;" xmlUrl="https://example.com/f.xml"/></body></opml>"#;
        let err =
            parse_opml_bounded(with_attr_entity).expect_err("attribute entity must be rejected");
        assert!(err.to_string().contains("entity"));
    }

    #[test]
    fn parse_opml_bounded_allows_exact_depth_16_and_skips_non_http() {
        let mut xml = String::from("<opml><body>");
        for i in 0..(MAX_OPML_DEPTH - 1) {
            xml.push_str(&format!(r#"<outline text="level{i}">"#));
        }
        xml.push_str(r#"<outline text="Leaf" xmlUrl="https://example.com/leaf.xml?a=1&amp;b=2"/>"#);
        xml.push_str(r#"<outline text="BadScheme" xmlUrl="javascript:alert(1)"/>"#);
        for _ in 0..(MAX_OPML_DEPTH - 1) {
            xml.push_str("</outline>");
        }
        xml.push_str("</body></opml>");
        let res = parse_opml_bounded(&xml).expect("exact depth 16 should pass");
        assert_eq!(res.feeds.len(), 1);
        assert_eq!(res.feeds[0].url, "https://example.com/leaf.xml?a=1&b=2");
        assert_eq!(res.feeds[0].category, "level14");
    }

    #[test]
    fn parse_opml_bounded_enforces_depth_limit() {
        let mut xml = String::from("<opml><body>");
        for i in 0..=MAX_OPML_DEPTH {
            xml.push_str(&format!(r#"<outline text="level{i}">"#));
        }
        for _ in 0..=MAX_OPML_DEPTH {
            xml.push_str("</outline>");
        }
        xml.push_str("</body></opml>");
        let err = parse_opml_bounded(&xml).expect_err("depth > 16 must be rejected");
        assert!(err.to_string().contains("depth"));
    }

    #[test]
    fn parse_opml_bounded_caps_feeds_and_tags_fallback_urls() {
        let mut xml = String::from(r#"<opml><body><outline text="Tech">"#);
        for i in 0..30 {
            xml.push_str(&format!(
                r#"<outline text="Feed {i}" xmlUrl="https://example.com/feed/{i}.xml"/>"#
            ));
        }
        xml.push_str("</outline></body></opml>");
        let res = parse_opml_bounded(&xml).expect("valid opml");
        assert_eq!(res.feeds.len(), MAX_FEEDS_PER_QUERY);
        assert_eq!(res.truncated_feed_cap, Some(MAX_FEEDS_PER_QUERY));
        assert_eq!(res.feeds[0].category, "Tech");
        assert!(!res.feeds[0].url_is_fallback);

        let fallback_xml = r#"<opml><body>
            <outline text="Site Only" htmlUrl="https://blog.example.com/?a=1&amp;b=2"/>
        </body></opml>"#;
        let fb = parse_opml_bounded(fallback_xml).expect("fallback opml");
        assert_eq!(fb.feeds.len(), 1);
        assert!(fb.feeds[0].url_is_fallback);
        assert_eq!(fb.feeds[0].url, "https://blog.example.com/?a=1&b=2");
        assert_eq!(fb.truncated_feed_cap, None);

        let sel = select_news_feeds_bounded(None, Some("technology"), 40);
        assert_eq!(sel.feeds.len(), MAX_FEEDS_PER_QUERY);
        assert_eq!(sel.truncated_feed_cap, Some(MAX_FEEDS_PER_QUERY));
    }

    #[test]
    fn parse_feed_entries_rs_parses_rss2() {
        let rss = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0">
  <channel>
    <title>Example RSS</title>
    <link>https://example.com/</link>
    <description>Demo RSS feed</description>
    <item>
      <title>Rust 1.101 Released</title>
      <link>https://blog.rust-lang.org/2026/12/24/Rust-1.101.0/</link>
      <description><![CDATA[<p>Highlights include <b>trim-paths</b>.</p>]]></description>
      <pubDate>Thu, 24 Dec 2026 12:00:00 +0000</pubDate>
      <author>rust-team@example.com</author>
    </item>
  </channel>
</rss>"#;
        let entries = parse_feed_entries_rs(rss, "rust-rss").expect("RSS 2.0 parse");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Rust 1.101 Released");
        assert_eq!(
            entries[0].url,
            "https://blog.rust-lang.org/2026/12/24/Rust-1.101.0/"
        );
        assert_eq!(entries[0].source, "rust-rss");
        assert!(entries[0].summary.contains("trim-paths"));
        assert!(!entries[0].summary.contains("<p>"));
        assert!(entries[0].published.is_some());
    }

    #[test]
    fn parse_feed_entries_rs_parses_atom() {
        let atom = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Example Atom</title>
  <id>urn:uuid:12345678-1234-5678-1234-567812345678</id>
  <updated>2026-12-25T10:00:00Z</updated>
  <entry>
    <title>Atom Story</title>
    <id>urn:uuid:87654321-4321-8765-4321-876543218765</id>
    <updated>2026-12-25T09:30:00Z</updated>
    <link rel="alternate" href="https://example.com/atom-story"/>
    <author><name>Ada Lovelace</name></author>
    <summary>Short &amp; clear summary.</summary>
  </entry>
</feed>"#;
        let entries = parse_feed_entries_rs(atom, "example-atom").expect("Atom parse");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Atom Story");
        assert_eq!(entries[0].url, "https://example.com/atom-story");
        assert_eq!(entries[0].author.as_deref(), Some("Ada Lovelace"));
        assert_eq!(entries[0].summary, "Short & clear summary.");
        assert!(entries[0].published.is_some());
    }

    #[test]
    fn parse_feed_entries_rs_parses_json_feed() {
        let json_feed = r#"{
  "version": "https://jsonfeed.org/version/1.1",
  "title": "Example JSON Feed",
  "home_page_url": "https://example.com/",
  "items": [
    {
      "id": "item-1",
      "url": "https://example.com/json-item",
      "title": "JSON Feed Story",
      "content_text": "Parsed directly via feed-rs.",
      "date_published": "2026-12-26T08:00:00Z",
      "authors": [{ "name": "Grace Hopper" }]
    }
  ]
}"#;
        let entries = parse_feed_entries_rs(json_feed, "example-json").expect("JSON Feed parse");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "JSON Feed Story");
        assert_eq!(entries[0].url, "https://example.com/json-item");
        assert_eq!(entries[0].author.as_deref(), Some("Grace Hopper"));
        assert_eq!(entries[0].summary, "Parsed directly via feed-rs.");
        assert!(entries[0].published.is_some());
    }

    #[test]
    fn parse_feed_entries_rs_rejects_malformed_and_dtd() {
        assert!(matches!(
            parse_feed_entries_rs("", "empty"),
            Err(SocialError::Parse { .. })
        ));
        assert!(matches!(
            parse_feed_entries_rs("not a feed at all", "bad"),
            Err(SocialError::Parse { .. })
        ));
        assert!(matches!(
            parse_feed_entries_rs(
                r#"<!DOCTYPE rss SYSTEM "http://evil.example/dtd"><rss version="2.0"><channel/></rss>"#,
                "dtd"
            ),
            Err(SocialError::InvalidInput(_))
        ));
        assert!(matches!(
            parse_feed_entries_rs(
                r#"<rss version="2.0"><!ENTITY lol "lol"><channel/></rss>"#,
                "entity"
            ),
            Err(SocialError::InvalidInput(_))
        ));
    }

    #[test]
    fn parse_feed_entries_rs_caps_entries_at_max() {
        let mut items = String::new();
        for i in 0..(MAX_FEED_ENTRIES + 10) {
            items.push_str(&format!(
                "<item><title>Item {i}</title><link>https://example.com/{i}</link></item>"
            ));
        }
        let rss = format!(
            r#"<rss version="2.0"><channel><title>Big</title><link>https://example.com</link><description>Big</description>{items}</channel></rss>"#
        );
        let entries = parse_feed_entries_rs(&rss, "big").expect("parse big rss");
        assert_eq!(entries.len(), MAX_FEED_ENTRIES);
    }
}

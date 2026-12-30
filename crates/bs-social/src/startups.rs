#![forbid(unsafe_code)]
//! Startup launch directories and YC directory search (`bs startups --mode launches`).
//!
//! Global funding, grants, awarded R&D precedent, launch directory indexes,
//! `[profile]` eligibility scoring, and `.ics` export live in `grants.rs`.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    api_get, elapsed_ms, encode_param, error_to_diagnostic, fetch_json, fetch_text,
    parse_feed_entries, strip_html_tags, truncate_chars,
};

/// Overlay entry schema for user-defined `startups.toml` / `startups.json` (`[[sources]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupOverlayEntry {
    /// Stable unique identifier (used for override and `disable` tombstones).
    pub id: String,
    /// Display name of the startup/grant directory or feed.
    pub name: String,
    /// Public directory or feed URL.
    #[serde(default)]
    pub url: String,
    /// Optional ISO-2 country code or `"GLOBAL"`.
    #[serde(default)]
    pub country: String,
    /// Optional source kind (`"directory"`, `"grant"`, `"rss"`, `"accelerator"`).
    #[serde(default)]
    pub kind: String,
}

impl OverlayEntry for StartupOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        if self.url.trim().is_empty() {
            Vec::new()
        } else {
            vec![self.url.as_str()]
        }
    }
}

/// Loads `startups.toml` / `startups.json` from the active sources directory (fail-safe).
#[must_use]
pub fn load_startups_overlay() -> LoadedOverlay<StartupOverlayEntry> {
    match resolve_sources_dir() {
        Some(dir) => load_startups_overlay_from(&dir),
        None => LoadedOverlay {
            items: Vec::new(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        },
    }
}

/// Loads `startups.toml` / `startups.json` from an explicit directory (fail-safe).
#[must_use]
pub fn load_startups_overlay_from(dir: &Path) -> LoadedOverlay<StartupOverlayEntry> {
    load_overlay_dir(dir, "startups", "sources", Vec::new())
}

/// Startup directory source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupDirectory {
    /// Y Combinator public company directory.
    YCombinator,
    /// Hacker News Show HN launches.
    ShowHn,
    /// Product Hunt launch feed.
    ProductHunt,
}

impl StartupDirectory {
    /// All built-in startup directories.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![Self::YCombinator, Self::ShowHn, Self::ProductHunt]
    }

    /// Canonical snake_case directory identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::YCombinator => "yc",
            Self::ShowHn => "show_hn",
            Self::ProductHunt => "product_hunt",
        }
    }
}

/// Query parameters for `bs startups`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupQuery {
    /// Startup name, sector, or keyword.
    pub query: String,
    /// Optional YC batch filter (e.g. `"W24"`, `"S25"`).
    pub batch: Option<String>,
    /// Directories to query (defaults to all).
    #[serde(default)]
    pub directories: Vec<StartupDirectory>,
    /// Maximum items per directory.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

const fn default_limit() -> usize {
    15
}

impl StartupQuery {
    /// Creates a startup directory query across YC, Show HN, and Product Hunt.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            batch: None,
            directories: StartupDirectory::all(),
            limit: 15,
        }
    }
}

/// Normalized startup or launch entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupItem {
    /// Startup or product name.
    pub name: String,
    /// One-line description or tagline.
    pub tagline: String,
    /// Website or launch URL.
    pub url: String,
    /// Originating directory (`"yc"`, `"show_hn"`, `"product_hunt"`).
    pub directory: String,
    /// YC batch (e.g. `"W24"`) if applicable.
    pub batch: Option<String>,
    /// Industry or topic tags.
    pub tags: Vec<String>,
    /// Headquarters / location if known.
    pub location: Option<String>,
    /// Team size if known.
    pub team_size: Option<u32>,
    /// Launch timestamp if available.
    pub launched_at: Option<String>,
}

/// Searches YC directory, Show HN, and Product Hunt launch feeds concurrently.
pub async fn search_startups(
    fetcher: Arc<dyn Fetcher>,
    query: StartupQuery,
) -> SocialResult<SocialSearchResponse<StartupItem>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let dirs = if query.directories.is_empty() {
        StartupDirectory::all()
    } else {
        query.directories.clone()
    };
    let limit = query.limit.clamp(1, 50);
    let disabled = load_startups_overlay().disabled_ids;
    let mut set: JoinSet<(&'static str, SocialResult<Vec<StartupItem>>)> = JoinSet::new();

    for dir in dirs {
        let slug = match dir {
            StartupDirectory::YCombinator => "yc",
            StartupDirectory::ShowHn => "show_hn",
            StartupDirectory::ProductHunt => "product_hunt",
        };
        if disabled.iter().any(|id| {
            id.eq_ignore_ascii_case(slug)
                || (slug == "yc" && id.eq_ignore_ascii_case("y_combinator"))
        }) {
            continue;
        }
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        let batch = query.batch.clone();
        match dir {
            StartupDirectory::YCombinator => {
                set.spawn(async move {
                    (
                        "yc",
                        fetch_yc_directory(&*f, &q, batch.as_deref(), limit).await,
                    )
                });
            }
            StartupDirectory::ShowHn => {
                set.spawn(async move { ("show_hn", fetch_show_hn(&*f, &q, limit).await) });
            }
            StartupDirectory::ProductHunt => {
                set.spawn(async move { ("product_hunt", fetch_ph_launches(&*f, &q, limit).await) });
            }
        }
    }

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_dir, Ok(batch))) => items.extend(batch),
            Ok((dir, Err(err))) => warnings.push(error_to_diagnostic(dir, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "startups".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    items.truncate(limit);

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

#[derive(Deserialize)]
struct YcCompany {
    name: String,
    one_liner: Option<String>,
    long_description: Option<String>,
    website: Option<String>,
    url: Option<String>,
    batch: Option<String>,
    tags: Option<Vec<String>>,
    all_locations: Option<String>,
    team_size: Option<i64>,
}

async fn fetch_yc_directory(
    fetcher: &dyn Fetcher,
    q: &str,
    batch_filter: Option<&str>,
    limit: usize,
) -> SocialResult<Vec<StartupItem>> {
    let mut req = api_get("https://yc-oss.github.io/api/companies/all.json");
    req.max_bytes = 16 * 1024 * 1024;
    let companies: Vec<YcCompany> = fetch_json(fetcher, req, "yc").await?;
    let needle = q.to_ascii_lowercase();
    let batch_needle = batch_filter.map(|b| b.trim().to_ascii_lowercase());

    Ok(companies
        .into_iter()
        .filter(|c| {
            if let Some(ref bn) = batch_needle
                && !c
                    .batch
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains(bn)
            {
                return false;
            }
            let hay = format!(
                "{} {} {} {}",
                c.name,
                c.one_liner.as_deref().unwrap_or(""),
                c.long_description.as_deref().unwrap_or(""),
                c.tags.as_deref().unwrap_or(&[]).join(" ")
            )
            .to_ascii_lowercase();
            hay.contains(&needle)
        })
        .take(limit)
        .map(|c| StartupItem {
            name: c.name,
            tagline: truncate_chars(c.one_liner.as_deref().unwrap_or(""), 240),
            url: c
                .website
                .filter(|w| !w.is_empty())
                .or(c.url)
                .unwrap_or_default(),
            directory: "yc".to_string(),
            batch: c.batch,
            tags: c.tags.unwrap_or_default(),
            location: c.all_locations,
            team_size: c.team_size.and_then(|n| u32::try_from(n).ok()),
            launched_at: None,
        })
        .collect())
}

#[derive(Deserialize)]
struct ShowHnResponse {
    hits: Vec<ShowHnHit>,
}

#[derive(Deserialize)]
struct ShowHnHit {
    #[serde(rename = "objectID")]
    object_id: String,
    title: Option<String>,
    url: Option<String>,
    story_text: Option<String>,
    created_at: Option<String>,
}

async fn fetch_show_hn(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<StartupItem>> {
    let url = format!(
        "https://hn.algolia.com/api/v1/search?query={}&tags=show_hn&hitsPerPage={limit}",
        encode_param(q)
    );
    let resp: ShowHnResponse = fetch_json(fetcher, api_get(url), "show_hn").await?;
    Ok(resp
        .hits
        .into_iter()
        .filter_map(|h| {
            let title = h.title?;
            let link = h
                .url
                .filter(|u| !u.is_empty())
                .unwrap_or_else(|| format!("https://news.ycombinator.com/item?id={}", h.object_id));
            Some(StartupItem {
                name: title
                    .strip_prefix("Show HN: ")
                    .unwrap_or(&title)
                    .to_string(),
                tagline: truncate_chars(
                    &strip_html_tags(h.story_text.as_deref().unwrap_or("")),
                    240,
                ),
                url: link,
                directory: "show_hn".to_string(),
                batch: None,
                tags: vec!["show_hn".to_string()],
                location: None,
                team_size: None,
                launched_at: h.created_at,
            })
        })
        .collect())
}

async fn fetch_ph_launches(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<StartupItem>> {
    let xml = fetch_text(
        fetcher,
        api_get("https://www.producthunt.com/feed"),
        "product_hunt",
    )
    .await?;
    let needle = q.to_ascii_lowercase();
    Ok(parse_feed_entries(&xml, "product_hunt")
        .into_iter()
        .filter(|e| {
            e.title.to_ascii_lowercase().contains(&needle)
                || e.summary.to_ascii_lowercase().contains(&needle)
        })
        .take(limit)
        .map(|e| StartupItem {
            name: e.title,
            tagline: strip_ph_tagline_suffix(&e.summary),
            url: e.url,
            directory: "product_hunt".to_string(),
            batch: None,
            tags: Vec::new(),
            location: None,
            team_size: None,
            launched_at: e.published,
        })
        .collect())
}

fn strip_ph_tagline_suffix(raw: &str) -> String {
    let trimmed = raw.trim();
    for suffix in ["Discussion | Link", "| Link"] {
        if let Some(prefix) = trimmed.strip_suffix(suffix) {
            return prefix.trim_end().to_string();
        }
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn startups_searches_yc_show_hn_and_product_hunt() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "yc-oss.github.io",
                    r#"[{"name":"VectorDB","one_liner":"Fast Rust vector DB","website":"https://vectordb.example","batch":"W24","tags":["AI","Developer Tools"],"all_locations":"San Francisco, CA","team_size":4}]"#,
                )
                .with_json(
                    "hn.algolia.com",
                    r#"{"hits":[{"objectID":"99","title":"Show HN: VectorDB in Rust","url":"https://github.com/ex/vdb","story_text":"Built with Rust","created_at":"2025-01-01T00:00:00Z"}]}"#,
                )
                .with_xml(
                    "producthunt.com",
                    r#"<rss><channel><item><title>VectorDB Launch</title><link>https://ph.example/vdb</link><description>Rust search</description></item></channel></rss>"#,
                ),
        );

        let mut q = StartupQuery::new("rust");
        q.batch = Some("W24".to_string());
        let res = search_startups(mock.clone(), q).await.expect("startups");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 3);
        assert!(
            res.items
                .iter()
                .any(|s| s.directory == "yc" && s.batch.as_deref() == Some("W24"))
        );
        assert!(res.items.iter().any(|s| s.directory == "show_hn"));
        assert!(res.items.iter().any(|s| s.directory == "product_hunt"));
    }
}

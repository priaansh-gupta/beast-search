#![forbid(unsafe_code)]
//! Reddit subreddit/global search and `.json` thread + comment-tree extraction.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::reddit_fallback::{
    MAX_REDDIT_COMMENTS, MAX_REDDIT_DEPTH, REDDIT_MAX_CONCURRENT_PER_HOST, build_comment_tree,
    parse_archive_comments_option,
};
use crate::reddit_fallback::{
    apply_reddit_session, clamp_thread_limits, extract_post_id_from_url, fetch_thread_archive,
    fetch_user_comments_archive, fetch_user_posts_archive, search_reddit_zero_key, timed_api_get,
};
use crate::session::SocialSessionConfig;
use crate::types::{
    AuthFallbackConfig, PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse,
};
use crate::util::{api_get, elapsed_ms, encode_param, fetch_json, truncate_chars};

/// Overlay entry schema for user-defined `forums.toml` / `forums.json` (`[[sources]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForumOverlayEntry {
    /// Stable unique identifier (used for override and `disable` tombstones).
    pub id: String,
    /// Display name of the forum or community source.
    pub name: String,
    /// Public forum URL or RSS/JSON endpoint.
    #[serde(default)]
    pub url: String,
    /// Optional source kind (`"reddit"`, `"rss"`, `"discourse"`, `"forum"`).
    #[serde(default)]
    pub kind: String,
    /// Optional topic/community tags.
    #[serde(default)]
    pub tags: Vec<String>,
}

impl OverlayEntry for ForumOverlayEntry {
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

/// Loads `forums.toml` / `forums.json` from the active sources directory (fail-safe).
#[must_use]
pub fn load_forums_overlay() -> LoadedOverlay<ForumOverlayEntry> {
    match resolve_sources_dir() {
        Some(dir) => load_forums_overlay_from(&dir),
        None => LoadedOverlay {
            items: Vec::new(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        },
    }
}

/// Loads `forums.toml` / `forums.json` from an explicit directory (fail-safe).
#[must_use]
pub fn load_forums_overlay_from(dir: &Path) -> LoadedOverlay<ForumOverlayEntry> {
    load_overlay_dir(dir, "forums", "sources", Vec::new())
}

/// Returns the set of disabled built-in forum/platform IDs from `forums.toml` / `forums.json`.
#[must_use]
pub fn disabled_forum_source_ids() -> Vec<String> {
    load_forums_overlay().disabled_ids
}

/// Sort order for Reddit search queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RedditSort {
    /// Relevance ranking (default).
    #[default]
    Relevance,
    /// Currently hot posts.
    Hot,
    /// Top-scoring posts.
    Top,
    /// Newest posts.
    New,
    /// Most commented posts.
    Comments,
}

impl RedditSort {
    /// Query parameter value for Reddit `.json` endpoints.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Relevance => "relevance",
            Self::Hot => "hot",
            Self::Top => "top",
            Self::New => "new",
            Self::Comments => "comments",
        }
    }
}

/// Time window filter for Reddit search queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RedditTime {
    /// Past hour.
    Hour,
    /// Past 24 hours.
    Day,
    /// Past week.
    Week,
    /// Past month.
    Month,
    /// Past year.
    Year,
    /// All time (default).
    #[default]
    All,
}

impl RedditTime {
    /// Query parameter value for Reddit `.json` endpoints.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
            Self::All => "all",
        }
    }
}

/// Query parameters for `bs reddit`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedditSearchQuery {
    /// Search terms.
    pub query: String,
    /// Optional subreddit name (without `r/`).
    pub subreddit: Option<String>,
    /// Sort mode.
    #[serde(default)]
    pub sort: RedditSort,
    /// Time filter.
    #[serde(default)]
    pub time: RedditTime,
    /// Maximum posts to return.
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Optional session cookies / CDP fallback config.
    #[serde(default)]
    pub auth: AuthFallbackConfig,
    /// Optional Reddit OAuth bearer token for `oauth.reddit.com`.
    #[serde(default)]
    pub oauth_token: Option<String>,
    /// When `true`, trims redundant URL/metadata fields from list outputs to reduce LLM token usage.
    #[serde(default)]
    pub text_only: bool,
}

const fn default_limit() -> usize {
    25
}

impl RedditSearchQuery {
    /// Creates a global Reddit search query.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            subreddit: None,
            sort: RedditSort::Relevance,
            time: RedditTime::All,
            limit: 25,
            auth: AuthFallbackConfig::default(),
            oauth_token: None,
            text_only: false,
        }
    }
}

/// Normalized Reddit post summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RedditPost {
    /// Reddit post ID (base36).
    pub id: String,
    /// Post title.
    pub title: String,
    /// Subreddit name (without `r/`).
    pub subreddit: String,
    /// Author username.
    pub author: String,
    /// Net upvote score.
    pub score: i64,
    /// Upvote ratio (`0.0..=1.0`).
    pub upvote_ratio: Option<f64>,
    /// Total comment count.
    pub num_comments: i64,
    /// Canonical Reddit permalink URL.
    pub permalink: String,
    /// External link URL or self-post URL.
    pub url: String,
    /// Truncated self-text body.
    pub selftext: String,
    /// Unix epoch seconds (`created_utc`).
    pub created_utc: f64,
}

/// Nested Reddit comment node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RedditComment {
    /// Comment ID.
    pub id: String,
    /// Author username.
    pub author: String,
    /// Comment body text.
    pub body: String,
    /// Net upvote score.
    pub score: i64,
    /// Nesting depth (`0` = top-level).
    pub depth: usize,
    /// Unix epoch seconds.
    pub created_utc: f64,
    /// Nested child replies.
    pub replies: Vec<RedditComment>,
}

/// Full Reddit thread with post metadata and extracted comment tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RedditThread {
    /// Root submission post.
    pub post: RedditPost,
    /// Nested comment tree.
    pub comments: Vec<RedditComment>,
    /// Non-fatal diagnostics (e.g., comment count mismatch when archive omits replies).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Searches Reddit using optional user OAuth/cookies first, then zero-key PullPush /
/// Arctic Shift archives, and finally a domain-validated `site:reddit.com` dork.
pub async fn search_reddit(
    fetcher: Arc<dyn Fetcher>,
    query: RedditSearchQuery,
) -> SocialResult<SocialSearchResponse<RedditPost>> {
    let raw_trimmed = query.query.trim();
    if raw_trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let extracted_q = normalize_reddit_search_input(raw_trimmed);
    let trimmed = extracted_q.as_str();
    let started = Instant::now();
    let limit = query.limit.clamp(1, 100);
    let session = SocialSessionConfig::from_env();
    let effective_oauth = query
        .oauth_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| session.reddit_oauth_token());
    let has_cookies =
        !query.auth.cookies.is_empty() || !session.cookies_for_platform("reddit").is_empty();
    let mut initial_warning: Option<PlatformDiagnostic> = None;

    // (a) Optional user OAuth/cookie -> live Reddit JSON API.
    if effective_oauth.is_some() || has_cookies {
        let url = build_live_search_url(&query, trimmed, limit, effective_oauth.is_some());
        let mut req = api_get(url);
        apply_reddit_session(
            &mut req,
            &query.auth,
            query.oauth_token.as_deref(),
            &session,
        );
        match fetch_json::<Value>(&*fetcher, req, "reddit").await {
            Ok(listing) => {
                let posts = extract_listing_posts(&listing);
                if !posts.is_empty() {
                    let items = if query.text_only {
                        posts.into_iter().map(trim_post_text_only).collect()
                    } else {
                        posts
                    };
                    return Ok(SocialSearchResponse {
                        query: trimmed.to_string(),
                        items,
                        warnings: Vec::new(),
                        elapsed_ms: elapsed_ms(started),
                        demand: None,
                    });
                }
                initial_warning = Some(PlatformDiagnostic::SourceError {
                    platform: "reddit".to_string(),
                    detail: "live Reddit JSON returned empty listing; trying zero-key archives"
                        .to_string(),
                });
            }
            Err(err) => {
                initial_warning = Some(PlatformDiagnostic::SourceError {
                    platform: "reddit".to_string(),
                    detail: format!("live Reddit JSON failed ({err}); trying zero-key archives"),
                });
            }
        }
    }

    // (b)-(d) Zero-key PullPush / Arctic Shift -> domain-validated `site:reddit.com` dork.
    let (mut items, warnings) =
        search_reddit_zero_key(&*fetcher, &query, trimmed, limit, initial_warning).await?;
    if query.text_only {
        items = items.into_iter().map(trim_post_text_only).collect();
    }
    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

fn normalize_reddit_search_input(raw: &str) -> String {
    let trimmed = raw.trim();
    if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
        && let Ok(parsed) = url::Url::parse(trimmed)
        && parsed
            .host_str()
            .is_some_and(|h| h.to_ascii_lowercase().contains("reddit.com"))
        && let Some((_, q)) = parsed
            .query_pairs()
            .find(|(k, v)| k == "q" && !v.trim().is_empty())
    {
        return q.trim().to_string();
    }
    trimmed.to_string()
}

fn build_live_search_url(
    query: &RedditSearchQuery,
    trimmed: &str,
    limit: usize,
    use_oauth_host: bool,
) -> String {
    let base = if use_oauth_host {
        "https://oauth.reddit.com"
    } else {
        "https://www.reddit.com"
    };
    let suffix = if use_oauth_host { "" } else { ".json" };
    match query
        .subreddit
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(sub) => {
            let clean_sub = sub.strip_prefix("r/").unwrap_or(sub);
            format!(
                "{base}/r/{}/search{suffix}?q={}&restrict_sr=1&sort={}&t={}&limit={limit}&raw_json=1",
                encode_param(clean_sub),
                encode_param(trimmed),
                query.sort.as_str(),
                query.time.as_str()
            )
        }
        None => format!(
            "{base}/search{suffix}?q={}&sort={}&t={}&limit={limit}&raw_json=1",
            encode_param(trimmed),
            query.sort.as_str(),
            query.time.as_str()
        ),
    }
}

/// Fetches a Reddit thread and extracts its post + nested comment tree.
///
/// Uses live Reddit JSON API when OAuth/cookies are configured, and Arctic Shift
/// (`/api/comments/search?link_id=...`) zero-key archive otherwise.
pub async fn fetch_reddit_thread(
    fetcher: Arc<dyn Fetcher>,
    url_or_permalink: &str,
    max_depth: usize,
    max_comments: usize,
) -> SocialResult<RedditThread> {
    get_post(fetcher, url_or_permalink, max_depth, max_comments, false).await
}

/// Fetches a Reddit post and its top comments (with optional `text_only` trimming).
pub async fn get_post(
    fetcher: Arc<dyn Fetcher>,
    url_or_permalink: &str,
    max_depth: usize,
    max_comments: usize,
    text_only: bool,
) -> SocialResult<RedditThread> {
    let session = SocialSessionConfig::from_env();
    let has_auth = session.has_auth_for("reddit");

    let mut thread = None;
    if has_auth {
        let json_url =
            normalize_thread_json_url(url_or_permalink, session.reddit_oauth_token().is_some())?;
        let mut req = api_get(json_url);
        apply_reddit_session(&mut req, &AuthFallbackConfig::default(), None, &session);
        if let Ok(listings) = fetch_json::<Vec<Value>>(&*fetcher, req, "reddit").await {
            thread = parse_thread_listings(&listings, max_depth, max_comments);
        }
    }

    if thread.is_none()
        && let Some(link_id) = extract_post_id_from_url(url_or_permalink)
        && let Some((post, comments)) =
            fetch_thread_archive(&*fetcher, &link_id, max_depth, max_comments).await
    {
        thread = Some(RedditThread {
            post,
            comments,
            warnings: Vec::new(),
        });
    }

    let mut thread = match thread {
        Some(t) => t,
        None => {
            let json_url = normalize_thread_json_url(url_or_permalink, false)?;
            let listings: Vec<Value> =
                fetch_json(&*fetcher, timed_api_get(json_url), "reddit").await?;
            parse_thread_listings(&listings, max_depth, max_comments).ok_or_else(|| {
                SocialError::Parse {
                    source_name: "reddit".to_string(),
                    detail: "no post found in thread listing".to_string(),
                }
            })?
        }
    };

    if thread.post.num_comments > 0 && thread.comments.is_empty() {
        thread.warnings.push(format!(
            "post reports {} comment(s), but none could be retrieved from archive/live sources",
            thread.post.num_comments
        ));
    }

    if text_only {
        thread.post = trim_post_text_only(thread.post);
        thread.comments = thread
            .comments
            .into_iter()
            .map(trim_comment_text_only)
            .collect();
    }
    Ok(thread)
}

/// Fetches a Reddit user's recent submissions via Arctic Shift zero-key archive.
pub async fn user_posts(
    fetcher: Arc<dyn Fetcher>,
    username: &str,
    limit: usize,
    text_only: bool,
) -> SocialResult<SocialSearchResponse<RedditPost>> {
    let trimmed = username
        .trim()
        .strip_prefix("u/")
        .unwrap_or(username.trim());
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let posts = fetch_user_posts_archive(&*fetcher, trimmed, limit.clamp(1, 100)).await?;
    let items = if text_only {
        posts.into_iter().map(trim_post_text_only).collect()
    } else {
        posts
    };
    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings: Vec::new(),
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Fetches a Reddit user's recent comments via Arctic Shift zero-key archive.
pub async fn user_comments(
    fetcher: Arc<dyn Fetcher>,
    username: &str,
    limit: usize,
    text_only: bool,
) -> SocialResult<SocialSearchResponse<RedditComment>> {
    let trimmed = username
        .trim()
        .strip_prefix("u/")
        .unwrap_or(username.trim());
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let comments = fetch_user_comments_archive(&*fetcher, trimmed, limit.clamp(1, 100)).await?;
    let items = if text_only {
        comments.into_iter().map(trim_comment_text_only).collect()
    } else {
        comments
    };
    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings: Vec::new(),
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Trims redundant URL and metadata fields from a [`RedditPost`] for compact LLM consumption.
#[must_use]
pub fn trim_post_text_only(mut post: RedditPost) -> RedditPost {
    post.upvote_ratio = None;
    post.permalink.clear();
    post.url.clear();
    post
}

/// Trims timestamp metadata recursively from a [`RedditComment`] for compact LLM consumption.
#[must_use]
pub fn trim_comment_text_only(mut comment: RedditComment) -> RedditComment {
    comment.created_utc = 0.0;
    comment.replies = comment
        .replies
        .into_iter()
        .map(trim_comment_text_only)
        .collect();
    comment
}

/// Parses a Reddit listing JSON comment array, distinguishing an explicit empty
/// `children: []` (`Some(vec![])`) from a missing/invalid listing (`None`).
#[must_use]
pub fn parse_listing_comments_option(
    listing: &Value,
    max_depth: usize,
    max_comments: usize,
) -> Option<Vec<RedditComment>> {
    let _children = listing
        .get("data")
        .and_then(|d| d.get("children"))
        .and_then(Value::as_array)?;
    let (clamped_depth, clamped_comments) = clamp_thread_limits(max_depth, max_comments);
    let mut remaining = clamped_comments;
    Some(extract_comments_from_listing(
        listing,
        0,
        clamped_depth,
        &mut remaining,
    ))
}

fn parse_thread_listings(
    listings: &[Value],
    max_depth: usize,
    max_comments: usize,
) -> Option<RedditThread> {
    let post_listing = listings.first()?;
    let post = extract_listing_posts(post_listing).into_iter().next()?;
    let (clamped_depth, clamped_comments) = clamp_thread_limits(max_depth, max_comments);
    let comments = listings
        .get(1)
        .and_then(|v| parse_listing_comments_option(v, clamped_depth, clamped_comments))
        .unwrap_or_default();
    Some(RedditThread {
        post,
        comments,
        warnings: Vec::new(),
    })
}

fn normalize_thread_json_url(input: &str, use_oauth_host: bool) -> SocialResult<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(SocialError::InvalidInput("empty thread URL".to_string()));
    }
    let host = if use_oauth_host {
        "https://oauth.reddit.com"
    } else {
        "https://www.reddit.com"
    };
    let base = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let parsed = url::Url::parse(trimmed)
            .map_err(|e| SocialError::InvalidInput(format!("invalid Reddit thread URL: {e}")))?;
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(SocialError::InvalidInput(
                "Reddit thread URL must not contain userinfo".to_string(),
            ));
        }
        let parsed_host = parsed
            .host_str()
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if parsed_host != "reddit.com" && !parsed_host.ends_with(".reddit.com") {
            return Err(SocialError::InvalidInput(format!(
                "unsupported Reddit host: {parsed_host}"
            )));
        }
        format!("{host}{}", parsed.path())
    } else if trimmed.starts_with('/') {
        format!("{host}{trimmed}")
    } else {
        format!("{host}/comments/{trimmed}")
    };
    let clean = base
        .split('?')
        .next()
        .unwrap_or(&base)
        .trim_end_matches('/');
    if clean.ends_with(".json") {
        Ok(format!("{clean}?raw_json=1"))
    } else {
        Ok(format!("{clean}.json?raw_json=1"))
    }
}

pub(crate) fn extract_listing_posts(listing: &Value) -> Vec<RedditPost> {
    let Some(children) = listing
        .get("data")
        .and_then(|d| d.get("children"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    children
        .iter()
        .filter_map(|child| child.get("data"))
        .filter_map(parse_post_data)
        .collect()
}

pub(crate) fn parse_post_data(d: &Value) -> Option<RedditPost> {
    let title = d.get("title")?.as_str()?.to_string();
    let id = d
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let subreddit = d
        .get("subreddit")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let author = d
        .get("author")
        .and_then(Value::as_str)
        .unwrap_or("[deleted]")
        .to_string();
    let score = d.get("score").and_then(Value::as_i64).unwrap_or(0);
    let upvote_ratio = d.get("upvote_ratio").and_then(Value::as_f64);
    let num_comments = d.get("num_comments").and_then(Value::as_i64).unwrap_or(0);
    let raw_permalink = d
        .get("permalink")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let permalink = if raw_permalink.starts_with("http") {
        raw_permalink.to_string()
    } else if !raw_permalink.is_empty() {
        format!(
            "https://www.reddit.com/{}",
            raw_permalink.trim_start_matches('/')
        )
    } else if !subreddit.is_empty() && !id.is_empty() {
        format!("https://www.reddit.com/r/{subreddit}/comments/{id}/")
    } else if !id.is_empty() {
        format!("https://www.reddit.com/comments/{id}/")
    } else {
        String::new()
    };
    let raw_url = d.get("url").and_then(Value::as_str).unwrap_or(&permalink);
    let url = if raw_url.starts_with('/') {
        format!("https://www.reddit.com{raw_url}")
    } else if raw_url.is_empty() {
        permalink.clone()
    } else {
        raw_url.to_string()
    };
    let selftext = truncate_chars(d.get("selftext").and_then(Value::as_str).unwrap_or(""), 800);
    let created_utc = d.get("created_utc").and_then(Value::as_f64).unwrap_or(0.0);

    Some(RedditPost {
        id,
        title,
        subreddit,
        author,
        score,
        upvote_ratio,
        num_comments,
        permalink,
        url,
        selftext,
        created_utc,
    })
}

fn extract_comments_from_listing(
    listing: &Value,
    depth: usize,
    max_depth: usize,
    remaining: &mut usize,
) -> Vec<RedditComment> {
    if depth > max_depth || *remaining == 0 {
        return Vec::new();
    }
    let Some(children) = listing
        .get("data")
        .and_then(|d| d.get("children"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for child in children {
        if *remaining == 0 {
            break;
        }
        if child.get("kind").and_then(Value::as_str) != Some("t1") {
            continue;
        }
        let Some(d) = child.get("data") else {
            continue;
        };
        let Some(body) = d.get("body").and_then(Value::as_str) else {
            continue;
        };
        *remaining -= 1;
        let replies = d
            .get("replies")
            .filter(|r| r.is_object())
            .map(|r| extract_comments_from_listing(r, depth + 1, max_depth, remaining))
            .unwrap_or_default();

        out.push(RedditComment {
            id: d
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            author: d
                .get("author")
                .and_then(Value::as_str)
                .unwrap_or("[deleted]")
                .to_string(),
            body: truncate_chars(body, 1200),
            score: d.get("score").and_then(Value::as_i64).unwrap_or(0),
            depth,
            created_utc: d.get("created_utc").and_then(Value::as_f64).unwrap_or(0.0),
            replies,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn reddit_oauth_uses_live_api_with_bearer_header() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "oauth.reddit.com/r/rust/search",
            r#"{"data":{"children":[{"data":{"id":"abc","title":"Async Traits","subreddit":"rust","author":"ferris","score":120,"upvote_ratio":0.97,"num_comments":15,"permalink":"/r/rust/comments/abc/async/","url":"https://www.reddit.com/r/rust/comments/abc/async/","selftext":"Great news","created_utc":1700000000.0}}]}}"#,
        ));

        let mut q = RedditSearchQuery::new("async");
        q.subreddit = Some("r/rust".to_string());
        q.sort = RedditSort::Top;
        q.time = RedditTime::Week;
        q.oauth_token = Some("tok_test".to_string());
        let res = search_reddit(mock.clone(), q).await.expect("reddit oauth");
        mock.assert_no_fallbacks();
        let req = &mock.recorded_requests()[0];
        assert!(req.url.contains("oauth.reddit.com/r/rust/search"));
        assert!(req.url.contains("sort=top&t=week"));
        assert!(
            req.headers
                .iter()
                .any(|(k, v)| k == "Authorization" && v == "Bearer tok_test")
        );
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].title, "Async Traits");
    }

    #[tokio::test]
    async fn reddit_zero_key_global_uses_pullpush() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "api.pullpush.io/reddit/search/submission/",
            r#"{"data":[
              {"id":"pp1","title":"Global Rust Post","subreddit":"rust","author":"ferris","score":42,"num_comments":7,"permalink":"/r/rust/comments/pp1/global/","url":"/r/rust/comments/pp1/global/","selftext":"hello","created_utc":1700000000},
              {"id":"pp1","title":"Duplicate Rust Post","subreddit":"rust","author":"ferris","score":40,"num_comments":6,"permalink":"/r/rust/comments/pp1/global/","url":"/r/rust/comments/pp1/global/","selftext":"dup","created_utc":1700000000}
            ]}"#,
        ));

        let res = search_reddit(mock.clone(), RedditSearchQuery::new("rust"))
            .await
            .expect("pullpush");
        mock.assert_no_fallbacks();
        assert!(mock.recorded_requests()[0].url.contains("api.pullpush.io"));
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].id, "pp1");
        assert_eq!(
            res.items[0].url,
            "https://www.reddit.com/r/rust/comments/pp1/global/"
        );
    }

    #[tokio::test]
    async fn reddit_zero_key_subreddit_and_author_use_arctic_shift() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "arctic-shift.photon-reddit.com/api/posts/search",
            r#"{"data":[{"id":"as1","title":"Subreddit Post","subreddit":"rust","author":"ferris","score":99,"num_comments":12,"permalink":"/r/rust/comments/as1/sub/","selftext":"body","created_utc":1700000000}]}"#,
        ));

        let mut q = RedditSearchQuery::new("author:ferris async");
        q.subreddit = Some("rust".to_string());
        let res = search_reddit(mock.clone(), q).await.expect("arctic shift");
        mock.assert_no_fallbacks();
        let req_url = &mock.recorded_requests()[0].url;
        assert!(req_url.contains("arctic-shift.photon-reddit.com/api/posts/search"));
        assert!(req_url.contains("subreddit=rust"));
        assert!(req_url.contains("author=ferris"));
        assert!(req_url.contains("query=async"));
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].id, "as1");
    }

    #[tokio::test]
    async fn reddit_thread_uses_arctic_shift_comments_and_nests_replies() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "arctic-shift.photon-reddit.com/api/posts/search",
                    r#"{"data":[{"id":"xyz","title":"Thread Title","subreddit":"rust","author":"op","score":50,"num_comments":2,"permalink":"/r/rust/comments/xyz/t/","selftext":"Body","created_utc":1700000000}]}"#,
                )
                .with_json(
                    "arctic-shift.photon-reddit.com/api/comments/search",
                    r#"{"data":[
                      {"id":"c1","parent_id":"t3_xyz","author":"u1","body":"Top comment","score":10,"created_utc":1700000010},
                      {"id":"c2","parent_id":"t1_c1","author":"u2","body":"Nested reply","score":3,"created_utc":1700000020}
                    ]}"#,
                ),
        );

        let thread = fetch_reddit_thread(mock.clone(), "/r/rust/comments/xyz/t/", 4, 20)
            .await
            .expect("thread");
        mock.assert_no_fallbacks();
        assert_eq!(thread.post.title, "Thread Title");
        assert_eq!(thread.comments.len(), 1);
        assert_eq!(thread.comments[0].replies.len(), 1);
        assert_eq!(thread.comments[0].replies[0].depth, 1);
        assert_eq!(thread.comments[0].replies[0].body, "Nested reply");
    }

    #[tokio::test]
    async fn reddit_dork_fallback_strictly_filters_non_reddit_domains() {
        let dork_html = r#"<html><body>
            <div class="result"><a class="result__a" href="https://duckduckgo.com/l/?uddg=https%3A%2F%2Fevil-example.com%2Fr%2Frust%2Fcomments%2Ffake%2F">Fake hit</a><div class="result__snippet">bad</div></div>
            <div class="result"><a class="result__a" href="https://duckduckgo.com/l/?uddg=https%3A%2F%2Fwww.reddit.com%2Fr%2Frust%2Fcomments%2Fxyz%2Fhello%2F">Hello from dork</a><div class="result__snippet">Snippet body</div></div>
        </body></html>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_status("api.pullpush.io", 503, "text/plain", "down")
                .with_html("html.duckduckgo.com", dork_html),
        );

        let res = search_reddit(mock.clone(), RedditSearchQuery::new("hello"))
            .await
            .expect("dork fallback");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].subreddit, "rust");
        assert_eq!(res.items[0].id, "xyz");
        assert!(
            res.items[0]
                .url
                .starts_with("https://www.reddit.com/r/rust/")
        );
        assert!(!res.warnings.is_empty());
    }

    #[tokio::test]
    async fn reddit_pullpush_dedups_crossposts_by_canonical_url() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "api.pullpush.io/reddit/search/submission/",
            r#"{"data":[
              {"id":"p1","title":"Rust 1.90 Released","subreddit":"rust","author":"a","score":100,"num_comments":20,"permalink":"/r/rust/comments/p1/x/","url":"https://blog.rust-lang.org/2026/release/?utm_source=reddit","selftext":"first","created_utc":1700000000},
              {"id":"p2","title":"Rust 1.90 Released (crosspost)","subreddit":"programming","author":"b","score":50,"num_comments":5,"permalink":"/r/programming/comments/p2/x/","url":"https://blog.rust-lang.org/2026/release","selftext":"dup","created_utc":1700000010}
            ]}"#,
        ));

        let mut q = RedditSearchQuery::new("rust 1.90");
        q.text_only = true;
        let res = search_reddit(mock.clone(), q).await.expect("dedup");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].id, "p1");
        assert!(res.items[0].url.is_empty());
        assert!(res.items[0].permalink.is_empty());
    }

    #[tokio::test]
    async fn reddit_user_posts_and_comments_use_arctic_shift() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "arctic-shift.photon-reddit.com/api/posts/search",
                    r#"{"data":[{"id":"up1","title":"User Post","subreddit":"rust","author":"ferris","score":15,"num_comments":2,"permalink":"/r/rust/comments/up1/p/","selftext":"hello","created_utc":1700000000}]}"#,
                )
                .with_json(
                    "arctic-shift.photon-reddit.com/api/comments/search",
                    r#"{"data":[{"id":"uc1","author":"ferris","body":"User comment body","score":8,"created_utc":1700000020}]}"#,
                ),
        );

        let posts = user_posts(mock.clone(), "u/ferris", 10, true)
            .await
            .expect("user_posts");
        assert_eq!(posts.items.len(), 1);
        assert_eq!(posts.items[0].id, "up1");
        assert!(posts.items[0].url.is_empty());

        let comments = user_comments(mock.clone(), "ferris", 10, true)
            .await
            .expect("user_comments");
        assert_eq!(comments.items.len(), 1);
        assert_eq!(comments.items[0].body, "User comment body");
        assert_eq!(comments.items[0].created_utc, 0.0);
        mock.assert_no_fallbacks();
    }

    #[tokio::test]
    async fn reddit_thread_warns_when_num_comments_positive_but_comments_empty() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "arctic-shift.photon-reddit.com/api/posts/search",
                    r#"{"data":[{"id":"10h3w8y","title":"Quiet Thread","subreddit":"rust","author":"op","score":5,"num_comments":3,"permalink":"/r/rust/comments/10h3w8y/t/","selftext":"Body","created_utc":1700000000}]}"#,
                )
                .with_json(
                    "arctic-shift.photon-reddit.com/api/comments/search",
                    r#"{"data":[]}"#,
                )
                .with_json(
                    "api.pullpush.io/reddit/search/comment/",
                    r#"{"data":[]}"#,
                ),
        );

        let thread = fetch_reddit_thread(mock, "/r/rust/comments/10h3w8y/t/", 4, 20)
            .await
            .expect("thread");
        assert_eq!(thread.post.num_comments, 3);
        assert!(thread.comments.is_empty());
        assert!(
            thread.warnings.iter().any(|w| w.contains("3 comment")),
            "expected warning for missing comments: {:?}",
            thread.warnings
        );
    }

    #[test]
    fn listing_comments_option_distinguishes_empty_and_missing() {
        let empty: Value = serde_json::from_str(r#"{"data":{"children":[]}}"#).expect("json");
        assert_eq!(
            parse_listing_comments_option(&empty, 4, 20),
            Some(Vec::new())
        );

        let missing: Value = serde_json::from_str(r#"{"data":{}}"#).expect("json");
        assert_eq!(parse_listing_comments_option(&missing, 4, 20), None);
    }

    #[test]
    fn normalize_thread_json_url_rejects_attacker_and_userinfo_hosts() {
        assert!(normalize_thread_json_url("https://attacker.example/foo", true).is_err());
        assert!(
            normalize_thread_json_url(
                "https://www.reddit.com.attacker.example/r/rust/comments/abc",
                true
            )
            .is_err()
        );
        assert!(
            normalize_thread_json_url("https://user:pass@www.reddit.com/r/rust/comments/abc", true)
                .is_err()
        );
        assert!(normalize_thread_json_url("https://attacker.example/foo", false).is_err());
    }

    #[test]
    fn normalize_thread_json_url_accepts_valid_reddit_hosts() {
        assert_eq!(
            normalize_thread_json_url("https://reddit.com/r/rust/comments/abc/", true).unwrap(),
            "https://oauth.reddit.com/r/rust/comments/abc.json?raw_json=1"
        );
        assert_eq!(
            normalize_thread_json_url("https://old.reddit.com/r/rust/comments/abc?sort=top", true)
                .unwrap(),
            "https://oauth.reddit.com/r/rust/comments/abc.json?raw_json=1"
        );
        assert_eq!(
            normalize_thread_json_url("https://www.reddit.com/r/rust/comments/abc.json", false)
                .unwrap(),
            "https://www.reddit.com/r/rust/comments/abc.json?raw_json=1"
        );
        assert_eq!(
            normalize_thread_json_url("https://OLD.REDDIT.COM/r/rust/comments/abc", false).unwrap(),
            "https://www.reddit.com/r/rust/comments/abc.json?raw_json=1"
        );
    }

    #[test]
    fn parse_post_data_adds_leading_slash_for_relative_permalink() {
        let data: Value = serde_json::from_str(
            r#"{"title":"Rel","id":"abc","subreddit":"rust","permalink":"r/rust/comments/abc/rel/"}"#,
        )
        .expect("json");
        let post = parse_post_data(&data).expect("post");
        assert_eq!(
            post.permalink,
            "https://www.reddit.com/r/rust/comments/abc/rel/"
        );
    }

    #[test]
    fn normalize_reddit_search_input_extracts_q_from_url() {
        assert_eq!(
            normalize_reddit_search_input("https://www.reddit.com/search/?q=rust+async&sort=top"),
            "rust async"
        );
        assert_eq!(normalize_reddit_search_input("tokio spawn"), "tokio spawn");
    }
}

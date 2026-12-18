#![forbid(unsafe_code)]
//! Reddit subreddit/global search and `.json` thread + comment-tree extraction.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::reddit_fallback::{apply_reddit_auth, search_reddit_fallback};
use crate::types::{AuthFallbackConfig, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{api_get, elapsed_ms, encode_param, fetch_json, truncate_chars};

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
}

/// Searches Reddit globally or within a specific subreddit using `.json` endpoints.
pub async fn search_reddit(
    fetcher: Arc<dyn Fetcher>,
    query: RedditSearchQuery,
) -> SocialResult<SocialSearchResponse<RedditPost>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let limit = query.limit.clamp(1, 100);
    let url = match query
        .subreddit
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(sub) => {
            let clean_sub = sub.strip_prefix("r/").unwrap_or(sub);
            format!(
                "https://www.reddit.com/r/{}/search.json?q={}&restrict_sr=1&sort={}&t={}&limit={limit}&raw_json=1",
                encode_param(clean_sub),
                encode_param(trimmed),
                query.sort.as_str(),
                query.time.as_str()
            )
        }
        None => format!(
            "https://www.reddit.com/search.json?q={}&sort={}&t={}&limit={limit}&raw_json=1",
            encode_param(trimmed),
            query.sort.as_str(),
            query.time.as_str()
        ),
    };

    let mut req = api_get(url);
    apply_reddit_auth(&mut req, &query.auth, query.oauth_token.as_deref());
    match fetch_json::<Value>(&*fetcher, req, "reddit").await {
        Ok(listing) => {
            let posts = extract_listing_posts(&listing);
            if !posts.is_empty() {
                return Ok(SocialSearchResponse {
                    query: trimmed.to_string(),
                    items: posts,
                    warnings: Vec::new(),
                    elapsed_ms: elapsed_ms(started),
                });
            }
            let (fallback_posts, warnings) = search_reddit_fallback(
                &*fetcher,
                &query,
                trimmed,
                limit,
                "primary .json returned empty listing",
            )
            .await?;
            Ok(SocialSearchResponse {
                query: trimmed.to_string(),
                items: fallback_posts,
                warnings,
                elapsed_ms: elapsed_ms(started),
            })
        }
        Err(err) => {
            let (fallback_posts, warnings) =
                search_reddit_fallback(&*fetcher, &query, trimmed, limit, &err.to_string()).await?;
            Ok(SocialSearchResponse {
                query: trimmed.to_string(),
                items: fallback_posts,
                warnings,
                elapsed_ms: elapsed_ms(started),
            })
        }
    }
}

/// Fetches a Reddit thread and extracts its post + nested comment tree via `.json`.
pub async fn fetch_reddit_thread(
    fetcher: Arc<dyn Fetcher>,
    url_or_permalink: &str,
    max_depth: usize,
    max_comments: usize,
) -> SocialResult<RedditThread> {
    let json_url = normalize_thread_json_url(url_or_permalink)?;
    let listings: Vec<Value> = fetch_json(&*fetcher, api_get(json_url), "reddit").await?;
    let post_listing = listings.first().ok_or_else(|| SocialError::Parse {
        source_name: "reddit".to_string(),
        detail: "missing post listing in thread JSON".to_string(),
    })?;
    let post = extract_listing_posts(post_listing)
        .into_iter()
        .next()
        .ok_or_else(|| SocialError::Parse {
            source_name: "reddit".to_string(),
            detail: "no post found in thread listing".to_string(),
        })?;

    let mut remaining = max_comments.max(1);
    let comments = listings
        .get(1)
        .map(|v| extract_comments_from_listing(v, 0, max_depth, &mut remaining))
        .unwrap_or_default();

    Ok(RedditThread { post, comments })
}

fn normalize_thread_json_url(input: &str) -> SocialResult<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(SocialError::InvalidInput("empty thread URL".to_string()));
    }
    let base = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.starts_with('/') {
        format!("https://www.reddit.com{trimmed}")
    } else {
        format!("https://www.reddit.com/comments/{trimmed}")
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

fn parse_post_data(d: &Value) -> Option<RedditPost> {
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
    } else {
        format!("https://www.reddit.com{raw_permalink}")
    };
    let url = d
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or(&permalink)
        .to_string();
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
    async fn reddit_search_uses_subreddit_sort_and_time() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "reddit.com/r/rust/search.json",
            r#"{"data":{"children":[{"data":{"id":"abc","title":"Async Traits","subreddit":"rust","author":"ferris","score":120,"upvote_ratio":0.97,"num_comments":15,"permalink":"/r/rust/comments/abc/async/","url":"https://www.reddit.com/r/rust/comments/abc/async/","selftext":"Great news","created_utc":1700000000.0}}]}}"#,
        ));

        let mut q = RedditSearchQuery::new("async");
        q.subreddit = Some("r/rust".to_string());
        q.sort = RedditSort::Top;
        q.time = RedditTime::Week;
        let res = search_reddit(mock.clone(), q).await.expect("reddit");
        mock.assert_no_fallbacks();
        let req_url = &mock.recorded_requests()[0].url;
        assert!(req_url.contains("sort=top&t=week"));
        assert!(req_url.contains("restrict_sr=1"));
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].title, "Async Traits");
    }

    #[tokio::test]
    async fn reddit_thread_extracts_nested_comments() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "comments/xyz/t.json",
            r#"[
              {"data":{"children":[{"data":{"id":"xyz","title":"Thread Title","subreddit":"rust","author":"op","score":50,"num_comments":2,"permalink":"/r/rust/comments/xyz/t/","selftext":"Body","created_utc":1700000000.0}}]}},
              {"data":{"children":[
                {"kind":"t1","data":{"id":"c1","author":"u1","body":"Top comment","score":10,"created_utc":1700000010.0,"replies":{
                  "data":{"children":[{"kind":"t1","data":{"id":"c2","author":"u2","body":"Nested reply","score":3,"created_utc":1700000020.0,"replies":""}}]}
                }}},
                {"kind":"more","data":{"count":5}}
              ]}}
            ]"#,
        ));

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
    async fn reddit_search_falls_back_to_dork_on_403() {
        let dork_html = r#"<html><body>
            <div class="result"><a class="result__a" href="https://duckduckgo.com/l/?uddg=https%3A%2F%2Fwww.reddit.com%2Fr%2Frust%2Fcomments%2Fxyz%2Fhello%2F">Hello from dork</a><div class="result__snippet">Snippet body</div></div>
        </body></html>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_status("www.reddit.com/search.json", 403, "text/plain", "blocked")
                .with_status("api.reddit.com/search", 403, "text/plain", "blocked")
                .with_status("www.reddit.com/search.rss", 403, "text/plain", "blocked")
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
}

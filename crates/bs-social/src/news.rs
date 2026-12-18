#![forbid(unsafe_code)]
//! Tech news aggregator: Hacker News Algolia, Lobsters, Product Hunt, Dev.to, Hashnode, and RSS/Atom feeds.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    RrfItem, api_get, api_post_json, elapsed_ms, encode_param, error_to_diagnostic, fetch_json,
    fetch_text, fuse_rrf, parse_feed_entries, strip_html_tags, truncate_chars,
};

/// Supported tech news sources for `bs news`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NewsSource {
    /// Hacker News Algolia search API.
    HackerNews,
    /// Lobste.rs JSON feed/search.
    Lobsters,
    /// Product Hunt public feed.
    ProductHunt,
    /// Dev.to Forem REST API.
    DevTo,
    /// Hashnode GraphQL API.
    Hashnode,
    /// Custom RSS or Atom feed URL.
    Rss,
}

impl NewsSource {
    /// Default built-in sources queried when none are specified.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::HackerNews,
            Self::Lobsters,
            Self::ProductHunt,
            Self::DevTo,
            Self::Hashnode,
        ]
    }
}

/// Parameters for a `bs news` search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsQuery {
    /// Search topic or keywords.
    pub query: String,
    /// Sources to fan out to (defaults to all 5 built-in sources if empty).
    #[serde(default)]
    pub sources: Vec<NewsSource>,
    /// Additional custom RSS/Atom feed URLs.
    #[serde(default)]
    pub feed_urls: Vec<String>,
    /// Maximum fused items to return.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

const fn default_limit() -> usize {
    20
}

impl NewsQuery {
    /// Creates a new news query with default sources.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            sources: NewsSource::defaults(),
            feed_urls: Vec::new(),
            limit: 20,
        }
    }
}

/// Normalized news item returned by `bs news`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewsItem {
    /// Article or post title.
    pub title: String,
    /// Canonical destination URL.
    pub url: String,
    /// Originating platform or feed label.
    pub source: String,
    /// Author or handle if available.
    pub author: Option<String>,
    /// Upvotes, points, or reactions if available.
    pub points: Option<i64>,
    /// Comment count if available.
    pub comments: Option<i64>,
    /// Short summary or snippet.
    pub snippet: String,
    /// ISO-8601 or RFC-2822 publication timestamp if available.
    pub published_at: Option<String>,
    /// Fused Reciprocal Rank Fusion score.
    pub score: f64,
}

impl RrfItem for NewsItem {
    fn item_url(&self) -> &str {
        &self.url
    }
    fn set_score(&mut self, score: f64) {
        self.score = score;
    }
    fn score(&self) -> f64 {
        self.score
    }
}

/// Executes a concurrent `bs news` search with URL deduplication and RRF fusion.
pub async fn search_news(
    fetcher: Arc<dyn Fetcher>,
    query: NewsQuery,
) -> SocialResult<SocialSearchResponse<NewsItem>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let sources = if query.sources.is_empty() {
        NewsSource::defaults()
    } else {
        query.sources.clone()
    };
    let per_source = query.limit.clamp(5, 30);
    let mut set: JoinSet<(&'static str, f64, SocialResult<Vec<NewsItem>>)> = JoinSet::new();

    for src in sources {
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        match src {
            NewsSource::HackerNews => {
                set.spawn(async move { ("hackernews", 1.2, fetch_hn(&*f, &q, per_source).await) });
            }
            NewsSource::Lobsters => {
                set.spawn(
                    async move { ("lobsters", 1.0, fetch_lobsters(&*f, &q, per_source).await) },
                );
            }
            NewsSource::ProductHunt => {
                set.spawn(async move {
                    (
                        "producthunt",
                        0.9,
                        fetch_product_hunt(&*f, &q, per_source).await,
                    )
                });
            }
            NewsSource::DevTo => {
                set.spawn(async move { ("devto", 0.95, fetch_devto(&*f, &q, per_source).await) });
            }
            NewsSource::Hashnode => {
                set.spawn(
                    async move { ("hashnode", 0.9, fetch_hashnode(&*f, &q, per_source).await) },
                );
            }
            NewsSource::Rss => {}
        }
    }

    for feed_url in &query.feed_urls {
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        let url = feed_url.clone();
        set.spawn(async move { ("rss", 1.0, fetch_rss_feed(&*f, &url, &q, per_source).await) });
    }

    let mut batches = Vec::new();
    let mut warnings: Vec<PlatformDiagnostic> = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_name, weight, Ok(items))) => batches.push((weight, items)),
            Ok((name, _weight, Err(err))) => warnings.push(error_to_diagnostic(name, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "news".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    let items = fuse_rrf(batches, 60.0, query.limit);
    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
    })
}

#[derive(Deserialize)]
struct HnResponse {
    hits: Vec<HnHit>,
}

#[derive(Deserialize)]
struct HnHit {
    #[serde(rename = "objectID")]
    object_id: String,
    title: Option<String>,
    url: Option<String>,
    author: Option<String>,
    points: Option<i64>,
    num_comments: Option<i64>,
    created_at: Option<String>,
    story_text: Option<String>,
}

async fn fetch_hn(fetcher: &dyn Fetcher, q: &str, limit: usize) -> SocialResult<Vec<NewsItem>> {
    let url = format!(
        "https://hn.algolia.com/api/v1/search?query={}&tags=story&hitsPerPage={limit}",
        encode_param(q)
    );
    let data: HnResponse = fetch_json(fetcher, api_get(url), "hackernews").await?;
    Ok(data
        .hits
        .into_iter()
        .filter_map(|h| {
            let title = h.title?;
            let link = h
                .url
                .filter(|u| !u.is_empty())
                .unwrap_or_else(|| format!("https://news.ycombinator.com/item?id={}", h.object_id));
            let snippet =
                truncate_chars(&strip_html_tags(h.story_text.as_deref().unwrap_or("")), 240);
            Some(NewsItem {
                title,
                url: link,
                source: "hackernews".to_string(),
                author: h.author,
                points: h.points,
                comments: h.num_comments,
                snippet,
                published_at: h.created_at,
                score: 0.0,
            })
        })
        .collect())
}

#[derive(Deserialize)]
struct LobstersStory {
    title: String,
    url: String,
    short_id_url: String,
    score: Option<i64>,
    comment_count: Option<i64>,
    submitter_user: Option<String>,
    created_at: Option<String>,
    description: Option<String>,
}

async fn fetch_lobsters(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let url = format!(
        "https://lobste.rs/search.json?q={}&what=stories&order=relevance",
        encode_param(q)
    );
    let stories: Vec<LobstersStory> = fetch_json(fetcher, api_get(url), "lobsters").await?;
    Ok(stories
        .into_iter()
        .take(limit)
        .map(|s| NewsItem {
            title: s.title,
            url: if s.url.is_empty() {
                s.short_id_url
            } else {
                s.url
            },
            source: "lobsters".to_string(),
            author: s.submitter_user,
            points: s.score,
            comments: s.comment_count,
            snippet: truncate_chars(
                &strip_html_tags(s.description.as_deref().unwrap_or("")),
                240,
            ),
            published_at: s.created_at,
            score: 0.0,
        })
        .collect())
}

async fn fetch_product_hunt(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let xml = fetch_text(
        fetcher,
        api_get("https://www.producthunt.com/feed"),
        "producthunt",
    )
    .await?;
    Ok(filter_feed_entries(
        parse_feed_entries(&xml, "producthunt"),
        q,
        limit,
    ))
}

#[derive(Deserialize)]
struct DevToArticle {
    title: String,
    url: String,
    description: Option<String>,
    positive_reactions_count: Option<i64>,
    comments_count: Option<i64>,
    published_at: Option<String>,
    user: Option<DevToUser>,
}

#[derive(Deserialize)]
struct DevToUser {
    username: Option<String>,
}

async fn fetch_devto(fetcher: &dyn Fetcher, q: &str, limit: usize) -> SocialResult<Vec<NewsItem>> {
    let tag = q
        .split_whitespace()
        .next()
        .unwrap_or(q)
        .to_ascii_lowercase();
    let url = format!(
        "https://dev.to/api/articles?tag={}&per_page={limit}",
        encode_param(&tag)
    );
    let articles: Vec<DevToArticle> = fetch_json(fetcher, api_get(url), "devto").await?;
    Ok(articles
        .into_iter()
        .map(|a| NewsItem {
            title: a.title,
            url: a.url,
            source: "devto".to_string(),
            author: a.user.and_then(|u| u.username),
            points: a.positive_reactions_count,
            comments: a.comments_count,
            snippet: truncate_chars(a.description.as_deref().unwrap_or(""), 240),
            published_at: a.published_at,
            score: 0.0,
        })
        .collect())
}

#[derive(Deserialize)]
struct HashnodeGql {
    data: Option<HashnodeData>,
}

#[derive(Deserialize)]
struct HashnodeData {
    #[serde(rename = "searchPostsOfPublication")]
    search: Option<HashnodeConn>,
    feed: Option<HashnodeConn>,
}

#[derive(Deserialize)]
struct HashnodeConn {
    edges: Vec<HashnodeEdge>,
}

#[derive(Deserialize)]
struct HashnodeEdge {
    node: HashnodePost,
}

#[derive(Deserialize)]
struct HashnodePost {
    title: String,
    url: String,
    brief: Option<String>,
    #[serde(rename = "reactionCount")]
    reaction_count: Option<i64>,
    #[serde(rename = "responseCount")]
    response_count: Option<i64>,
    #[serde(rename = "publishedAt")]
    published_at: Option<String>,
    author: Option<HashnodeAuthor>,
}

#[derive(Deserialize)]
struct HashnodeAuthor {
    username: Option<String>,
}

async fn fetch_hashnode(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let gql = json!({
        "query": "query($first:Int!){ feed(first:$first, filter:{type:RELEVANT}){ edges{ node{ title url brief reactionCount responseCount publishedAt author{ username } } } } }",
        "variables": { "first": limit.min(20) }
    });
    let body = serde_json::to_vec(&gql).unwrap_or_default();
    let resp: HashnodeGql = fetch_json(
        fetcher,
        api_post_json("https://gql.hashnode.com", body),
        "hashnode",
    )
    .await?;
    let edges = resp
        .data
        .and_then(|d| d.search.or(d.feed))
        .map(|c| c.edges)
        .unwrap_or_default();
    let needle = q.to_ascii_lowercase();
    Ok(edges
        .into_iter()
        .map(|e| e.node)
        .filter(|p| {
            p.title.to_ascii_lowercase().contains(&needle)
                || p.brief
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains(&needle)
        })
        .take(limit)
        .map(|p| NewsItem {
            title: p.title,
            url: p.url,
            source: "hashnode".to_string(),
            author: p.author.and_then(|a| a.username),
            points: p.reaction_count,
            comments: p.response_count,
            snippet: truncate_chars(p.brief.as_deref().unwrap_or(""), 240),
            published_at: p.published_at,
            score: 0.0,
        })
        .collect())
}

async fn fetch_rss_feed(
    fetcher: &dyn Fetcher,
    feed_url: &str,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let xml = fetch_text(fetcher, api_get(feed_url), "rss").await?;
    Ok(filter_feed_entries(
        parse_feed_entries(&xml, feed_url),
        q,
        limit,
    ))
}

fn filter_feed_entries(
    entries: Vec<crate::util::FeedEntry>,
    q: &str,
    limit: usize,
) -> Vec<NewsItem> {
    let terms: Vec<String> = q
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let matched: Vec<NewsItem> = entries
        .into_iter()
        .filter(|e| {
            let hay = format!("{} {}", e.title, e.summary).to_ascii_lowercase();
            terms.is_empty() || terms.iter().any(|t| hay.contains(t))
        })
        .take(limit)
        .map(|e| NewsItem {
            title: e.title,
            url: e.url,
            source: e.source,
            author: e.author,
            points: None,
            comments: None,
            snippet: e.summary,
            published_at: e.published,
            score: 0.0,
        })
        .collect();
    matched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn news_fuses_and_dedups_across_sources() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "hn.algolia.com",
                    r#"{"hits":[{"objectID":"1","title":"Rust 2026","url":"https://rust-lang.org/news/?utm_source=hn","author":"alice","points":200,"num_comments":40}]}"#,
                )
                .with_json(
                    "lobste.rs",
                    r#"[{"title":"Rust 2026","url":"https://rust-lang.org/news","short_id_url":"https://lobste.rs/s/abc","score":55,"comment_count":12,"submitter_user":"bob"}]"#,
                )
                .with_xml(
                    "producthunt.com",
                    r#"<rss><channel><item><title>Rust Tool</title><link>https://ph.example/rust</link><description>Fast CLI</description></item></channel></rss>"#,
                )
                .with_json(
                    "dev.to",
                    r#"[{"title":"Rust Tips","url":"https://dev.to/rust-tips","description":"Tips","positive_reactions_count":10,"comments_count":2,"user":{"username":"carol"}}]"#,
                )
                .with_json(
                    "gql.hashnode.com",
                    r#"{"data":{"feed":{"edges":[{"node":{"title":"Rust Async","url":"https://hn.dev/rust","brief":"Async guide","reactionCount":5,"responseCount":1,"author":{"username":"dave"}}}]}}}"#,
                ),
        );

        let mut query = NewsQuery::new("rust");
        query
            .feed_urls
            .push("https://example.com/feed.xml".to_string());
        let mock_with_rss = Arc::new(
            MockFetcher::new()
                .with_json(
                    "hn.algolia.com",
                    r#"{"hits":[{"objectID":"1","title":"Rust 2026","url":"https://rust-lang.org/news/?utm_source=hn","author":"alice","points":200,"num_comments":40}]}"#,
                )
                .with_json(
                    "lobste.rs",
                    r#"[{"title":"Rust 2026","url":"https://rust-lang.org/news","short_id_url":"https://lobste.rs/s/abc","score":55,"comment_count":12,"submitter_user":"bob"}]"#,
                )
                .with_xml("example.com/feed.xml", r#"<feed><entry><title>Rust Atom</title><link href="https://example.com/post"/><summary>Atom rust</summary></entry></feed>"#)
                .with_status("producthunt.com", 503, "text/plain", "down")
                .with_json("dev.to", "[]")
                .with_json("gql.hashnode.com", r#"{"data":{"feed":{"edges":[]}}}"#),
        );
        let _ = mock;

        let res = search_news(mock_with_rss.clone(), query)
            .await
            .expect("news");
        mock_with_rss.assert_no_fallbacks();
        // ProductHunt failed with 503 -> graceful partial result + warning
        assert_eq!(res.warnings.len(), 1);
        // Rust 2026 appeared in both HN & Lobsters -> deduplicated and ranked #1
        assert_eq!(res.items[0].title, "Rust 2026");
        assert!(res.items.iter().any(|i| i.title == "Rust Atom"));
    }

    #[tokio::test]
    async fn empty_query_rejected() {
        let mock = Arc::new(MockFetcher::new());
        let err = search_news(mock, NewsQuery::new("   ")).await.unwrap_err();
        assert!(matches!(err, SocialError::EmptyQuery));
    }
}

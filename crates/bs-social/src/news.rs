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
    /// Google News zero-key RSS (global, country, and topic editions).
    GoogleNews,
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
    /// Optional ISO-2 country code for Google News local edition (e.g., `"US"`, `"IN"`, `"GB"`).
    #[serde(default)]
    pub country: Option<String>,
    /// Optional Google News topic (`"world"`, `"nation"`, `"business"`, `"technology"`,
    /// `"entertainment"`, `"sports"`, `"science"`, `"health"`).
    #[serde(default)]
    pub topic: Option<String>,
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
            country: None,
            topic: None,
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
    let country = normalize_country_code(query.country.as_deref());
    let topic = normalize_topic(query.topic.as_deref());
    let is_headline_mode = (trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("top")
        || trimmed.eq_ignore_ascii_case("headlines"))
        && (country.is_some() || topic.is_some());

    if trimmed.is_empty() && !is_headline_mode {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let per_source = query.limit.clamp(5, 30);
    let mut set: JoinSet<(&'static str, f64, SocialResult<Vec<NewsItem>>)> = JoinSet::new();

    if is_headline_mode {
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        let cc = country.clone();
        let tp = topic.clone();
        set.spawn(async move {
            (
                "google_news",
                1.2,
                fetch_google_news(&*f, &q, cc.as_deref(), tp.as_deref(), per_source).await,
            )
        });
        // Also fan out to curated direct country/global RSS channels.
        for feed in crate::news_feeds::select_news_feeds(country.as_deref(), topic.as_deref(), 6) {
            let f = Arc::clone(&fetcher);
            let url = feed.url.clone();
            let q = String::new();
            set.spawn(
                async move { ("rss", 1.05, fetch_rss_feed(&*f, &url, &q, per_source).await) },
            );
        }
    } else {
        let sources = if query.sources.is_empty() {
            NewsSource::defaults()
        } else {
            query.sources.clone()
        };
        let mut included_gnews = false;

        for src in sources {
            let f = Arc::clone(&fetcher);
            let q = trimmed.to_string();
            match src {
                NewsSource::HackerNews => {
                    set.spawn(
                        async move { ("hackernews", 1.2, fetch_hn(&*f, &q, per_source).await) },
                    );
                }
                NewsSource::Lobsters => {
                    set.spawn(async move {
                        ("lobsters", 1.0, fetch_lobsters(&*f, &q, per_source).await)
                    });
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
                    set.spawn(
                        async move { ("devto", 0.95, fetch_devto(&*f, &q, per_source).await) },
                    );
                }
                NewsSource::Hashnode => {
                    set.spawn(async move {
                        ("hashnode", 0.9, fetch_hashnode(&*f, &q, per_source).await)
                    });
                }
                NewsSource::GoogleNews => {
                    included_gnews = true;
                    let cc = country.clone();
                    let tp = topic.clone();
                    set.spawn(async move {
                        (
                            "google_news",
                            1.1,
                            fetch_google_news(&*f, &q, cc.as_deref(), tp.as_deref(), per_source)
                                .await,
                        )
                    });
                }
                NewsSource::Rss => {}
            }
        }

        if !included_gnews && (country.is_some() || topic.is_some()) {
            let f = Arc::clone(&fetcher);
            let q = trimmed.to_string();
            let cc = country.clone();
            let tp = topic.clone();
            set.spawn(async move {
                (
                    "google_news",
                    1.1,
                    fetch_google_news(&*f, &q, cc.as_deref(), tp.as_deref(), per_source).await,
                )
            });
            for feed in
                crate::news_feeds::select_news_feeds(country.as_deref(), topic.as_deref(), 4)
            {
                let f = Arc::clone(&fetcher);
                let url = feed.url.clone();
                let q = trimmed.to_string();
                set.spawn(
                    async move { ("rss", 1.0, fetch_rss_feed(&*f, &url, &q, per_source).await) },
                );
            }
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
    let response_query = if trimmed.is_empty() {
        topic
            .as_deref()
            .or(country.as_deref())
            .unwrap_or("top")
            .to_string()
    } else {
        trimmed.to_string()
    };
    Ok(SocialSearchResponse {
        query: response_query,
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
    })
}

/// Normalizes an optional ISO-2 country code (e.g., `"in"` -> `Some("IN")`).
#[must_use]
pub fn normalize_country_code(raw: Option<&str>) -> Option<String> {
    let code = raw?.trim().to_ascii_uppercase();
    if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(code)
    } else {
        None
    }
}

/// Normalizes an optional Google News topic name to uppercase section identifier.
#[must_use]
pub fn normalize_topic(raw: Option<&str>) -> Option<String> {
    let upper = raw?.trim().to_ascii_uppercase();
    match upper.as_str() {
        "WORLD" | "NATION" | "BUSINESS" | "TECHNOLOGY" | "ENTERTAINMENT" | "SPORTS" | "SCIENCE"
        | "HEALTH" => Some(upper),
        "TECH" => Some("TECHNOLOGY".to_string()),
        _ => None,
    }
}

/// Returns the default Google News `hl` language code for an ISO-2 country code.
///
/// Maps common non-English editions and defaults all other ISO-2 codes to `"en"`.
#[must_use]
pub fn country_language(cc: &str) -> &'static str {
    match cc.to_ascii_uppercase().as_str() {
        "DE" | "AT" | "CH" => "de",
        "FR" | "BE" => "fr",
        "ES" => "es",
        "MX" | "AR" | "CO" | "CL" | "PE" | "VE" | "EC" => "es-419",
        "IT" => "it",
        "BR" => "pt-BR",
        "PT" => "pt-PT",
        "JP" => "ja",
        "KR" => "ko",
        "CN" => "zh-CN",
        "TW" | "HK" => "zh-TW",
        "RU" => "ru",
        "NL" => "nl",
        "PL" => "pl",
        "TR" => "tr",
        "SA" | "AE" | "EG" | "QA" | "KW" => "ar",
        "IL" => "he",
        "SE" => "sv",
        "NO" => "no",
        "DK" => "da",
        "FI" => "fi",
        "GR" => "el",
        "CZ" => "cs",
        "RO" => "ro",
        "HU" => "hu",
        "UA" => "uk",
        "TH" => "th",
        "VN" => "vi",
        "ID" => "id",
        "MY" => "ms",
        _ => "en",
    }
}

/// Builds a zero-key Google News RSS URL for global, country, or topic news.
#[must_use]
pub fn build_google_news_url(q: &str, country: Option<&str>, topic: Option<&str>) -> String {
    let cc = normalize_country_code(country).unwrap_or_else(|| "US".to_string());
    let lang = country_language(&cc);
    let trimmed = q.trim();
    let is_headline = trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("top")
        || trimmed.eq_ignore_ascii_case("headlines");
    if is_headline {
        if let Some(tp) = normalize_topic(topic) {
            return format!(
                "https://news.google.com/rss/headlines/section/topic/{tp}?hl={lang}&gl={cc}&ceid={cc}:{lang}"
            );
        }
        return format!("https://news.google.com/rss?hl={lang}&gl={cc}&ceid={cc}:{lang}");
    }
    format!(
        "https://news.google.com/rss/search?q={}&hl={lang}&gl={cc}&ceid={cc}:{lang}",
        encode_param(trimmed)
    )
}

/// Detects the user's ISO-2 country code via zero-key `https://ipwho.is/`, falling
/// back to `LANG`/`LC_ALL`/`LC_MESSAGES` locale env vars and finally `"US"`.
pub async fn detect_country_code(fetcher: &dyn Fetcher) -> String {
    if let Ok(val) =
        fetch_json::<serde_json::Value>(fetcher, api_get("https://ipwho.is/"), "geoip").await
        && let Some(cc) = val
            .get("country_code")
            .and_then(serde_json::Value::as_str)
            .and_then(|s| normalize_country_code(Some(s)))
    {
        return cc;
    }
    detect_country_from_env().unwrap_or_else(|| "US".to_string())
}

fn detect_country_from_env() -> Option<String> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let core = val.split('.').next().unwrap_or(&val);
            if let Some((_, region)) = core.split_once('_')
                && let Some(cc) = normalize_country_code(Some(region))
            {
                return Some(cc);
            }
        }
    }
    None
}

async fn fetch_google_news(
    fetcher: &dyn Fetcher,
    q: &str,
    country: Option<&str>,
    topic: Option<&str>,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let url = build_google_news_url(q, country, topic);
    let xml = fetch_text(fetcher, api_get(url), "google_news").await?;
    let source_label = match normalize_country_code(country) {
        Some(cc) => format!("google_news:{cc}"),
        None => "google_news".to_string(),
    };
    Ok(parse_feed_entries(&xml, &source_label)
        .into_iter()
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
        .collect())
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
    let stories: Vec<LobstersStory> = fetch_json(
        fetcher,
        api_get("https://lobste.rs/newest.json"),
        "lobsters",
    )
    .await?;
    let needle = q.trim().to_ascii_lowercase();
    let terms: Vec<&str> = needle
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .collect();
    Ok(stories
        .into_iter()
        .filter(|s| {
            if terms.is_empty() {
                return true;
            }
            let hay = format!("{} {}", s.title, s.description.as_deref().unwrap_or(""))
                .to_ascii_lowercase();
            terms.iter().any(|t| hay.contains(t))
        })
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

    #[tokio::test]
    async fn google_news_supports_country_topic_and_detect_country() {
        let rss = r#"<rss><channel><item>
            <title>India Tech Launch</title>
            <link>https://news.google.com/rss/articles/abc</link>
            <description>Local tech headline</description>
            <pubDate>Thu, 19 Dec 2026 10:00:00 GMT</pubDate>
        </item></channel></rss>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_xml(
                    "news.google.com/rss/headlines/section/topic/TECHNOLOGY",
                    rss,
                )
                .with_json("ipwho.is", r#"{"country_code":"IN"}"#),
        );

        let cc = detect_country_code(&*mock).await;
        assert_eq!(cc, "IN");

        let mut q = NewsQuery::new("");
        q.country = Some(cc);
        q.topic = Some("technology".to_string());
        let res = search_news(mock.clone(), q).await.expect("google news");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].source, "google_news:IN");
        assert_eq!(country_language("JP"), "ja");
        assert_eq!(country_language("BR"), "pt-BR");
        assert_eq!(country_language("ZZ"), "en");
    }
}

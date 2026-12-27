#![forbid(unsafe_code)]
//! Concurrent multi-platform trend radar (`bs doomscroll`) with engagement velocity ranking.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use tokio::task::JoinSet;

use crate::news::{NewsQuery, NewsSource, search_news};
use crate::platforms::{PlatformKind, PlatformQuery, search_platform};
use crate::reddit::{RedditSearchQuery, RedditSort, RedditTime, search_reddit};
use crate::types::{
    AuthFallbackConfig, DemandSummary, PlatformDiagnostic, SocialError, SocialResult,
    SocialSearchResponse,
};
use crate::util::{
    api_get, canonicalize_url, elapsed_ms, encode_param, error_to_diagnostic, fetch_json,
    truncate_chars,
};
use crate::youtube::search_youtube;

/// Platforms polled by `bs doomscroll`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoomscrollPlatform {
    /// Reddit hot/top discussions.
    Reddit,
    /// Tech news aggregator (HN, Lobsters, Dev.to).
    News,
    /// YouTube trending/velocity search.
    YouTube,
    /// GitHub trending repositories via search API.
    GitHub,
    /// X (Twitter) public/dork radar.
    X,
}

impl DoomscrollPlatform {
    /// Default radar across all 5 platforms.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::Reddit,
            Self::News,
            Self::YouTube,
            Self::GitHub,
            Self::X,
        ]
    }
}

/// Query parameters for `bs doomscroll`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoomscrollQuery {
    /// Topic or trend keyword.
    pub topic: String,
    /// Platforms to include (defaults to all 5).
    #[serde(default)]
    pub platforms: Vec<DoomscrollPlatform>,
    /// Maximum ranked trend items to return.
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Optional auth/CDP config for gated platforms (e.g. X).
    #[serde(default)]
    pub auth: AuthFallbackConfig,
    /// When `true`, strips URL fields from returned trend items.
    #[serde(default)]
    pub text_only: bool,
}

const fn default_limit() -> usize {
    25
}

impl DoomscrollQuery {
    /// Creates a new doomscroll trend radar query across all platforms.
    #[must_use]
    pub fn new(topic: impl Into<String>) -> Self {
        Self {
            topic: topic.into(),
            platforms: DoomscrollPlatform::all(),
            limit: 25,
            auth: AuthFallbackConfig::default(),
            text_only: false,
        }
    }
}

/// Unified trend item returned by `bs doomscroll`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrendItem {
    /// Originating platform label.
    pub platform: String,
    /// Post, video, or repository title.
    pub title: String,
    /// Canonical URL.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// Author, channel, or repo owner.
    pub author: Option<String>,
    /// Primary engagement metric (upvotes, stars, views, points).
    pub engagement: u64,
    /// Comment or fork count if available.
    pub secondary_engagement: Option<u64>,
    /// Normalized engagement velocity score used for cross-platform ranking.
    pub velocity_score: f64,
    /// Short summary or snippet.
    pub snippet: String,
}

/// Runs a concurrent trend radar across Reddit, News, YouTube, GitHub, and X.
///
/// Returns graceful partial results when individual platforms fail or require auth.
pub async fn doomscroll(
    fetcher: Arc<dyn Fetcher>,
    query: DoomscrollQuery,
) -> SocialResult<SocialSearchResponse<TrendItem>> {
    let trimmed = query.topic.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    if query.limit == 0 {
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        });
    }
    let started = Instant::now();
    let platforms = if query.platforms.is_empty() {
        DoomscrollPlatform::all()
    } else {
        query.platforms.clone()
    };
    let per_platform = query.limit.clamp(5, 25);
    let disabled = crate::reddit::disabled_forum_source_ids();

    type TrendTaskOutput = (
        &'static str,
        SocialResult<Vec<TrendItem>>,
        Vec<PlatformDiagnostic>,
    );
    let mut set: JoinSet<TrendTaskOutput> = JoinSet::new();

    for p in platforms {
        let slug = match p {
            DoomscrollPlatform::Reddit => "reddit",
            DoomscrollPlatform::News => "news",
            DoomscrollPlatform::YouTube => "youtube",
            DoomscrollPlatform::GitHub => "github",
            DoomscrollPlatform::X => "x",
        };
        if disabled.iter().any(|id| id.eq_ignore_ascii_case(slug)) {
            continue;
        }
        let f = Arc::clone(&fetcher);
        let topic = trimmed.to_string();
        let auth = query.auth.clone();
        match p {
            DoomscrollPlatform::Reddit => {
                set.spawn(async move {
                    let mut rq = RedditSearchQuery::new(topic);
                    rq.sort = RedditSort::Hot;
                    rq.time = RedditTime::Week;
                    rq.limit = per_platform;
                    match search_reddit(f, rq).await {
                        Ok(res) => {
                            let items = res
                                .items
                                .into_iter()
                                .map(|post| {
                                    let eng = post.score.max(0) as u64;
                                    let comments = post.num_comments.max(0) as u64;
                                    let velocity = compute_velocity(eng + comments * 2, 24.0);
                                    TrendItem {
                                        platform: "reddit".to_string(),
                                        title: post.title,
                                        url: post.permalink,
                                        author: Some(post.author),
                                        engagement: eng,
                                        secondary_engagement: Some(comments),
                                        velocity_score: velocity,
                                        snippet: post.selftext,
                                    }
                                })
                                .collect();
                            ("reddit", Ok(items), res.warnings)
                        }
                        Err(e) => ("reddit", Err(e), Vec::new()),
                    }
                });
            }
            DoomscrollPlatform::News => {
                set.spawn(async move {
                    let mut nq = NewsQuery::new(topic);
                    nq.sources = vec![
                        NewsSource::HackerNews,
                        NewsSource::Lobsters,
                        NewsSource::DevTo,
                    ];
                    nq.limit = per_platform;
                    match search_news(f, nq).await {
                        Ok(res) => {
                            let items = res
                                .items
                                .into_iter()
                                .map(|n| {
                                    let eng = n.points.unwrap_or(0).max(0) as u64;
                                    let cmt = n.comments.unwrap_or(0).max(0) as u64;
                                    let velocity =
                                        compute_velocity(eng + cmt * 2, 24.0) + n.score * 100.0;
                                    TrendItem {
                                        platform: n.source,
                                        title: n.title,
                                        url: n.url,
                                        author: n.author,
                                        engagement: eng,
                                        secondary_engagement: Some(cmt),
                                        velocity_score: velocity,
                                        snippet: n.snippet,
                                    }
                                })
                                .collect();
                            ("news", Ok(items), res.warnings)
                        }
                        Err(e) => ("news", Err(e), Vec::new()),
                    }
                });
            }
            DoomscrollPlatform::YouTube => {
                set.spawn(async move {
                    match search_youtube(f, &topic, per_platform).await {
                        Ok(res) => {
                            let items = res
                                .items
                                .into_iter()
                                .map(|v| {
                                    let eng = v.view_count.unwrap_or(0);
                                    let velocity = v
                                        .trend_velocity
                                        .unwrap_or_else(|| compute_velocity(eng, 48.0));
                                    TrendItem {
                                        platform: "youtube".to_string(),
                                        title: v.title,
                                        url: v.url,
                                        author: Some(v.channel),
                                        engagement: eng,
                                        secondary_engagement: None,
                                        velocity_score: velocity,
                                        snippet: v.views_text.unwrap_or_default(),
                                    }
                                })
                                .collect();
                            ("youtube", Ok(items), res.warnings)
                        }
                        Err(e) => ("youtube", Err(e), Vec::new()),
                    }
                });
            }
            DoomscrollPlatform::GitHub => {
                set.spawn(async move {
                    (
                        "github",
                        fetch_github_trending(&*f, &topic, per_platform).await,
                        Vec::new(),
                    )
                });
            }
            DoomscrollPlatform::X => {
                set.spawn(async move {
                    let mut pq = PlatformQuery::new(PlatformKind::X, topic);
                    pq.limit = per_platform;
                    pq.auth = auth;
                    match search_platform(f, pq).await {
                        Ok(res) => {
                            let items = res
                                .items
                                .into_iter()
                                .enumerate()
                                .map(|(idx, p)| TrendItem {
                                    platform: "x".to_string(),
                                    title: p.title,
                                    url: p.url,
                                    author: p.author,
                                    engagement: 0,
                                    secondary_engagement: None,
                                    velocity_score: (per_platform.saturating_sub(idx)) as f64,
                                    snippet: p.snippet,
                                })
                                .collect();
                            ("x", Ok(items), res.warnings)
                        }
                        Err(e) => ("x", Err(e), Vec::new()),
                    }
                });
            }
        }
    }

    let mut all_items = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((name, Ok(items), sub_warnings)) => {
                all_items.extend(items);
                warnings.extend(sub_warnings);
                let _ = name;
            }
            Ok((name, Err(err), sub_warnings)) => {
                warnings.push(error_to_diagnostic(name, err));
                warnings.extend(sub_warnings);
            }
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "doomscroll".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    // Deduplicate by canonical URL, keeping highest velocity_score.
    all_items.sort_by(|a, b| b.velocity_score.total_cmp(&a.velocity_score));
    let mut seen = std::collections::HashSet::new();
    all_items.retain(|item| {
        let key = canonicalize_url(&item.url).unwrap_or_else(|| item.url.clone());
        seen.insert(key)
    });
    if all_items.len() > query.limit.max(1) {
        all_items.truncate(query.limit.max(1));
    }

    let engagements: Vec<u64> = all_items.iter().map(|i| i.engagement).collect();
    let comments: Vec<u64> = all_items
        .iter()
        .map(|i| i.secondary_engagement.unwrap_or(0))
        .collect();
    let demand = Some(DemandSummary::from_metrics(&engagements, &comments));

    if query.text_only {
        for item in &mut all_items {
            item.url.clear();
        }
    }

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items: all_items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand,
    })
}

fn compute_velocity(engagement: u64, baseline_hours: f64) -> f64 {
    ((engagement as f64) + 1.0).ln_1p() * (24.0 / baseline_hours.max(1.0)) * 10.0
}

#[derive(Deserialize)]
struct GhSearchResponse {
    items: Vec<GhRepo>,
}

#[derive(Deserialize)]
struct GhRepo {
    full_name: String,
    html_url: String,
    description: Option<String>,
    stargazers_count: u64,
    forks_count: u64,
    owner: Option<GhOwner>,
}

#[derive(Deserialize)]
struct GhOwner {
    login: String,
}

async fn fetch_github_trending(
    fetcher: &dyn Fetcher,
    topic: &str,
    limit: usize,
) -> SocialResult<Vec<TrendItem>> {
    let url = format!(
        "https://api.github.com/search/repositories?q={}&sort=stars&order=desc&per_page={limit}",
        encode_param(topic)
    );
    let resp: GhSearchResponse = fetch_json(fetcher, api_get(url), "github").await?;
    Ok(resp
        .items
        .into_iter()
        .map(|r| TrendItem {
            platform: "github".to_string(),
            title: r.full_name,
            url: r.html_url,
            author: r.owner.map(|o| o.login),
            engagement: r.stargazers_count,
            secondary_engagement: Some(r.forks_count),
            velocity_score: compute_velocity(r.stargazers_count + r.forks_count * 2, 24.0),
            snippet: truncate_chars(r.description.as_deref().unwrap_or(""), 240),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn doomscroll_returns_graceful_partial_results_when_x_is_gated() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "api.pullpush.io",
                    r#"{"data":[{"id":"1","title":"Rust Trend","subreddit":"rust","author":"a","score":400,"num_comments":50,"permalink":"/r/rust/comments/1/t/","selftext":"hot","created_utc":1.0}]}"#,
                )
                .with_json(
                    "hn.algolia.com",
                    r#"{"hits":[{"objectID":"2","title":"HN Trend","url":"https://hn.example/2","author":"b","points":300,"num_comments":30}]}"#,
                )
                .with_json("lobste.rs", "[]")
                .with_json("dev.to", "[]")
                .with_json(
                    "api.github.com",
                    r#"{"items":[{"full_name":"rust-lang/rust","html_url":"https://github.com/rust-lang/rust","description":"Rust compiler","stargazers_count":95000,"forks_count":12000,"owner":{"login":"rust-lang"}}]}"#,
                )
                .with_status("youtube.com", 429, "text/plain", "rate limited")
                .with_status("duckduckgo.com", 403, "text/plain", "auth required"),
        );

        let q = DoomscrollQuery::new("rust");
        let res = doomscroll(mock.clone(), q).await.expect("doomscroll");
        assert!(!res.items.is_empty());
        assert!(res.items.iter().any(|i| i.platform == "github"));
        assert!(res.items.iter().any(|i| i.platform == "reddit"));
        // YouTube 429 + X 403 produced non-fatal warnings
        assert!(res.warnings.len() >= 2);
        let demand = res.demand.expect("demand summary");
        assert_eq!(demand.stories_count, res.items.len());
        assert!(demand.top5_points_sum >= 95_000);
    }
}

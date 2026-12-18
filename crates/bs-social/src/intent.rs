#![forbid(unsafe_code)]
//! Pain-point and alternative discovery (`bs intent`: `"alternative to ..."` / `"how do I ..."`).

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use tokio::task::JoinSet;

use crate::news::{NewsQuery, NewsSource, search_news};
use crate::reddit::{RedditSearchQuery, RedditSort, RedditTime, search_reddit};
use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{canonicalize_url, elapsed_ms, error_to_diagnostic};

/// Category of user intent discovered by `bs intent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentKind {
    /// Seeking a replacement (`"alternative to X"`).
    Alternative,
    /// Seeking a workflow or solution (`"how do I ..."`).
    HowTo,
    /// Expressing frustration or missing feature (`"problem with ..."`, `"hate ..."`).
    PainPoint,
    /// Comparing options (`"X vs Y"`).
    Comparison,
}

/// Query parameters for `bs intent`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentQuery {
    /// Product, technology, or problem domain.
    pub topic: String,
    /// Optional filter to focus on a specific intent kind.
    pub kind: Option<IntentKind>,
    /// Maximum results to return.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

const fn default_limit() -> usize {
    20
}

impl IntentQuery {
    /// Creates an intent discovery query for `topic`.
    #[must_use]
    pub fn new(topic: impl Into<String>) -> Self {
        Self {
            topic: topic.into(),
            kind: None,
            limit: 20,
        }
    }
}

/// Discovered pain-point or alternative discussion item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntentItem {
    /// Classified intent kind.
    pub kind: IntentKind,
    /// Originating platform (`"reddit"`, `"hackernews"`, etc.).
    pub source: String,
    /// Discussion title.
    pub title: String,
    /// Canonical URL.
    pub url: String,
    /// Engagement score (upvotes/points).
    pub engagement: i64,
    /// Comment count.
    pub comments: i64,
    /// Short excerpt of the pain point or recommendation.
    pub snippet: String,
}

/// Discovers user pain points, `"alternative to ..."` threads, and `"how do I ..."` questions.
pub async fn discover_intent(
    fetcher: Arc<dyn Fetcher>,
    query: IntentQuery,
) -> SocialResult<SocialSearchResponse<IntentItem>> {
    let trimmed = query.topic.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let probes = build_intent_probes(trimmed, query.kind);
    let mut set: JoinSet<(
        String,
        SocialResult<Vec<IntentItem>>,
        Vec<PlatformDiagnostic>,
    )> = JoinSet::new();

    for (kind, probe_q) in probes {
        let f_reddit = Arc::clone(&fetcher);
        let q_reddit = probe_q.clone();
        set.spawn(async move {
            let mut rq = RedditSearchQuery::new(q_reddit);
            rq.sort = RedditSort::Relevance;
            rq.time = RedditTime::Year;
            rq.limit = 10;
            match search_reddit(f_reddit, rq).await {
                Ok(res) => {
                    let items = res
                        .items
                        .into_iter()
                        .map(|p| IntentItem {
                            kind: classify_intent(&p.title, kind),
                            source: format!("reddit/r/{}", p.subreddit),
                            title: p.title,
                            url: p.permalink,
                            engagement: p.score,
                            comments: p.num_comments,
                            snippet: p.selftext,
                        })
                        .collect();
                    ("reddit".to_string(), Ok(items), res.warnings)
                }
                Err(e) => ("reddit".to_string(), Err(e), Vec::new()),
            }
        });

        let f_hn = Arc::clone(&fetcher);
        set.spawn(async move {
            let mut nq = NewsQuery::new(probe_q);
            nq.sources = vec![NewsSource::HackerNews];
            nq.limit = 10;
            match search_news(f_hn, nq).await {
                Ok(res) => {
                    let items = res
                        .items
                        .into_iter()
                        .map(|n| IntentItem {
                            kind: classify_intent(&n.title, kind),
                            source: n.source,
                            title: n.title,
                            url: n.url,
                            engagement: n.points.unwrap_or(0),
                            comments: n.comments.unwrap_or(0),
                            snippet: n.snippet,
                        })
                        .collect();
                    ("hackernews".to_string(), Ok(items), res.warnings)
                }
                Err(e) => ("hackernews".to_string(), Err(e), Vec::new()),
            }
        });
    }

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_src, Ok(batch), sub_w)) => {
                items.extend(batch);
                warnings.extend(sub_w);
            }
            Ok((src, Err(err), sub_w)) => {
                warnings.push(error_to_diagnostic(&src, err));
                warnings.extend(sub_w);
            }
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "intent".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    items.sort_by_key(|a| std::cmp::Reverse(a.engagement + a.comments * 2));
    let mut seen = std::collections::HashSet::new();
    items.retain(|i| {
        let key = canonicalize_url(&i.url).unwrap_or_else(|| i.url.clone());
        seen.insert(key)
    });
    if items.len() > query.limit.max(1) {
        items.truncate(query.limit.max(1));
    }

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
    })
}

fn build_intent_probes(topic: &str, filter: Option<IntentKind>) -> Vec<(IntentKind, String)> {
    let all = vec![
        (IntentKind::Alternative, format!("alternative to {topic}")),
        (IntentKind::HowTo, format!("how do I {topic}")),
        (IntentKind::PainPoint, format!("problem with {topic}")),
        (IntentKind::Comparison, format!("{topic} vs")),
    ];
    match filter {
        Some(k) => all.into_iter().filter(|(kind, _)| *kind == k).collect(),
        None => all,
    }
}

fn classify_intent(title: &str, fallback: IntentKind) -> IntentKind {
    let lower = title.to_ascii_lowercase();
    if lower.contains("alternative")
        || lower.contains("replace")
        || lower.contains("switching from")
    {
        IntentKind::Alternative
    } else if lower.contains("how do i") || lower.contains("how to") {
        IntentKind::HowTo
    } else if lower.contains(" vs ") || lower.contains("versus") {
        IntentKind::Comparison
    } else if lower.contains("problem") || lower.contains("issue") || lower.contains("frustrat") {
        IntentKind::PainPoint
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn intent_discovers_alternatives_and_how_tos() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "reddit.com",
                    r#"{"data":{"children":[{"data":{"id":"r1","title":"Best alternative to ElasticSearch?","subreddit":"devops","author":"u1","score":85,"num_comments":24,"permalink":"/r/devops/comments/r1/alt/","selftext":"Too heavy","created_utc":1.0}}]}}"#,
                )
                .with_json(
                    "hn.algolia.com",
                    r#"{"hits":[{"objectID":"h1","title":"How do I tune Postgres vacuum?","url":"https://news.ycombinator.com/item?id=h1","author":"u2","points":120,"num_comments":40}]}"#,
                ),
        );

        let res = discover_intent(mock.clone(), IntentQuery::new("ElasticSearch"))
            .await
            .expect("intent");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 2);
        assert!(res.items.iter().any(|i| i.kind == IntentKind::Alternative));
        assert!(res.items.iter().any(|i| i.kind == IntentKind::HowTo));
    }
}

#![forbid(unsafe_code)]
//! Pain-point and alternative discovery (`bs intent`: `"alternative to ..."` / `"how do I ..."`).

use std::sync::Arc;
use std::time::{Duration, Instant};

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::news::{NewsQuery, NewsSource, search_news};
use crate::reddit::{RedditSearchQuery, RedditSort, RedditTime, search_reddit};
use crate::types::{
    DemandSummary, PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse,
};
use crate::util::{canonicalize_url, elapsed_ms, error_to_diagnostic};

const INTENT_OVERALL_DEADLINE: Duration = Duration::from_secs(9);
const INTENT_LEG_TIMEOUT: Duration = Duration::from_millis(4_500);
const PULLPUSH_CONCURRENCY: usize = bs_core::MAX_CONCURRENT_PER_HOST;

/// Curated open-source alternative mapping entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenSourceAlternative {
    /// Proprietary product or platform name.
    pub proprietary: &'static str,
    /// Open-source alternative names.
    pub alternatives: &'static [&'static str],
    /// Tool category label.
    pub category: &'static str,
}

/// Curated lookup table for common `"open-source alternative to X"` queries.
pub const OPEN_SOURCE_ALTERNATIVES: &[OpenSourceAlternative] = &[
    OpenSourceAlternative {
        proprietary: "Notion",
        alternatives: &["AppFlowy", "Outline", "Logseq", "Affine"],
        category: "knowledge-base",
    },
    OpenSourceAlternative {
        proprietary: "Slack",
        alternatives: &["Mattermost", "Zulip", "Element (Matrix)", "Rocket.Chat"],
        category: "team-chat",
    },
    OpenSourceAlternative {
        proprietary: "Firebase",
        alternatives: &["Supabase", "Appwrite", "PocketBase"],
        category: "baas",
    },
    OpenSourceAlternative {
        proprietary: "Airtable",
        alternatives: &["NocoDB", "Baserow", "Teable"],
        category: "spreadsheet-db",
    },
    OpenSourceAlternative {
        proprietary: "Elasticsearch",
        alternatives: &["OpenSearch", "Meilisearch", "Typesense", "Tantivy"],
        category: "search",
    },
    OpenSourceAlternative {
        proprietary: "Figma",
        alternatives: &["Penpot"],
        category: "design",
    },
    OpenSourceAlternative {
        proprietary: "Datadog",
        alternatives: &["Grafana + Prometheus", "SigNoz", "OpenObserve"],
        category: "observability",
    },
    OpenSourceAlternative {
        proprietary: "Auth0",
        alternatives: &["Keycloak", "SuperTokens", "Authentik"],
        category: "identity",
    },
    OpenSourceAlternative {
        proprietary: "Jira",
        alternatives: &["Plane", "Linear-style Taiga", "OpenProject"],
        category: "project-management",
    },
];

/// Looks up curated open-source alternatives matching a product name or category substring.
#[must_use]
pub fn lookup_open_source_alternatives(query: &str) -> Vec<&'static OpenSourceAlternative> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    OPEN_SOURCE_ALTERNATIVES
        .iter()
        .filter(|entry| {
            entry.proprietary.to_ascii_lowercase().contains(&needle)
                || entry.category.to_ascii_lowercase().contains(&needle)
                || needle.contains(&entry.proprietary.to_ascii_lowercase())
        })
        .collect()
}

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
    /// Preferred recency window in days (default: `90`; `None` disables time filtering).
    #[serde(default = "default_days")]
    pub days: Option<u64>,
    /// When true, strip URLs from returned items to keep output text-only.
    #[serde(default)]
    pub text_only: bool,
}

const fn default_limit() -> usize {
    20
}

const fn default_days() -> Option<u64> {
    Some(90)
}

impl IntentQuery {
    /// Creates an intent discovery query for `topic`.
    #[must_use]
    pub fn new(topic: impl Into<String>) -> Self {
        Self {
            topic: topic.into(),
            kind: None,
            limit: 20,
            days: default_days(),
            text_only: false,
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
    /// Optional Unix epoch seconds timestamp (used for recency boost).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_utc: Option<f64>,
    /// Recency-weighted ranking score.
    #[serde(default)]
    pub score: f64,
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
    if query.limit == 0 {
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: elapsed_ms(started),
            demand: None,
        });
    }
    let probes = build_intent_probes(trimmed, query.kind);
    let mut set: JoinSet<(
        String,
        SocialResult<Vec<IntentItem>>,
        Vec<PlatformDiagnostic>,
    )> = JoinSet::new();

    let reddit_time = match query.days {
        Some(d) if d <= 31 => RedditTime::Month,
        Some(d) if d <= 365 => RedditTime::Year,
        _ => RedditTime::All,
    };
    let target_days = query.days.unwrap_or(90).max(1) as f64;
    let now_secs = current_epoch_secs();
    let disabled = crate::reddit::disabled_forum_source_ids();
    let reddit_disabled = disabled.iter().any(|id| id.eq_ignore_ascii_case("reddit"));
    let pp_sem = Arc::new(Semaphore::new(PULLPUSH_CONCURRENCY));

    for (kind, probe_q) in probes {
        if !reddit_disabled {
            let f_reddit = Arc::clone(&fetcher);
            let q_reddit = probe_q.clone();
            let pp_sem = Arc::clone(&pp_sem);
            set.spawn(async move {
                let Ok(_permit) = pp_sem.acquire_owned().await else {
                    return ("reddit".to_string(), Ok(Vec::new()), Vec::new());
                };
                let mut rq = RedditSearchQuery::new(q_reddit);
                rq.sort = RedditSort::Relevance;
                rq.time = reddit_time;
                rq.limit = 10;
                match tokio::time::timeout(INTENT_LEG_TIMEOUT, search_reddit(f_reddit, rq)).await {
                    Ok(Ok(res)) => {
                        let items = res
                            .items
                            .into_iter()
                            .map(|p| {
                                let ts = (p.created_utc > 0.0).then_some(p.created_utc);
                                let base_eng = (p.score + p.num_comments * 2).max(1) as f64;
                                let score =
                                    base_eng * recency_multiplier(ts, now_secs, target_days);
                                IntentItem {
                                    kind: classify_intent(&p.title, kind),
                                    source: if p.subreddit.is_empty() {
                                        "reddit".to_string()
                                    } else {
                                        format!("reddit/r/{}", p.subreddit)
                                    },
                                    title: p.title,
                                    url: p.permalink,
                                    engagement: p.score,
                                    comments: p.num_comments,
                                    snippet: p.selftext,
                                    created_utc: ts,
                                    score,
                                }
                            })
                            .collect();
                        ("reddit".to_string(), Ok(items), res.warnings)
                    }
                    Ok(Err(e)) => ("reddit".to_string(), Err(e), Vec::new()),
                    Err(_) => (
                        "reddit".to_string(),
                        Ok(Vec::new()),
                        vec![PlatformDiagnostic::SourceError {
                            platform: "reddit".to_string(),
                            detail: format!("timed out after {}ms", INTENT_LEG_TIMEOUT.as_millis()),
                        }],
                    ),
                }
            });
        }

        let f_hn = Arc::clone(&fetcher);
        set.spawn(async move {
            let mut nq = NewsQuery::new(probe_q);
            nq.sources = vec![NewsSource::HackerNews];
            nq.limit = 10;
            match tokio::time::timeout(INTENT_LEG_TIMEOUT, search_news(f_hn, nq)).await {
                Ok(Ok(res)) => {
                    let items = res
                        .items
                        .into_iter()
                        .map(|n| {
                            let pts = n.points.unwrap_or(0);
                            let cmt = n.comments.unwrap_or(0);
                            let ts = n.published_at.as_deref().and_then(parse_iso_year_approx);
                            let base_eng = (pts + cmt * 2).max(1) as f64;
                            let score = base_eng * recency_multiplier(ts, now_secs, target_days);
                            IntentItem {
                                kind: classify_intent(&n.title, kind),
                                source: n.source,
                                title: n.title,
                                url: n.url,
                                engagement: pts,
                                comments: cmt,
                                snippet: n.snippet,
                                created_utc: ts,
                                score,
                            }
                        })
                        .collect();
                    ("hackernews".to_string(), Ok(items), res.warnings)
                }
                Ok(Err(e)) => ("hackernews".to_string(), Err(e), Vec::new()),
                Err(_) => (
                    "hackernews".to_string(),
                    Ok(Vec::new()),
                    vec![PlatformDiagnostic::SourceError {
                        platform: "hackernews".to_string(),
                        detail: format!("timed out after {}ms", INTENT_LEG_TIMEOUT.as_millis()),
                    }],
                ),
            }
        });
    }

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    let deadline = tokio::time::Instant::now() + INTENT_OVERALL_DEADLINE;
    loop {
        match tokio::time::timeout_at(deadline, set.join_next()).await {
            Ok(Some(Ok((_src, Ok(batch), sub_w)))) => {
                items.extend(batch);
                warnings.extend(sub_w);
            }
            Ok(Some(Ok((src, Err(err), sub_w)))) => {
                warnings.push(error_to_diagnostic(&src, err));
                warnings.extend(sub_w);
            }
            Ok(Some(Err(err))) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "intent".to_string(),
                detail: err.to_string(),
            }),
            Ok(None) => break,
            Err(_) => {
                set.abort_all();
                warnings.push(PlatformDiagnostic::SourceError {
                    platform: "intent".to_string(),
                    detail: format!(
                        "overall deadline reached ({}ms); returning partial results",
                        INTENT_OVERALL_DEADLINE.as_millis()
                    ),
                });
                break;
            }
        }
    }

    items.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut seen = std::collections::HashSet::new();
    items.retain(|i| {
        let key = canonicalize_url(&i.url).unwrap_or_else(|| i.url.clone());
        seen.insert(key)
    });
    items.truncate(query.limit);
    if query.text_only {
        for item in &mut items {
            item.url.clear();
        }
    }
    let warnings = dedup_warnings_with_counts(warnings);

    let engagements: Vec<u64> = items.iter().map(|i| i.engagement.max(0) as u64).collect();
    let comments: Vec<u64> = items.iter().map(|i| i.comments.max(0) as u64).collect();
    let demand = Some(DemandSummary::from_metrics(&engagements, &comments));

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand,
    })
}

fn dedup_warnings_with_counts(warnings: Vec<PlatformDiagnostic>) -> Vec<PlatformDiagnostic> {
    let mut order: Vec<(String, PlatformDiagnostic, usize)> = Vec::new();
    let mut index_by_key: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for w in warnings {
        let key = serde_json::to_string(&w).unwrap_or_else(|_| format!("{w:?}"));
        if let Some(&idx) = index_by_key.get(&key) {
            order[idx].2 += 1;
        } else {
            let idx = order.len();
            index_by_key.insert(key, idx);
            order.push((String::new(), w, 1));
        }
    }
    order
        .into_iter()
        .map(|(_, mut w, count)| {
            if count > 1 {
                match &mut w {
                    PlatformDiagnostic::SourceError { detail, .. }
                    | PlatformDiagnostic::SchemaChanged { detail, .. }
                    | PlatformDiagnostic::FallbackUsed { detail, .. } => {
                        *detail = format!("{detail} (x{count})");
                    }
                    PlatformDiagnostic::AuthRequired { hint, .. }
                    | PlatformDiagnostic::CdpRequired { hint, .. } => {
                        *hint = format!("{hint} (x{count})");
                    }
                    PlatformDiagnostic::RateLimited { .. } => {}
                }
            }
            w
        })
        .collect()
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

fn current_epoch_secs() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Boosts items inside `window_days` and gently decays older threads while keeping
/// undated dork fallback items neutral (`1.0`).
fn recency_multiplier(created_utc: Option<f64>, now_secs: f64, window_days: f64) -> f64 {
    let Some(ts) = created_utc.filter(|t| *t > 1_000_000_000.0) else {
        return 1.0;
    };
    if now_secs <= ts {
        return 2.0;
    }
    let age_days = (now_secs - ts) / 86_400.0;
    if age_days <= window_days {
        2.0 - (age_days / window_days) * 0.5
    } else {
        let extra = age_days - window_days;
        (1.0 / (1.0 + extra / (window_days * 2.0))).max(0.25)
    }
}

/// Lightweight ISO-8601 `YYYY-MM-DD...` parser yielding approximate Unix epoch seconds.
fn parse_iso_year_approx(raw: &str) -> Option<f64> {
    let date_part = raw.split('T').next()?;
    let mut parts = date_part.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next().unwrap_or("1").parse().ok()?;
    let day: i64 = parts.next().unwrap_or("1").parse().ok()?;
    if !(1970..=2100).contains(&year) {
        return None;
    }
    let days_since_epoch = (year - 1970) * 365
        + (year - 1969) / 4
        + (month - 1).clamp(0, 11) * 30
        + (day - 1).clamp(0, 30);
    Some((days_since_epoch as f64) * 86_400.0)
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
                    "api.pullpush.io",
                    r#"{"data":[{"id":"r1","title":"Best alternative to ElasticSearch?","subreddit":"devops","author":"u1","score":85,"num_comments":24,"permalink":"/r/devops/comments/r1/alt/","selftext":"Too heavy","created_utc":1.0}]}"#,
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
        let demand = res.demand.expect("demand summary");
        assert_eq!(demand.stories_count, 2);
        assert_eq!(demand.top5_points_sum, 205);
    }

    #[test]
    fn open_source_alternatives_lookup_matches_products_and_categories() {
        let es = lookup_open_source_alternatives("elasticsearch");
        assert_eq!(es.len(), 1);
        assert!(es[0].alternatives.contains(&"OpenSearch"));

        let by_cat = lookup_open_source_alternatives("baas");
        assert_eq!(by_cat.len(), 1);
        assert_eq!(by_cat[0].proprietary, "Firebase");

        assert!(lookup_open_source_alternatives("   ").is_empty());
        assert_eq!(PULLPUSH_CONCURRENCY, bs_core::MAX_CONCURRENT_PER_HOST);
    }
}

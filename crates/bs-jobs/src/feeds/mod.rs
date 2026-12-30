#![forbid(unsafe_code)]
//! Tier 2 orchestrator for free zero-key job APIs and feeds.

pub mod json_feeds;
pub mod linkedin_guest;
pub mod regional;
pub mod xml_hn_feeds;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bs_core::traits::{FetchRequest, Fetcher, ImpersonateProfile};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use tokio::task::JoinSet;

use crate::normalize::matches_query_tokens;
use crate::types::{JobQuery, JobRecord, JobResult, JobTier, SourceDiagnostic};

const FEED_TIER_DEADLINE: Duration = Duration::from_secs(7);
const HN_WHOS_HIRING_STORIES_URL: &str = "https://hn.algolia.com/api/v1/search_by_date?tags=ask_hn&query=%22Who+is+hiring%22&hitsPerPage=5";

/// Extracts recent `"Ask HN: Who is hiring?"` story IDs from an Algolia `ask_hn` response.
#[must_use]
pub fn extract_whos_hiring_story_ids(body: &str, max_ids: usize) -> Vec<String> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(hits) = val.get("hits").and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    hits.iter()
        .filter(|h| {
            let title = h
                .get("title")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            title.contains("who is hiring") && !title.contains("wants to be hired")
        })
        .filter_map(|h| {
            h.get("objectID")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
                .map(ToOwned::to_owned)
        })
        .take(max_ids)
        .collect()
}

#[derive(Debug, Clone, Copy)]
enum FeedKind {
    RemoteOk,
    Remotive,
    Arbeitnow,
    Jobicy,
    Himalayas,
    WeWorkRemotely,
    HnHiring,
    LinkedinGuest,
}

impl FeedKind {
    const ALL: [Self; 8] = [
        Self::RemoteOk,
        Self::Remotive,
        Self::Arbeitnow,
        Self::Jobicy,
        Self::Himalayas,
        Self::WeWorkRemotely,
        Self::HnHiring,
        Self::LinkedinGuest,
    ];

    const fn as_str(self) -> &'static str {
        match self {
            Self::RemoteOk => "remoteok",
            Self::Remotive => "remotive",
            Self::Arbeitnow => "arbeitnow",
            Self::Jobicy => "jobicy",
            Self::Himalayas => "himalayas",
            Self::WeWorkRemotely => "weworkremotely",
            Self::HnHiring => "hn_hiring",
            Self::LinkedinGuest => "linkedin_guest",
        }
    }

    const fn timeout_ms(self) -> u64 {
        match self {
            Self::WeWorkRemotely => 6_000,
            Self::LinkedinGuest => 6_000,
            _ => 5_000,
        }
    }

    fn url(self, encoded_query: &str, encoded_location: &str) -> String {
        match self {
            Self::RemoteOk => "https://remoteok.com/api".to_string(),
            Self::Remotive => {
                format!("https://remotive.com/api/remote-jobs?search={encoded_query}")
            }
            Self::Arbeitnow => "https://www.arbeitnow.com/api/job-board-api".to_string(),
            Self::Jobicy => {
                format!("https://jobicy.com/api/v2/remote-jobs?count=25&tag={encoded_query}")
            }
            Self::Himalayas => "https://himalayas.app/jobs/api?limit=30".to_string(),
            Self::WeWorkRemotely => "https://weworkremotely.com/remote-jobs.rss".to_string(),
            Self::HnHiring => HN_WHOS_HIRING_STORIES_URL.to_string(),
            Self::LinkedinGuest => format!(
                "https://www.linkedin.com/jobs-guest/jobs/api/seeMoreJobPostings/search?keywords={encoded_query}&location={encoded_location}&start=0"
            ),
        }
    }

    fn parse(self, body: &str) -> JobResult<Vec<JobRecord>> {
        match self {
            Self::RemoteOk => json_feeds::parse_remoteok(body),
            Self::Remotive => json_feeds::parse_remotive(body),
            Self::Arbeitnow => json_feeds::parse_arbeitnow(body),
            Self::Jobicy => json_feeds::parse_jobicy(body),
            Self::Himalayas => json_feeds::parse_himalayas(body),
            Self::WeWorkRemotely => xml_hn_feeds::parse_weworkremotely_rss(body),
            Self::HnHiring => xml_hn_feeds::parse_hn_whos_hiring(body),
            Self::LinkedinGuest => linkedin_guest::parse_linkedin_guest(body),
        }
    }
}

fn is_transient_connect_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("connect")
        || lower.contains("timeout")
        || lower.contains("timed out")
        || lower.contains("reset")
        || lower.contains("dns")
        || lower.contains("broken pipe")
}

fn retry_429_delay_ms() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    350 + u64::from(nanos % 450)
}

/// Runs Tier 2 free zero-key feed fan-out concurrently across all 8 adapters.
pub async fn fetch_feed_jobs(
    fetcher: Arc<dyn Fetcher>,
    query: &JobQuery,
) -> (Vec<JobRecord>, Vec<SourceDiagnostic>) {
    let encoded_query = utf8_percent_encode(query.query.trim(), NON_ALPHANUMERIC).to_string();
    let raw_location = query
        .location
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(if query.remote_only {
            Some("Remote")
        } else {
            query
                .country
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("");
    let encoded_location = utf8_percent_encode(raw_location, NON_ALPHANUMERIC).to_string();
    let q_text = query.query.clone();
    let disabled = crate::registry::disabled_job_source_ids();

    let mut set = JoinSet::new();
    for kind in FeedKind::ALL.into_iter().filter(|kind| {
        !disabled
            .iter()
            .any(|id| id.eq_ignore_ascii_case(kind.as_str()))
    }) {
        let fetcher = Arc::clone(&fetcher);
        let url = kind.url(&encoded_query, &encoded_location);
        let encoded_query = encoded_query.clone();
        let q_text = q_text.clone();
        set.spawn(async move {
            let timeout = Duration::from_millis(kind.timeout_ms());
            if matches!(kind, FeedKind::HnHiring) {
                let story_res = tokio::time::timeout(timeout, async {
                    let mut req = FetchRequest::get(HN_WHOS_HIRING_STORIES_URL.to_string());
                    req.allow_fallbacks = false;
                    req.solve_challenges = false;
                    req.timeout_ms = kind.timeout_ms();
                    req.max_bytes = 2 * 1024 * 1024;
                    match fetcher.fetch(req.clone()).await {
                        Err(e) if is_transient_connect_error(&e.to_string()) => {
                            fetcher.fetch(req).await
                        }
                        other => other,
                    }
                })
                .await;
                let story_ids = match story_res {
                    Ok(Ok(resp)) if resp.status < 400 => {
                        let body = String::from_utf8_lossy(&resp.body);
                        extract_whos_hiring_story_ids(&body, 2)
                    }
                    Ok(Ok(resp)) => {
                        return (
                            Vec::new(),
                            SourceDiagnostic {
                                source: kind.as_str().to_string(),
                                tier: JobTier::Feed,
                                count: 0,
                                warning: Some(format!("HTTP {} fetching HN hiring threads", resp.status)),
                            },
                        );
                    }
                    Ok(Err(e)) => {
                        return (
                            Vec::new(),
                            SourceDiagnostic {
                                source: kind.as_str().to_string(),
                                tier: JobTier::Feed,
                                count: 0,
                                warning: Some(e.to_string()),
                            },
                        );
                    }
                    Err(_) => {
                        return (
                            Vec::new(),
                            SourceDiagnostic {
                                source: kind.as_str().to_string(),
                                tier: JobTier::Feed,
                                count: 0,
                                warning: Some(format!("timed out after {}ms", timeout.as_millis())),
                            },
                        );
                    }
                };
                if story_ids.is_empty() {
                    return (
                        Vec::new(),
                        SourceDiagnostic {
                            source: kind.as_str().to_string(),
                            tier: JobTier::Feed,
                            count: 0,
                            warning: Some("no recent Ask HN: Who is hiring? thread found".to_string()),
                        },
                    );
                }
                let mut matched = Vec::new();
                let mut last_warning = None;
                for story_id in story_ids {
                    let comment_url = if encoded_query.is_empty() {
                        format!(
                            "https://hn.algolia.com/api/v1/search_by_date?tags=comment,story_{story_id}&hitsPerPage=25"
                        )
                    } else {
                        format!(
                            "https://hn.algolia.com/api/v1/search_by_date?tags=comment,story_{story_id}&query={encoded_query}&hitsPerPage=25"
                        )
                    };
                    let mut req = FetchRequest::get(comment_url);
                    req.allow_fallbacks = false;
                    req.solve_challenges = false;
                    req.timeout_ms = kind.timeout_ms();
                    req.max_bytes = 8 * 1024 * 1024;
                    match tokio::time::timeout(timeout, fetcher.fetch(req)).await {
                        Ok(Ok(resp)) if resp.status < 400 => {
                            let body = String::from_utf8_lossy(&resp.body);
                            match xml_hn_feeds::parse_hn_whos_hiring(&body) {
                                Ok(all) => {
                                    matched.extend(all.into_iter().filter(|j| {
                                        matches_query_tokens(
                                            &q_text,
                                            &j.title,
                                            &j.company,
                                            j.snippet.as_deref(),
                                        )
                                    }));
                                }
                                Err(e) => last_warning = Some(e.to_string()),
                            }
                        }
                        Ok(Ok(resp)) => last_warning = Some(format!("HTTP {}", resp.status)),
                        Ok(Err(e)) => last_warning = Some(e.to_string()),
                        Err(_) => {
                            last_warning =
                                Some(format!("timed out after {}ms", timeout.as_millis()));
                        }
                    }
                }
                let count = matched.len();
                return (
                    matched,
                    SourceDiagnostic {
                        source: kind.as_str().to_string(),
                        tier: JobTier::Feed,
                        count,
                        warning: if count == 0 { last_warning } else { None },
                    },
                );
            }
            let make_req = || {
                let mut req = FetchRequest::get(url.clone());
                req.allow_fallbacks = false;
                req.solve_challenges = false;
                req.timeout_ms = kind.timeout_ms();
                req.max_bytes = 16 * 1024 * 1024;
                if matches!(kind, FeedKind::LinkedinGuest) {
                    req.impersonate = ImpersonateProfile::Chrome;
                    req.stealthy_headers = true;
                    req.headers
                        .push(("Accept-Language".to_string(), "en-US,en;q=0.9".to_string()));
                }
                req
            };
            let leg_fut = async {
                match fetcher.fetch(make_req()).await {
                    Err(e)
                        if matches!(kind, FeedKind::HnHiring)
                            && is_transient_connect_error(&e.to_string()) =>
                    {
                        fetcher.fetch(make_req()).await
                    }
                    Ok(resp) if matches!(kind, FeedKind::LinkedinGuest) && resp.status == 429 => {
                        tokio::time::sleep(Duration::from_millis(retry_429_delay_ms())).await;
                        fetcher.fetch(make_req()).await
                    }
                    Err(
                        bs_core::BeastError::HttpStatus(429)
                        | bs_core::BeastError::Blocked {
                            status: Some(429), ..
                        },
                    ) if matches!(kind, FeedKind::LinkedinGuest) => {
                        tokio::time::sleep(Duration::from_millis(retry_429_delay_ms())).await;
                        fetcher.fetch(make_req()).await
                    }
                    other => other,
                }
            };
            let result = tokio::time::timeout(timeout, leg_fut).await;
            match result {
                Ok(Ok(resp)) if resp.status < 400 => {
                    let body = String::from_utf8_lossy(&resp.body);
                    match kind.parse(&body) {
                        Ok(all) => {
                            let matched: Vec<JobRecord> = all
                                .into_iter()
                                .filter(|j| {
                                    matches_query_tokens(
                                        &q_text,
                                        &j.title,
                                        &j.company,
                                        j.snippet.as_deref(),
                                    )
                                })
                                .collect();
                            let count = matched.len();
                            (
                                matched,
                                SourceDiagnostic {
                                    source: kind.as_str().to_string(),
                                    tier: JobTier::Feed,
                                    count,
                                    warning: None,
                                },
                            )
                        }
                        Err(e) => (
                            Vec::new(),
                            SourceDiagnostic {
                                source: kind.as_str().to_string(),
                                tier: JobTier::Feed,
                                count: 0,
                                warning: Some(e.to_string()),
                            },
                        ),
                    }
                }
                Ok(Ok(resp)) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: kind.as_str().to_string(),
                        tier: JobTier::Feed,
                        count: 0,
                        warning: Some(format!("HTTP {}", resp.status)),
                    },
                ),
                Ok(Err(e)) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: kind.as_str().to_string(),
                        tier: JobTier::Feed,
                        count: 0,
                        warning: Some(e.to_string()),
                    },
                ),
                Err(_) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: kind.as_str().to_string(),
                        tier: JobTier::Feed,
                        count: 0,
                        warning: Some(format!("timed out after {}ms", timeout.as_millis())),
                    },
                ),
            }
        });
    }

    let mut jobs = Vec::new();
    let mut diagnostics = Vec::new();
    let deadline = tokio::time::Instant::now() + FEED_TIER_DEADLINE;
    loop {
        match tokio::time::timeout_at(deadline, set.join_next()).await {
            Ok(Some(Ok((batch, diag)))) => {
                jobs.extend(batch);
                diagnostics.push(diag);
            }
            Ok(Some(Err(e))) => diagnostics.push(SourceDiagnostic {
                source: "feed".to_string(),
                tier: JobTier::Feed,
                count: 0,
                warning: Some(e.to_string()),
            }),
            Ok(None) => break,
            Err(_) => {
                set.abort_all();
                diagnostics.push(SourceDiagnostic {
                    source: "feed".to_string(),
                    tier: JobTier::Feed,
                    count: 0,
                    warning: Some(format!(
                        "tier deadline reached ({}ms); returning partial results",
                        FEED_TIER_DEADLINE.as_millis()
                    )),
                });
                break;
            }
        }
    }
    (jobs, diagnostics)
}

#[cfg(test)]
mod tests {
    use super::extract_whos_hiring_story_ids;

    #[test]
    fn extract_whos_hiring_story_ids_filters_to_hiring_threads() {
        let body = r#"{"hits":[
            {"objectID":"101","title":"Ask HN: Who wants to be hired? (January 2026)"},
            {"objectID":"202","title":"Ask HN: Who is hiring? (January 2026)"},
            {"objectID":"303","title":"Ask HN: Who is hiring? (December 2025)"},
            {"objectID":"bad","title":"Ask HN: Who is hiring? (Invalid ID)"}
        ]}"#;
        assert_eq!(
            extract_whos_hiring_story_ids(body, 2),
            vec!["202".to_string(), "303".to_string()]
        );
    }
}

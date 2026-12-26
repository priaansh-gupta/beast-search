#![forbid(unsafe_code)]
//! Tier 2 orchestrator for free zero-key job APIs and feeds.

pub mod json_feeds;
pub mod linkedin_guest;
pub mod xml_hn_feeds;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bs_core::traits::{FetchRequest, Fetcher, ImpersonateProfile};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use tokio::task::JoinSet;

use crate::normalize::matches_query_tokens;
use crate::types::{JobQuery, JobRecord, JobResult, JobTier, SourceDiagnostic};

const FEED_TIER_DEADLINE: Duration = Duration::from_secs(7);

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
            Self::HnHiring => format!(
                "https://hn.algolia.com/api/v1/search_by_date?tags=comment&query=hiring+{encoded_query}&hitsPerPage=25"
            ),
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
        let q_text = q_text.clone();
        set.spawn(async move {
            let timeout = Duration::from_millis(kind.timeout_ms());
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

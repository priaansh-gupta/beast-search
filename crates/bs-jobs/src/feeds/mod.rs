#![forbid(unsafe_code)]
//! Tier 2 orchestrator for free zero-key job APIs and feeds.

pub mod json_feeds;
pub mod xml_hn_feeds;

use std::sync::Arc;

use bs_core::traits::{FetchRequest, Fetcher};
use futures_util::future::join_all;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::normalize::matches_query_tokens;
use crate::types::{JobQuery, JobRecord, JobResult, JobTier, SourceDiagnostic};

#[derive(Debug, Clone, Copy)]
enum FeedKind {
    RemoteOk,
    Remotive,
    Arbeitnow,
    Jobicy,
    Himalayas,
    WeWorkRemotely,
    HnHiring,
}

impl FeedKind {
    const ALL: [Self; 7] = [
        Self::RemoteOk,
        Self::Remotive,
        Self::Arbeitnow,
        Self::Jobicy,
        Self::Himalayas,
        Self::WeWorkRemotely,
        Self::HnHiring,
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
        }
    }

    fn url(self, encoded_query: &str) -> String {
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
        }
    }
}

/// Runs Tier 2 free zero-key feed fan-out concurrently across all 7 adapters.
pub async fn fetch_feed_jobs(
    fetcher: Arc<dyn Fetcher>,
    query: &JobQuery,
) -> (Vec<JobRecord>, Vec<SourceDiagnostic>) {
    let encoded_query = utf8_percent_encode(query.query.trim(), NON_ALPHANUMERIC).to_string();
    let q_text = query.query.clone();

    let tasks = FeedKind::ALL.into_iter().map(|kind| {
        let fetcher = Arc::clone(&fetcher);
        let url = kind.url(&encoded_query);
        let q_text = q_text.clone();
        async move {
            let mut req = FetchRequest::get(url);
            req.allow_fallbacks = false;
            req.solve_challenges = false;
            req.timeout_ms = 12_000;
            match fetcher.fetch(req).await {
                Ok(resp) if resp.status < 400 => {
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
                Ok(resp) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: kind.as_str().to_string(),
                        tier: JobTier::Feed,
                        count: 0,
                        warning: Some(format!("HTTP {}", resp.status)),
                    },
                ),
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
    });

    let results = join_all(tasks).await;
    let mut jobs = Vec::new();
    let mut diagnostics = Vec::with_capacity(results.len());
    for (batch, diag) in results {
        jobs.extend(batch);
        diagnostics.push(diag);
    }
    (jobs, diagnostics)
}

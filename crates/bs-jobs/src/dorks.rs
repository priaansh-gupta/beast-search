#![forbid(unsafe_code)]
//! Tier 3 declarative country job board dork routing via [`SearchProvider`].

use std::sync::Arc;

use bs_core::traits::{SearchHit, SearchProvider};
use futures_util::future::join_all;
use tokio::sync::Semaphore;

use crate::normalize::{canonicalize_url, detect_remote, infer_country, parse_salary};
use crate::registry::filter_job_boards;
use crate::types::{JobBoardEntry, JobQuery, JobRecord, JobTier, SourceDiagnostic};

const MAX_CONCURRENT_DORKS: usize = 4;

/// A planned `site:` dork search targeting a single job board entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DorkPlan {
    /// Target job board from `data/job_boards.json`.
    pub board: JobBoardEntry,
    /// Full search engine query string.
    pub search_query: String,
}

/// Builds bounded `site:<domain>` dork plans from the declarative job board registry.
#[must_use]
pub fn plan_dorks(query: &JobQuery) -> Vec<DorkPlan> {
    let limit = query.max_dork_queries.max(1);
    let boards = filter_job_boards(query.country.as_deref(), query.region.as_deref());
    let mut base_terms = query.query.trim().to_string();
    if query.remote_only && !base_terms.to_ascii_lowercase().contains("remote") {
        base_terms.push_str(" remote");
    }
    if let Some(ref loc) = query.location {
        let trimmed = loc.trim();
        if !trimmed.is_empty() {
            base_terms.push(' ');
            base_terms.push_str(trimmed);
        }
    }

    boards
        .into_iter()
        .take(limit)
        .map(|board| {
            let search_query = format!("site:{} {base_terms}", board.domain);
            DorkPlan {
                board: board.clone(),
                search_query,
            }
        })
        .collect()
}

/// Converts a raw [`SearchHit`] from a board dork into a normalized [`JobRecord`].
#[must_use]
pub fn hit_to_job_record(hit: SearchHit, board: &JobBoardEntry) -> JobRecord {
    let (title, company) = split_title_and_company(&hit.title, &board.name);
    let salary = parse_salary(&hit.snippet).or_else(|| parse_salary(&hit.title));
    let remote = detect_remote(&hit.snippet, &title, Some(&hit.title));
    let country = infer_country(&hit.snippet, &board.country);
    let source = format!("dork:{}", slugify_board(&board.name));

    JobRecord {
        title,
        company,
        location: if remote {
            "Remote".to_string()
        } else {
            board.country.clone()
        },
        salary_min: salary.as_ref().and_then(|s| s.min),
        salary_max: salary.as_ref().and_then(|s| s.max),
        currency: salary.map(|s| s.currency),
        remote,
        posted: None,
        apply_url: canonicalize_url(&hit.url),
        source,
        country,
        snippet: if hit.snippet.trim().is_empty() {
            None
        } else {
            Some(hit.snippet)
        },
        tier: JobTier::Dork,
        score: hit.score,
    }
}

fn split_title_and_company(raw_title: &str, board_name: &str) -> (String, String) {
    let cleaned = raw_title
        .replace(&format!(" - {board_name}"), "")
        .replace(&format!(" | {board_name}"), "")
        .trim()
        .to_string();

    if let Some((left, right)) = cleaned.split_once(" at ") {
        let title = left.trim();
        let company = right.split(['-', '|', '·']).next().unwrap_or(right).trim();
        if !title.is_empty() && !company.is_empty() {
            return (title.to_string(), company.to_string());
        }
    }
    if let Some((left, right)) = cleaned.split_once(" - ") {
        let title = left.trim();
        let company = right.split(['-', '|', '·']).next().unwrap_or(right).trim();
        if !title.is_empty() && !company.is_empty() {
            return (title.to_string(), company.to_string());
        }
    }
    (cleaned, board_name.to_string())
}

fn slugify_board(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

/// Executes Tier 3 board dork searches through the supplied [`SearchProvider`].
pub async fn fetch_dork_jobs(
    provider: Arc<dyn SearchProvider>,
    query: &JobQuery,
) -> (Vec<JobRecord>, Vec<SourceDiagnostic>) {
    let plans = plan_dorks(query);
    let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_DORKS));
    let per_board_limit = query.limit.clamp(5, 15);

    let tasks = plans.into_iter().map(|plan| {
        let provider = Arc::clone(&provider);
        let sem = Arc::clone(&sem);
        async move {
            let source_name = format!("dork:{}", slugify_board(&plan.board.name));
            let _permit = sem.acquire_owned().await;
            match provider.search(&plan.search_query, per_board_limit).await {
                Ok(res) => {
                    let jobs: Vec<JobRecord> = res
                        .hits
                        .into_iter()
                        .map(|h| hit_to_job_record(h, &plan.board))
                        .collect();
                    let count = jobs.len();
                    let warning = if !res.unresponsive_engines.is_empty() && count == 0 {
                        Some(format!(
                            "search engines unresponsive: {}",
                            res.unresponsive_engines
                                .iter()
                                .map(|(e, r)| format!("{e} ({r})"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                    } else {
                        None
                    };
                    (
                        jobs,
                        SourceDiagnostic {
                            source: source_name,
                            tier: JobTier::Dork,
                            count,
                            warning,
                        },
                    )
                }
                Err(e) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: source_name,
                        tier: JobTier::Dork,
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

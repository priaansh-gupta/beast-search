#![forbid(unsafe_code)]
//! Tier 3 declarative country job board dork routing via [`SearchProvider`].

use std::sync::Arc;
use std::time::Duration;

use bs_core::traits::{SearchHit, SearchProvider};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use url::Url;

use crate::normalize::{
    canonicalize_url, detect_remote, infer_country, matches_query_tokens, parse_salary,
};
use crate::registry::filter_job_boards;
use crate::types::{JobBoardEntry, JobQuery, JobRecord, JobTier, SourceDiagnostic};

const MAX_CONCURRENT_DORKS: usize = 8;
const DORK_LEG_TIMEOUT: Duration = Duration::from_millis(3_500);
const DORK_TIER_DEADLINE: Duration = Duration::from_secs(6);

/// Returns a latency-tuned [`bs_search::MetaSearchConfig`] for Tier 3 job board dorks.
#[must_use]
pub fn fast_dork_meta_config() -> bs_search::MetaSearchConfig {
    bs_search::MetaSearchConfig {
        soft_timeout: Duration::from_secs(2),
        hard_timeout: DORK_LEG_TIMEOUT,
        ..bs_search::MetaSearchConfig::default()
    }
}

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
        work_mode: None,
        seniority: None,
        category: None,
        skills: Vec::new(),
        employment_type: None,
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

/// Returns `true` when `url` is HTTP(S) and matches `board_domain` (host or
/// subdomain, plus optional path prefix such as `linkedin.com/jobs`).
#[must_use]
pub fn url_matches_board_domain(url: &str, board_domain: &str) -> bool {
    let Ok(parsed) = Url::parse(url.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let dom = board_domain
        .trim()
        .trim_start_matches("www.")
        .trim_end_matches('/');
    let (expected_host, path_prefix) = match dom.split_once('/') {
        Some((h, p)) => (
            h.to_ascii_lowercase(),
            Some(format!("/{}", p.to_ascii_lowercase())),
        ),
        None => (dom.to_ascii_lowercase(), None),
    };
    if expected_host.is_empty() {
        return false;
    }
    let host_lower = host.to_ascii_lowercase();
    let host_ok = host_lower == expected_host || host_lower.ends_with(&format!(".{expected_host}"));
    if !host_ok {
        return false;
    }
    match path_prefix {
        Some(prefix) => parsed.path().to_ascii_lowercase().starts_with(&prefix),
        None => true,
    }
}

/// Executes Tier 3 board dork searches through the supplied [`SearchProvider`].
pub async fn fetch_dork_jobs(
    provider: Arc<dyn SearchProvider>,
    query: &JobQuery,
) -> (Vec<JobRecord>, Vec<SourceDiagnostic>) {
    let plans = plan_dorks(query);
    let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_DORKS));
    let per_board_limit = query.limit.clamp(5, 15);

    let q_text = query.query.clone();

    let mut set = JoinSet::new();
    for plan in plans {
        let provider = Arc::clone(&provider);
        let sem = Arc::clone(&sem);
        let q_text = q_text.clone();
        set.spawn(async move {
            let source_name = format!("dork:{}", slugify_board(&plan.board.name));
            let _permit = sem.acquire_owned().await;
            match tokio::time::timeout(
                DORK_LEG_TIMEOUT,
                provider.search(&plan.search_query, per_board_limit),
            )
            .await
            {
                Ok(Ok(res)) => {
                    let raw_count = res.hits.len();
                    let jobs: Vec<JobRecord> = res
                        .hits
                        .into_iter()
                        .filter(|h| url_matches_board_domain(&h.url, &plan.board.domain))
                        .map(|h| hit_to_job_record(h, &plan.board))
                        .filter(|j| {
                            matches_query_tokens(
                                &q_text,
                                &j.title,
                                &j.company,
                                j.snippet.as_deref(),
                            )
                        })
                        .collect();
                    let count = jobs.len();
                    let dropped = raw_count.saturating_sub(count);
                    let warning = if count == 0 {
                        let engines_note = if res.unresponsive_engines.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "; unresponsive engines: {}",
                                res.unresponsive_engines
                                    .iter()
                                    .map(|(e, r)| format!("{e} ({r})"))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            )
                        };
                        if dropped > 0 {
                            Some(format!(
                                "dork_blocked: 0 hits matching {} (dropped {dropped} off-domain{engines_note})",
                                plan.board.domain
                            ))
                        } else {
                            Some(format!(
                                "dork_blocked: 0 hits matching {}{engines_note}",
                                plan.board.domain
                            ))
                        }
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
                Ok(Err(e)) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: source_name,
                        tier: JobTier::Dork,
                        count: 0,
                        warning: Some(e.to_string()),
                    },
                ),
                Err(_) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: source_name,
                        tier: JobTier::Dork,
                        count: 0,
                        warning: Some(format!(
                            "dork timed out after {}ms",
                            DORK_LEG_TIMEOUT.as_millis()
                        )),
                    },
                ),
            }
        });
    }

    let mut jobs = Vec::new();
    let mut diagnostics = Vec::new();
    let deadline = tokio::time::Instant::now() + DORK_TIER_DEADLINE;
    loop {
        match tokio::time::timeout_at(deadline, set.join_next()).await {
            Ok(Some(Ok((batch, diag)))) => {
                jobs.extend(batch);
                diagnostics.push(diag);
            }
            Ok(Some(Err(e))) => diagnostics.push(SourceDiagnostic {
                source: "dork".to_string(),
                tier: JobTier::Dork,
                count: 0,
                warning: Some(e.to_string()),
            }),
            Ok(None) => break,
            Err(_) => {
                set.abort_all();
                diagnostics.push(SourceDiagnostic {
                    source: "dork".to_string(),
                    tier: JobTier::Dork,
                    count: 0,
                    warning: Some(format!(
                        "tier deadline reached ({}ms); returning partial results",
                        DORK_TIER_DEADLINE.as_millis()
                    )),
                });
                break;
            }
        }
    }
    (jobs, diagnostics)
}

#![forbid(unsafe_code)]
//! Tier 1 orchestrator for direct public ATS JSON/XML APIs.

pub mod freehire;
pub mod parsers_a;
pub mod parsers_b;
pub mod parsers_fh_a_e;
pub mod parsers_fh_f_m;
pub mod parsers_fh_n_s;
pub mod parsers_fh_t_z;
pub mod wave_b2;

use std::sync::Arc;
use std::time::Duration;

use bs_core::traits::{FetchRequest, Fetcher, HttpMethod};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::normalize::matches_query_tokens;
use crate::registry::{ats_companies, detect_ats_target};
use crate::types::{
    AtsCompany, AtsPlatform, JobQuery, JobRecord, JobResult, JobTier, SourceDiagnostic,
};

const MAX_CONCURRENT_ATS: usize = 8;
const ATS_LEG_TIMEOUT_MS: u64 = 5_000;
const ATS_TIER_DEADLINE: Duration = Duration::from_secs(7);

/// Selects ATS targets for `query` (explicit `companies` or top matching registry boards).
#[must_use]
pub fn select_targets(query: &JobQuery) -> Vec<AtsCompany> {
    if !query.companies.is_empty() {
        return query
            .companies
            .iter()
            .filter_map(|c| detect_ats_target(c))
            .collect();
    }

    let limit = query.max_ats_boards.max(1);
    let want_country = query
        .country
        .as_deref()
        .map(|c| c.trim().to_ascii_uppercase());

    let mut candidates: Vec<&AtsCompany> = ats_companies()
        .iter()
        .filter(|c| match &want_country {
            None => true,
            Some(wc) if wc.is_empty() || wc == "GLOBAL" => true,
            Some(wc) => {
                c.country.eq_ignore_ascii_case(wc) || c.country.eq_ignore_ascii_case("GLOBAL")
            }
        })
        .collect();

    if candidates.is_empty() {
        candidates = ats_companies().iter().collect();
    }

    candidates.into_iter().take(limit).cloned().collect()
}

/// Builds the [`FetchRequest`] for a given [`AtsCompany`] board.
#[must_use]
pub fn build_ats_request(company: &AtsCompany, query_text: &str) -> FetchRequest {
    let mut req = match company.ats {
        AtsPlatform::Greenhouse => FetchRequest::get(format!(
            "https://boards-api.greenhouse.io/v1/boards/{}/jobs?content=true",
            company.slug
        )),
        AtsPlatform::Lever => FetchRequest::get(format!(
            "https://api.lever.co/v0/postings/{}?mode=json",
            company.slug
        )),
        AtsPlatform::Ashby => FetchRequest::get(format!(
            "https://api.ashbyhq.com/posting-api/job-board/{}",
            company.slug
        )),
        AtsPlatform::Workday => {
            let parts: Vec<&str> = company.slug.split('/').collect();
            let (tenant, shard, site) = match parts.as_slice() {
                [t, sh, si] => (*t, *sh, *si),
                _ => (company.slug.as_str(), "wd5", "External"),
            };
            let url =
                format!("https://{tenant}.{shard}.myworkdayjobs.com/wday/cxs/{tenant}/{site}/jobs");
            let payload = serde_json::json!({
                "appliedFacets": {},
                "limit": 20,
                "offset": 0,
                "searchText": query_text
            });
            FetchRequest {
                url,
                method: HttpMethod::Post,
                content_type: Some("application/json".to_string()),
                body: Some(payload.to_string().into_bytes()),
                ..FetchRequest::default()
            }
        }
        AtsPlatform::SmartRecruiters => FetchRequest::get(format!(
            "https://api.smartrecruiters.com/v1/companies/{}/postings?limit=50",
            company.slug
        )),
        AtsPlatform::Workable => FetchRequest::get(format!(
            "https://apply.workable.com/api/v1/widget/accounts/{}",
            company.slug
        )),
        AtsPlatform::Recruitee => FetchRequest::get(format!(
            "https://{}.recruitee.com/api/offers/",
            company.slug
        )),
        AtsPlatform::Personio => {
            FetchRequest::get(format!("https://{}.jobs.personio.de/xml", company.slug))
        }
        AtsPlatform::Teamtailor => FetchRequest::get(format!(
            "{}/jobs.rss",
            company.board_url.trim_end_matches('/')
        )),
        AtsPlatform::Breezy => {
            FetchRequest::get(format!("https://{}.breezy.hr/json", company.slug))
        }
    };
    req.max_bytes = 16 * 1024 * 1024;
    req
}

/// Dispatches response body parsing to the matching ATS parser.
pub fn parse_ats_response(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    match company.ats {
        AtsPlatform::Greenhouse => parsers_a::parse_greenhouse(company, body),
        AtsPlatform::Lever => parsers_a::parse_lever(company, body),
        AtsPlatform::Ashby => parsers_a::parse_ashby(company, body),
        AtsPlatform::Workday => parsers_a::parse_workday(company, body),
        AtsPlatform::SmartRecruiters => parsers_a::parse_smartrecruiters(company, body),
        AtsPlatform::Workable => parsers_b::parse_workable(company, body),
        AtsPlatform::Recruitee => parsers_b::parse_recruitee(company, body),
        AtsPlatform::Personio => parsers_b::parse_personio_xml(company, body),
        AtsPlatform::Teamtailor => parsers_b::parse_teamtailor_rss(company, body),
        AtsPlatform::Breezy => parsers_b::parse_breezy(company, body),
    }
}

/// Runs Tier 1 ATS fan-out with bounded concurrency and per-company diagnostics.
pub async fn fetch_ats_jobs(
    fetcher: Arc<dyn Fetcher>,
    query: &JobQuery,
) -> (Vec<JobRecord>, Vec<SourceDiagnostic>) {
    let targets = select_targets(query);
    let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_ATS));
    let q_text = query.query.clone();

    let mut set = JoinSet::new();
    for company in targets {
        let fetcher = Arc::clone(&fetcher);
        let sem = Arc::clone(&sem);
        let q_text = q_text.clone();
        set.spawn(async move {
            let source_name = format!("{}:{}", company.ats.as_str(), company.slug);
            let _permit = sem.acquire_owned().await;
            let mut req = build_ats_request(&company, &q_text);
            req.allow_fallbacks = false;
            req.solve_challenges = false;
            req.timeout_ms = ATS_LEG_TIMEOUT_MS;

            match tokio::time::timeout(
                Duration::from_millis(ATS_LEG_TIMEOUT_MS),
                fetcher.fetch(req),
            )
            .await
            {
                Ok(Ok(resp)) if resp.status < 400 => {
                    let body = String::from_utf8_lossy(&resp.body);
                    match parse_ats_response(&company, &body) {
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
                                    source: source_name,
                                    tier: JobTier::Ats,
                                    count,
                                    warning: None,
                                },
                            )
                        }
                        Err(e) => (
                            Vec::new(),
                            SourceDiagnostic {
                                source: source_name,
                                tier: JobTier::Ats,
                                count: 0,
                                warning: Some(e.to_string()),
                            },
                        ),
                    }
                }
                Ok(Ok(resp)) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: source_name,
                        tier: JobTier::Ats,
                        count: 0,
                        warning: Some(format!("HTTP {}", resp.status)),
                    },
                ),
                Ok(Err(e)) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: source_name,
                        tier: JobTier::Ats,
                        count: 0,
                        warning: Some(e.to_string()),
                    },
                ),
                Err(_) => (
                    Vec::new(),
                    SourceDiagnostic {
                        source: source_name,
                        tier: JobTier::Ats,
                        count: 0,
                        warning: Some(format!("timed out after {ATS_LEG_TIMEOUT_MS}ms")),
                    },
                ),
            }
        });
    }

    let mut jobs = Vec::new();
    let mut diagnostics = Vec::new();
    let deadline = tokio::time::Instant::now() + ATS_TIER_DEADLINE;
    loop {
        match tokio::time::timeout_at(deadline, set.join_next()).await {
            Ok(Some(Ok((batch, diag)))) => {
                jobs.extend(batch);
                diagnostics.push(diag);
            }
            Ok(Some(Err(e))) => diagnostics.push(SourceDiagnostic {
                source: "ats".to_string(),
                tier: JobTier::Ats,
                count: 0,
                warning: Some(e.to_string()),
            }),
            Ok(None) => break,
            Err(_) => {
                set.abort_all();
                diagnostics.push(SourceDiagnostic {
                    source: "ats".to_string(),
                    tier: JobTier::Ats,
                    count: 0,
                    warning: Some(format!(
                        "tier deadline reached ({}ms); returning partial results",
                        ATS_TIER_DEADLINE.as_millis()
                    )),
                });
                break;
            }
        }
    }
    (jobs, diagnostics)
}

/// Dispatches response parsing across all dedicated Freehire ATS parser shards.
#[must_use]
pub fn dispatch_freehire_dedicated(name: &str, body: &str, base: &str) -> Option<Vec<JobRecord>> {
    parsers_fh_a_e::dispatch_fh_a_e(name, body, base)
        .or_else(|| parsers_fh_f_m::dispatch_fh_f_m(name, body, base))
        .or_else(|| parsers_fh_n_s::dispatch_fh_n_s(name, body, base))
        .or_else(|| parsers_fh_t_z::dispatch_fh_t_z(name, body, base))
}

/// Returns the total count of dedicated Freehire ATS parsers across all 4 shards.
#[must_use]
pub fn dedicated_freehire_count() -> usize {
    parsers_fh_a_e::supported_fh_a_e().len()
        + parsers_fh_f_m::supported_fh_f_m().len()
        + parsers_fh_n_s::supported_fh_n_s().len()
        + parsers_fh_t_z::supported_fh_t_z().len()
}

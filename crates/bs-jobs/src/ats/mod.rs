#![forbid(unsafe_code)]
//! Tier 1 orchestrator for direct public ATS JSON/XML APIs.

pub mod ats_catalog;
pub mod parsers_a;
pub mod parsers_b;
pub mod parsers_cat_a_e;
pub mod parsers_cat_f_m;
pub mod parsers_cat_n_s;
pub mod parsers_cat_t_z;
pub mod tier1_ext;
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
///
/// When `query.country` specifies a country other than `"GLOBAL"`, only boards
/// matching that country or `"GLOBAL"` are returned; no silent fallback to
/// unrelated countries is performed if none match.
#[must_use]
pub fn select_targets(query: &JobQuery) -> Vec<AtsCompany> {
    if !query.companies.is_empty() {
        return query
            .companies
            .iter()
            .filter_map(|c| detect_ats_target(c))
            .collect();
    }

    select_targets_from(ats_companies(), query)
}

fn select_targets_from(companies: &[AtsCompany], query: &JobQuery) -> Vec<AtsCompany> {
    if query.limit == 0 {
        return Vec::new();
    }
    let limit = query.max_ats_boards.max(1);
    let want_country = query
        .country
        .as_deref()
        .map(|c| c.trim().to_ascii_uppercase());

    companies
        .iter()
        .filter(|c| match &want_country {
            None => true,
            Some(wc) if wc.is_empty() || wc == "GLOBAL" => true,
            Some(wc) => {
                c.country.eq_ignore_ascii_case(wc) || c.country.eq_ignore_ascii_case("GLOBAL")
            }
        })
        .take(limit)
        .cloned()
        .collect()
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
    if targets.is_empty()
        && let Some(country) = query
            .country
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
    {
        return (
            Vec::new(),
            vec![SourceDiagnostic {
                source: "ats".to_string(),
                tier: JobTier::Ats,
                count: 0,
                warning: Some(format!("no ATS boards matched country '{country}'")),
            }],
        );
    }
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

/// Dispatches response parsing across all dedicated catalog ATS parser shards.
#[must_use]
pub fn dispatch_catalog_dedicated(name: &str, body: &str, base: &str) -> Option<Vec<JobRecord>> {
    parsers_cat_a_e::dispatch_cat_a_e(name, body, base)
        .or_else(|| parsers_cat_f_m::dispatch_cat_f_m(name, body, base))
        .or_else(|| parsers_cat_n_s::dispatch_cat_n_s(name, body, base))
        .or_else(|| parsers_cat_t_z::dispatch_cat_t_z(name, body, base))
}

/// Returns the total count of dedicated catalog ATS parsers across all 4 shards.
#[must_use]
pub fn dedicated_catalog_count() -> usize {
    parsers_cat_a_e::supported_cat_a_e().len()
        + parsers_cat_f_m::supported_cat_f_m().len()
        + parsers_cat_n_s::supported_cat_n_s().len()
        + parsers_cat_t_z::supported_cat_t_z().len()
}

#[cfg(test)]
mod country_filter_tests {
    use super::*;

    fn sample_company(name: &str, country: &str) -> AtsCompany {
        AtsCompany {
            name: name.to_string(),
            ats: AtsPlatform::Greenhouse,
            slug: name.to_ascii_lowercase(),
            board_url: format!("https://boards.greenhouse.io/{}", name.to_ascii_lowercase()),
            country: country.to_string(),
        }
    }

    #[test]
    fn select_targets_does_not_silently_fallback_on_unmatched_country() {
        let companies = vec![sample_company("Alpha", "US"), sample_company("Beta", "DE")];
        let mut q = JobQuery::new("rust");
        q.country = Some("ZZ".to_string());
        q.max_ats_boards = 10;

        let selected = select_targets_from(&companies, &q);
        assert!(
            selected.is_empty(),
            "expected no boards for unmatched country ZZ, got {selected:?}"
        );
    }

    #[test]
    fn select_targets_matches_requested_country_and_global() {
        let companies = vec![
            sample_company("Alpha", "US"),
            sample_company("Beta", "DE"),
            sample_company("Gamma", "Global"),
        ];
        let mut q = JobQuery::new("rust");
        q.country = Some("de".to_string());
        q.max_ats_boards = 10;

        let selected = select_targets_from(&companies, &q);
        let names: Vec<&str> = selected.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["Beta", "Gamma"]);
    }

    #[test]
    fn select_targets_returns_empty_when_limit_is_zero() {
        let companies = vec![sample_company("Alpha", "US")];
        let mut q = JobQuery::new("rust");
        q.limit = 0;
        q.max_ats_boards = 10;

        let selected = select_targets_from(&companies, &q);
        assert!(selected.is_empty());
    }
}

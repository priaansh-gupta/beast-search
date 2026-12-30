#![forbid(unsafe_code)]
//! Three-tier zero-API-key job search engine for Beast Search.
//!
//! Combines:
//! 1. **Tier 1 (`ats`)** — Direct public ATS JSON/XML APIs across 10 platforms
//!    (Greenhouse, Lever, Ashby, Workday CXS, SmartRecruiters, Workable, Recruitee,
//!    Personio, Teamtailor, Breezy) plus an embedded registry of 120+ global employers
//!    and automatic ATS detection from company names or careers URLs.
//! 2. **Tier 2 (`feeds`)** — Eight free zero-key remote/tech job feeds (RemoteOK,
//!    Remotive, Arbeitnow, Jobicy, Himalayas, WeWorkRemotely RSS, HN "Who's Hiring",
//!    LinkedIn guest).
//! 3. **Tier 3 (`dorks`)** — Declarative registry of 100+ country/regional job boards
//!    (Global, India, UK/Europe, APAC, Americas, MENA, Africa, with LinkedIn dual-listed)
//!    routed via `bs_search::MetaSearchEngine` / [`SearchProvider`] with URL
//!    canonicalization and RRF deduplication.

pub mod ats;
pub mod boards_loader;
pub mod csv_export;
pub mod dorks;
pub mod facets;
pub mod feeds;
pub mod intel;
pub mod jsonld;
pub mod match_score;
pub mod normalize;
pub mod rank;
pub mod registry;
pub mod simplify;
pub mod types;
pub mod xml_safe;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::{Fetcher, SearchProvider};
use bs_search::MetaSearchEngine;

pub use ats::tier1_ext::{
    MAX_WORKABLE_XML_BYTES, MAX_WORKABLE_XML_ITEMS, Tier1ExtKind, build_bamboohr_url,
    build_join_url, build_pinpoint_url, build_tier1_ext_url, build_workable_xml_url,
    parse_bamboohr_careers, parse_join_careers, parse_pinpoint_jobs, parse_tier1_ext,
    parse_workable_xml,
};
pub use boards_loader::{
    MAX_BOARDS_COUNT, MAX_BOARDS_CSV_BYTES, RuntimeBoardEntry, load_boards_csv_file,
    parse_boards_csv, parse_crawler_boards_json, prune_gone_boards,
};
pub use csv_export::{
    CSV_HEADERS, NormalizedJobRow, escape_csv_field, jobs_to_csv, normalize_for_export,
};
pub use dorks::{DorkPlan, hit_to_job_record, plan_dorks};
pub use facets::{
    FacetClassification, JobAnalytics, SalaryStats, analyze_jobs, classify_category,
    classify_employment_type, classify_facets, classify_seniority, classify_work_mode,
    enrich_job_facets, extract_skills,
};
pub use feeds::regional::{
    REGIONAL_ZERO_KEY_FEEDS, RegionalFeedDescriptor, RemoteInTechCompany,
    build_arbeitsagentur_search_url, build_jobtech_search_url, filter_regional_feeds,
    parse_remoteintech_companies, regional_feeds,
};
pub use intel::{
    AuthenticityFlag, CvMatchResult, JobAuthenticity, JobSnapshotDiff, STALE_POSTING_SECS,
    classify_job_authenticity, diff_job_snapshots, repost_key, score_cv_match,
};
pub use jsonld::extract_jsonld_jobs;
pub use match_score::{MatchScoreReport, score_resume_for_job, score_resume_jd};
pub use normalize::{
    NormalizedJobDescription, ParsedSalary, canonicalize_url, dedup_key, detect_remote,
    infer_country, normalize_job_description, parse_salary, strip_html_snippet,
};
pub use rank::{RRF_K, dedup_and_rank, passes_filters, score_job, sort_jobs};
pub use registry::{
    ats_companies, detect_ats_target, detect_from_url, filter_job_boards, job_boards,
};
pub use simplify::{SimplifyListing, parse_simplify_feed};
pub use types::{
    AtsCompany, AtsPlatform, JobBoardEntry, JobError, JobQuery, JobRecord, JobResult,
    JobSearchResponse, JobSort, JobTier, SourceDiagnostic, TierMask,
};
pub use xml_safe::{
    MAX_XML_BYTES, MAX_XML_DEPTH, MAX_XML_ITEMS, parse_xml_items, parse_xml_items_any,
};

/// Unified facade for `bs-cli` and `bs-mcp` to dispatch 3-tier job searches.
#[derive(Clone)]
pub struct JobService {
    fetcher: Arc<dyn Fetcher>,
    search_provider: Arc<dyn SearchProvider>,
}

impl JobService {
    /// Creates a [`JobService`] backed by an SSRF-safe [`Fetcher`] and default
    /// [`MetaSearchEngine`] for Tier 3 board dorks.
    #[must_use]
    pub fn new(fetcher: Arc<dyn Fetcher>) -> Self {
        let search_provider: Arc<dyn SearchProvider> =
            Arc::new(MetaSearchEngine::new(Arc::clone(&fetcher)));
        Self {
            fetcher,
            search_provider,
        }
    }

    /// Creates a [`JobService`] with an explicit [`SearchProvider`] (useful for
    /// custom meta-search configs or deterministic testing).
    #[must_use]
    pub fn with_search_provider(
        fetcher: Arc<dyn Fetcher>,
        search_provider: Arc<dyn SearchProvider>,
    ) -> Self {
        Self {
            fetcher,
            search_provider,
        }
    }

    /// Executes a 3-tier job search, returning deduplicated, ranked listings and
    /// per-source diagnostics/warnings.
    pub async fn search(&self, query: JobQuery) -> JobResult<JobSearchResponse> {
        let trimmed = query.query.trim();
        if trimmed.is_empty() && query.companies.is_empty() {
            return Err(JobError::InvalidQuery(
                "query must not be empty when no company is specified".to_string(),
            ));
        }
        if query.limit == 0 {
            return Ok(JobSearchResponse {
                query: trimmed.to_string(),
                jobs: Vec::new(),
                total_raw: 0,
                diagnostics: Vec::new(),
                warnings: Vec::new(),
                elapsed_ms: 0,
            });
        }

        let started = Instant::now();
        let mut raw_lists: Vec<Vec<JobRecord>> = Vec::new();
        let mut diagnostics: Vec<SourceDiagnostic> = Vec::new();

        let (ats_res, feed_res, dork_res) = tokio::join!(
            async {
                if query.tiers.ats {
                    ats::fetch_ats_jobs(Arc::clone(&self.fetcher), &query).await
                } else {
                    (Vec::new(), Vec::new())
                }
            },
            async {
                if query.tiers.feeds {
                    feeds::fetch_feed_jobs(Arc::clone(&self.fetcher), &query).await
                } else {
                    (Vec::new(), Vec::new())
                }
            },
            async {
                if query.tiers.dorks && !trimmed.is_empty() {
                    dorks::fetch_dork_jobs(Arc::clone(&self.search_provider), &query).await
                } else {
                    (Vec::new(), Vec::new())
                }
            }
        );

        let total_raw = ats_res.0.len() + feed_res.0.len() + dork_res.0.len();
        raw_lists.push(ats_res.0);
        raw_lists.push(feed_res.0);
        raw_lists.push(dork_res.0);

        diagnostics.extend(ats_res.1);
        diagnostics.extend(feed_res.1);
        diagnostics.extend(dork_res.1);

        let warnings: Vec<String> = diagnostics
            .iter()
            .filter_map(|d| d.warning.as_ref().map(|w| format!("{}: {w}", d.source)))
            .collect();

        let jobs = dedup_and_rank(raw_lists, &query);
        let elapsed_ms = started.elapsed().as_millis() as u64;

        Ok(JobSearchResponse {
            query: trimmed.to_string(),
            jobs,
            total_raw,
            diagnostics,
            warnings,
            elapsed_ms,
        })
    }

    /// Convenience helper for Tier 1 direct company ATS lookups.
    pub async fn search_company(
        &self,
        company_or_url: &str,
        role_query: &str,
        limit: usize,
    ) -> JobResult<JobSearchResponse> {
        let mut q = JobQuery::new(role_query);
        q.companies = vec![company_or_url.to_string()];
        q.tiers = TierMask::ats_only();
        q.limit = limit;
        self.search(q).await
    }

    /// Formats a [`JobSearchResponse`] into concise plain text for CLI output.
    #[must_use]
    pub fn format_plain(response: &JobSearchResponse) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "Jobs for \"{}\" — {} results (from {} raw, {} ms)\n",
            response.query,
            response.jobs.len(),
            response.total_raw,
            response.elapsed_ms
        ));
        for (idx, job) in response.jobs.iter().enumerate() {
            let remote_tag = if job.remote { " [Remote]" } else { "" };
            let salary_tag = match (job.salary_min, job.salary_max, &job.currency) {
                (Some(lo), Some(hi), Some(cur)) if lo != hi => format!(" | {cur} {lo}-{hi}"),
                (Some(lo), _, Some(cur)) => format!(" | {cur} {lo}"),
                _ => String::new(),
            };
            out.push_str(&format!(
                "{}. {} — {} ({}){remote_tag}{salary_tag} [{}]\n   {}\n",
                idx + 1,
                job.title,
                job.company,
                if job.location.is_empty() {
                    &job.country
                } else {
                    &job.location
                },
                job.source,
                job.apply_url
            ));
        }
        if !response.warnings.is_empty() {
            out.push_str("Warnings:\n");
            for w in &response.warnings {
                out.push_str(&format!("  - {w}\n"));
            }
        }
        out
    }
}

#[cfg(test)]
mod limit_zero_tests {
    use super::*;

    #[test]
    fn dedup_and_rank_honors_limit_zero() {
        let mut q = JobQuery::new("rust");
        q.limit = 0;
        let sample = vec![vec![JobRecord {
            title: "Rust Engineer".to_string(),
            company: "Acme".to_string(),
            location: "Remote".to_string(),
            country: "US".to_string(),
            remote: true,
            salary_min: None,
            salary_max: None,
            currency: None,
            posted: None,
            apply_url: "https://acme.example/jobs/1".to_string(),
            source: "greenhouse".to_string(),
            tier: JobTier::Ats,
            score: 1.0,
            snippet: None,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        }]];
        let out = dedup_and_rank(sample, &q);
        assert!(out.is_empty());
    }
}

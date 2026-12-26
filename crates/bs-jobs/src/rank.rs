#![forbid(unsafe_code)]
//! Relevance scoring, RRF fusion, deduplication, filtering, and sorting.

use std::collections::HashMap;

use crate::normalize::{canonicalize_url, contains_token_word_boundary, dedup_key};
use crate::types::{JobQuery, JobRecord, JobSort, JobTier};

/// Default Reciprocal Rank Fusion smoothing constant.
pub const RRF_K: f64 = 60.0;

/// Computes a deterministic relevance score for a single job record against `query`.
#[must_use]
pub fn score_job(job: &JobRecord, query: &JobQuery) -> f64 {
    let q_lower = query.query.trim().to_lowercase();
    let title_lower = job.title.to_lowercase();
    let company_lower = job.company.to_lowercase();
    let snippet_lower = job.snippet.as_deref().unwrap_or("").to_lowercase();

    let mut score = 0.0_f64;

    if !q_lower.is_empty() && contains_token_word_boundary(&title_lower, &q_lower) {
        score += 4.0;
    }

    for token in q_lower
        .split_whitespace()
        .filter(|t| t.chars().count() >= 2)
    {
        if contains_token_word_boundary(&title_lower, token) {
            score += 2.0;
        } else if contains_token_word_boundary(&company_lower, token) {
            score += 1.0;
        } else if contains_token_word_boundary(&snippet_lower, token) {
            score += 0.6;
        }
    }

    // Prefer direct authoritative ATS listings over third-party feeds and search dorks.
    score += match job.tier {
        JobTier::Ats => 1.5,
        JobTier::Feed => 1.0,
        JobTier::Dork => 0.7,
    };

    if job.salary_min.is_some() || job.salary_max.is_some() {
        score += 0.4;
    }
    if job.posted.is_some() {
        score += 0.2;
    }
    if let Some(ref want_country) = query.country {
        let wc = want_country.trim().to_ascii_uppercase();
        if job.country.eq_ignore_ascii_case(&wc) {
            score += 1.2;
        }
    }
    if query.remote_only && job.remote {
        score += 0.8;
    }

    score
}

/// Filters a record according to `query` constraints (`remote_only`, `salary_min`, `country`).
#[must_use]
pub fn passes_filters(job: &JobRecord, query: &JobQuery) -> bool {
    if query.remote_only && !job.remote {
        return false;
    }
    if let Some(min_req) = query.salary_min {
        let high = job.salary_max.or(job.salary_min);
        if let Some(val) = high {
            if val < min_req {
                return false;
            }
        } else {
            return false;
        }
    }
    if let Some(ref want_country) = query.country {
        let wc = want_country.trim().to_ascii_uppercase();
        if !wc.is_empty()
            && wc != "GLOBAL"
            && !job.country.eq_ignore_ascii_case(&wc)
            && !(job.remote && job.country.eq_ignore_ascii_case("GLOBAL"))
        {
            return false;
        }
    }
    true
}

/// Merges duplicate records (by canonical URL or `company|title` key), fusing RRF scores
/// and preferring richer metadata (Tier 1 ATS > Feed > Dork, salary present, posted present).
#[must_use]
pub fn dedup_and_rank(raw_lists: Vec<Vec<JobRecord>>, query: &JobQuery) -> Vec<JobRecord> {
    let mut by_key: HashMap<String, JobRecord> = HashMap::new();
    let mut url_to_key: HashMap<String, String> = HashMap::new();

    for list in raw_lists {
        for (rank_idx, mut job) in list.into_iter().enumerate() {
            if !passes_filters(&job, query) {
                continue;
            }
            let rrf_boost = 1.0 / (RRF_K + (rank_idx as f64) + 1.0);
            let rel = score_job(&job, query);
            job.score = rel + rrf_boost * 100.0;
            job.apply_url = canonicalize_url(&job.apply_url);

            let ct_key = dedup_key(&job.company, &job.title);
            let url_key = job.apply_url.to_ascii_lowercase();

            let existing_key = url_to_key
                .get(&url_key)
                .cloned()
                .or_else(|| by_key.contains_key(&ct_key).then(|| ct_key.clone()));

            if let Some(ek) = existing_key {
                if let Some(existing) = by_key.get_mut(&ek) {
                    existing.score += rrf_boost * 60.0;
                    merge_metadata(existing, job);
                }
            } else {
                url_to_key.insert(url_key, ct_key.clone());
                by_key.insert(ct_key, job);
            }
        }
    }

    let mut out: Vec<JobRecord> = by_key.into_values().collect();
    sort_jobs(&mut out, query.sort);
    out.truncate(query.limit.max(1));
    out
}

fn merge_metadata(dst: &mut JobRecord, src: JobRecord) {
    // Prefer ATS over Feed over Dork for apply_url and source.
    if tier_rank(src.tier) > tier_rank(dst.tier) {
        dst.apply_url = src.apply_url;
        dst.source = src.source;
        dst.tier = src.tier;
    }
    if dst.salary_min.is_none() && src.salary_min.is_some() {
        dst.salary_min = src.salary_min;
        dst.salary_max = src.salary_max;
        dst.currency = src.currency;
    }
    if dst.posted.is_none() && src.posted.is_some() {
        dst.posted = src.posted;
    }
    if dst.snippet.is_none() && src.snippet.is_some() {
        dst.snippet = src.snippet;
    }
    if !dst.remote && src.remote {
        dst.remote = true;
    }
    if dst.location.trim().is_empty() && !src.location.trim().is_empty() {
        dst.location = src.location;
    }
    if dst.country.eq_ignore_ascii_case("GLOBAL") && !src.country.eq_ignore_ascii_case("GLOBAL") {
        dst.country = src.country;
    }
}

const fn tier_rank(tier: JobTier) -> u8 {
    match tier {
        JobTier::Ats => 3,
        JobTier::Feed => 2,
        JobTier::Dork => 1,
    }
}

/// Sorts job records in place according to `sort`.
pub fn sort_jobs(jobs: &mut [JobRecord], sort: JobSort) {
    match sort {
        JobSort::Relevance => jobs.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.posted.cmp(&a.posted))
                .then_with(|| a.title.cmp(&b.title))
        }),
        JobSort::Date => jobs.sort_by(|a, b| {
            b.posted.cmp(&a.posted).then_with(|| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        }),
        JobSort::Salary => jobs.sort_by(|a, b| {
            let sa = a.salary_max.or(a.salary_min).unwrap_or(0);
            let sb = b.salary_max.or(b.salary_min).unwrap_or(0);
            sb.cmp(&sa).then_with(|| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        }),
    }
}

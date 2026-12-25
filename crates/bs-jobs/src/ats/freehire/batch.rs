#![forbid(unsafe_code)]
//! Batch execution types, deduplication, and source filtering helpers for
//! `freehire` public job sources. Licensed under `AGPL-3.0-only` as part of
//! Beast Search.

use std::collections::{BTreeMap, HashSet};

use crate::normalize::{canonicalize_url, dedup_key};
use crate::types::JobRecord;

/// Configuration controlling bounded batch execution across freehire sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreehireBatchConfig {
    /// Maximum number of sources to fetch concurrently.
    pub max_concurrency: usize,
    /// Delay between source batches in milliseconds.
    pub delay_ms: u64,
    /// Maximum number of job records kept per source.
    pub limit_per_source: usize,
    /// Maximum total number of job records kept across the batch.
    pub max_total_jobs: usize,
    /// Maximum number of sources to attempt in a single batch run.
    pub max_sources: usize,
}

impl Default for FreehireBatchConfig {
    fn default() -> Self {
        Self {
            max_concurrency: 4,
            delay_ms: 250,
            limit_per_source: 50,
            max_total_jobs: 500,
            max_sources: 25,
        }
    }
}

/// Outcome record for a single freehire source attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreehireSourceOutcome {
    /// Source identifier from the catalog.
    pub source: String,
    /// Declared payload format (e.g. `"json"`, `"rss"`, `"xml"`).
    pub format: String,
    /// Resolved endpoint URL attempted.
    pub url: String,
    /// Whether the source fetch and parse succeeded.
    pub ok: bool,
    /// Number of jobs extracted from this source.
    pub job_count: usize,
    /// Error message when `ok` is `false`.
    pub error: Option<String>,
}

/// Aggregated result of executing a batch of freehire sources.
#[derive(Debug, Clone, PartialEq)]
pub struct FreehireBatchReport {
    /// Total number of sources attempted.
    pub sources_attempted: usize,
    /// Number of sources that succeeded.
    pub sources_succeeded: usize,
    /// Deduplicated job records collected across sources.
    pub jobs: Vec<JobRecord>,
    /// Per-source execution outcomes.
    pub outcomes: Vec<FreehireSourceOutcome>,
}

/// Deduplicates jobs by canonical URL or normalized lowercased `company + title`.
///
/// Preserves the first occurrence of each distinct job.
#[must_use]
pub fn deduplicate_jobs(jobs: Vec<JobRecord>) -> Vec<JobRecord> {
    let mut seen_urls: HashSet<String> = HashSet::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(jobs.len());

    for job in jobs {
        let url_key = canonicalize_url(&job.apply_url);
        let ct_key = dedup_key(&job.company, &job.title);

        let url_dup = !url_key.is_empty() && seen_urls.contains(&url_key);
        let ct_dup = ct_key != "|" && seen_keys.contains(&ct_key);
        if url_dup || ct_dup {
            continue;
        }

        if !url_key.is_empty() {
            seen_urls.insert(url_key);
        }
        if ct_key != "|" {
            seen_keys.insert(ct_key);
        }
        out.push(job);
    }

    out
}

/// Filters catalog source tuples by format (case-insensitive).
#[must_use]
pub fn filter_sources_by_format<'a>(
    sources: &'a [(&'a str, &'a str, &'a str, &'a str, &'a str)],
    format: &str,
) -> Vec<&'a (&'a str, &'a str, &'a str, &'a str, &'a str)> {
    let needle = format.trim();
    sources
        .iter()
        .filter(|entry| entry.1.trim().eq_ignore_ascii_case(needle))
        .collect()
}

/// Counts catalog sources grouped by normalized lowercase format name.
#[must_use]
pub fn format_breakdown(sources: &[(&str, &str, &str, &str, &str)]) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in sources {
        let key = entry.1.trim().to_ascii_lowercase();
        *counts.entry(key).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::JobTier;

    fn sample_job(company: &str, title: &str, apply_url: &str, source: &str) -> JobRecord {
        JobRecord {
            title: title.to_string(),
            company: company.to_string(),
            location: "Remote".to_string(),
            salary_min: None,
            salary_max: None,
            currency: None,
            remote: true,
            posted: None,
            apply_url: apply_url.to_string(),
            source: source.to_string(),
            country: "GLOBAL".to_string(),
            snippet: None,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: Some("remote".to_string()),
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        }
    }

    #[test]
    fn batch_config_default_values() {
        let cfg = FreehireBatchConfig::default();
        assert_eq!(cfg.max_concurrency, 4);
        assert_eq!(cfg.delay_ms, 250);
        assert_eq!(cfg.limit_per_source, 50);
        assert_eq!(cfg.max_total_jobs, 500);
        assert_eq!(cfg.max_sources, 25);
    }

    #[test]
    fn deduplicate_jobs_by_canonical_url_and_company_title() {
        let jobs = vec![
            sample_job(
                "Acme Corp",
                "Backend Engineer",
                "https://example.com/jobs/1?utm_source=feed",
                "src-a",
            ),
            // Duplicate by canonical URL (tracking param stripped, trailing slash)
            sample_job(
                "Acme Corporation",
                "Senior Backend Engineer",
                "https://example.com/jobs/1/",
                "src-b",
            ),
            // Duplicate by lowercased company + title
            sample_job(
                "acme corp",
                "backend engineer",
                "https://other.example.com/jobs/99",
                "src-c",
            ),
            // Distinct job
            sample_job(
                "Beta Labs",
                "Frontend Engineer",
                "https://example.com/jobs/2",
                "src-d",
            ),
        ];

        let deduped = deduplicate_jobs(jobs);
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].source, "src-a");
        assert_eq!(deduped[1].source, "src-d");
    }

    #[test]
    fn filter_sources_by_format_is_case_insensitive() {
        let sources = [
            (
                "alpha",
                "json",
                "GET",
                "https://a.example/jobs.json",
                "note a",
            ),
            ("beta", "RSS", "GET", "https://b.example/feed.xml", "note b"),
            ("gamma", "Json", "GET", "https://g.example/api", "note g"),
            (
                "delta",
                "xml",
                "GET",
                "https://d.example/jobs.xml",
                "note d",
            ),
        ];

        let json_sources = filter_sources_by_format(&sources, "JSON");
        assert_eq!(json_sources.len(), 2);
        assert_eq!(json_sources[0].0, "alpha");
        assert_eq!(json_sources[1].0, "gamma");

        let rss_sources = filter_sources_by_format(&sources, " rss ");
        assert_eq!(rss_sources.len(), 1);
        assert_eq!(rss_sources[0].0, "beta");

        assert!(filter_sources_by_format(&sources, "csv").is_empty());
    }

    #[test]
    fn format_breakdown_counts_normalized_formats() {
        let sources = [
            ("alpha", "json", "GET", "https://a.example/jobs.json", ""),
            ("beta", "RSS", "GET", "https://b.example/feed.xml", ""),
            ("gamma", "Json", "GET", "https://g.example/api", ""),
            ("delta", "xml", "GET", "https://d.example/jobs.xml", ""),
            ("epsilon", " rss ", "GET", "https://e.example/rss", ""),
        ];

        let breakdown = format_breakdown(&sources);
        assert_eq!(breakdown.get("json"), Some(&2));
        assert_eq!(breakdown.get("rss"), Some(&2));
        assert_eq!(breakdown.get("xml"), Some(&1));
        assert_eq!(breakdown.len(), 3);
    }
}

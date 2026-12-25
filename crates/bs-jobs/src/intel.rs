#![forbid(unsafe_code)]
//! Zero-LLM job intelligence helpers: CV-to-JD BM25 fit scoring,
//! ghost-job & fake-remote authenticity classification, and snapshot deltas.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::normalize::dedup_key;
use crate::types::JobRecord;

/// Threshold above which a posting is flagged as stale (30 days in seconds).
pub const STALE_POSTING_SECS: u64 = 30 * 86_400;

/// Result of zero-LLM BM25 matching between a CV and a job posting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CvMatchResult {
    /// Normalized fit score in `0..=100`.
    pub score: u8,
    /// Unbounded raw BM25 score before normalization.
    pub raw_bm25: f64,
    /// Deduplicated, sorted terms shared between CV and JD/title.
    pub matched_terms: Vec<String>,
    /// Deduplicated, sorted JD/title skill terms absent from the CV.
    pub missing_skill_terms: Vec<String>,
}

/// Risk flag assigned by [`classify_job_authenticity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthenticityFlag {
    /// Titled or tagged remote, but JD body specifies hybrid/onsite/in-office attendance.
    FakeRemote,
    /// Posting date is older than 30 days.
    StalePosting,
    /// Normalized company+title key already appeared in the seen repost set.
    DuplicateRepost,
}

/// Authenticity classification result for a job posting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobAuthenticity {
    /// `true` when at least one risk flag was triggered.
    pub is_suspicious: bool,
    /// Aggregate risk score in `0..=100`.
    pub risk_score: u8,
    /// Specific authenticity flags detected.
    pub flags: Vec<AuthenticityFlag>,
    /// Human-readable explanations corresponding to `flags`.
    pub reasons: Vec<String>,
}

/// Snapshot delta computed by [`diff_job_snapshots`] for `--since-last`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct JobSnapshotDiff {
    /// Job IDs present in `current` but not in `previous`.
    pub new_ids: Vec<String>,
    /// Job IDs present in `previous` but not in `current`.
    pub removed_ids: Vec<String>,
    /// Job IDs present in both `previous` and `current`.
    pub unchanged_ids: Vec<String>,
}

/// Compute a zero-LLM BM25 fit score (`0..=100`) between `cv_text` and a job's
/// title + description, returning matched terms and missing skill terms.
#[must_use]
pub fn score_cv_match(cv_text: &str, job_title: &str, job_description: &str) -> CvMatchResult {
    let cv_tokens = tokenize_filtered(cv_text);
    let title_tokens = tokenize_filtered(job_title);
    let jd_tokens = tokenize_filtered(job_description);

    if cv_tokens.is_empty() || (title_tokens.is_empty() && jd_tokens.is_empty()) {
        return CvMatchResult {
            score: 0,
            raw_bm25: 0.0,
            matched_terms: Vec::new(),
            missing_skill_terms: Vec::new(),
        };
    }

    let mut cv_tf: HashMap<&str, usize> = HashMap::new();
    for tok in &cv_tokens {
        *cv_tf.entry(tok.as_str()).or_insert(0) += 1;
    }

    let mut jd_weights: HashMap<String, f64> = HashMap::new();
    for tok in &title_tokens {
        *jd_weights.entry(tok.clone()).or_insert(0.0) += 2.0;
    }
    for tok in &jd_tokens {
        *jd_weights.entry(tok.clone()).or_insert(0.0) += 1.0;
    }

    let k1 = 1.2_f64;
    let b = 0.75_f64;
    let avg_dl = 250.0_f64;
    let dl = cv_tokens.len() as f64;

    let mut raw_bm25 = 0.0_f64;
    let mut max_possible = 0.0_f64;
    let mut matched = BTreeSet::new();
    let mut missing = BTreeSet::new();

    for (term, &weight) in &jd_weights {
        let tf_sat = (k1 + 1.0) * (1.0 / (k1 * (1.0 - b + b * (dl / avg_dl)) + 1.0));
        max_possible += weight * tf_sat;

        if let Some(&tf) = cv_tf.get(term.as_str()) {
            let tf_f = tf as f64;
            let bm25_term = (tf_f * (k1 + 1.0)) / (tf_f + k1 * (1.0 - b + b * (dl / avg_dl)));
            raw_bm25 += weight * bm25_term;
            matched.insert(term.clone());
        } else if is_likely_skill_term(term) {
            missing.insert(term.clone());
        }
    }

    let normalized = if max_possible > 0.0 {
        ((raw_bm25 / max_possible) * 100.0)
            .clamp(0.0, 100.0)
            .round() as u8
    } else {
        0
    };

    CvMatchResult {
        score: normalized,
        raw_bm25,
        matched_terms: matched.into_iter().collect(),
        missing_skill_terms: missing.into_iter().collect(),
    }
}

/// Produce a canonical repost deduplication key for a [`JobRecord`].
#[must_use]
pub fn repost_key(job: &JobRecord) -> String {
    dedup_key(&job.company, &job.title)
}

/// Classify a job posting for fake-remote claims, stale `>30d` dates, and duplicate reposts.
#[must_use]
pub fn classify_job_authenticity(
    job: &JobRecord,
    now_epoch_secs: u64,
    seen_repost_keys: &HashSet<String>,
) -> JobAuthenticity {
    let mut flags = Vec::new();
    let mut reasons = Vec::new();
    let mut risk: u16 = 0;

    let title_lower = job.title.to_lowercase();
    let location_lower = job.location.to_lowercase();
    let body_lower = job.snippet.as_deref().unwrap_or("").to_lowercase();

    let claims_remote =
        job.remote || title_lower.contains("remote") || location_lower.contains("remote");
    if claims_remote && let Some(marker) = detect_onsite_or_hybrid_conflict(&body_lower) {
        flags.push(AuthenticityFlag::FakeRemote);
        reasons.push(format!(
            "titled/tagged remote but description mentions '{marker}'"
        ));
        risk += 45;
    }

    if let Some(ref posted) = job.posted
        && let Some(posted_epoch) = parse_posted_epoch_secs(posted)
    {
        let age_secs = now_epoch_secs.saturating_sub(posted_epoch);
        if age_secs > STALE_POSTING_SECS {
            let age_days = age_secs / 86_400;
            flags.push(AuthenticityFlag::StalePosting);
            reasons.push(format!("posting is {age_days} days old (>30d threshold)"));
            risk += 35;
        }
    }

    let key = repost_key(job);
    if !key.is_empty() && seen_repost_keys.contains(&key) {
        flags.push(AuthenticityFlag::DuplicateRepost);
        reasons.push(format!("duplicate repost key '{key}' already seen"));
        risk += 30;
    }

    JobAuthenticity {
        is_suspicious: !flags.is_empty(),
        risk_score: risk.min(100) as u8,
        flags,
        reasons,
    }
}

/// Compute `new`, `removed`, and `unchanged` job IDs between two snapshots.
#[must_use]
pub fn diff_job_snapshots(previous_ids: &[String], current_ids: &[String]) -> JobSnapshotDiff {
    let prev: BTreeSet<&str> = previous_ids.iter().map(String::as_str).collect();
    let curr: BTreeSet<&str> = current_ids.iter().map(String::as_str).collect();

    let new_ids = curr.difference(&prev).map(|s| (*s).to_string()).collect();
    let removed_ids = prev.difference(&curr).map(|s| (*s).to_string()).collect();
    let unchanged_ids = curr.intersection(&prev).map(|s| (*s).to_string()).collect();

    JobSnapshotDiff {
        new_ids,
        removed_ids,
        unchanged_ids,
    }
}

fn detect_onsite_or_hybrid_conflict(body_lower: &str) -> Option<&'static str> {
    if body_lower.is_empty() {
        return None;
    }
    const MARKERS: &[(&str, &[&str])] = &[
        ("hybrid", &["not hybrid", "no hybrid"]),
        ("on-site", &["not on-site", "no on-site"]),
        ("onsite", &["not onsite", "no onsite"]),
        ("in-office", &["not in-office", "no in-office"]),
        ("in office", &["not in office", "no in office"]),
        ("days per week in", &[]),
    ];

    for (marker, negations) in MARKERS {
        if body_lower.contains(marker) && !negations.iter().any(|neg| body_lower.contains(neg)) {
            return Some(marker);
        }
    }
    None
}

/// Parse an ISO-8601 date prefix (`YYYY-MM-DD`) or Unix epoch seconds string.
fn parse_posted_epoch_secs(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(epoch) = trimmed.parse::<u64>() {
        // Reject implausible milliseconds if passed raw; convert > 10^11 from ms to s.
        return Some(if epoch > 100_000_000_000 {
            epoch / 1_000
        } else {
            epoch
        });
    }
    let date_part = trimmed.get(..10)?;
    let mut parts = date_part.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if !(1970..=2100).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    days_from_civil(year, month, day).map(|d| (d as u64).saturating_mul(86_400))
}

/// Howard Hinnant's civil-from-days inverse: days since 1970-01-01.
fn days_from_civil(y: i64, m: u32, d: u32) -> Option<i64> {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_i = i64::from(m);
    let d_i = i64::from(d);
    let doy = (153 * (if m_i > 2 { m_i - 3 } else { m_i + 9 }) + 2) / 5 + d_i - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    (days >= 0).then_some(days)
}

fn tokenize_filtered(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#' && c != '.')
        .map(|s| s.trim_matches('.').to_ascii_lowercase())
        .filter(|tok| tok.len() >= 2 && !is_stopword(tok))
        .collect()
}

fn is_likely_skill_term(term: &str) -> bool {
    const GENERIC_JD_WORDS: &[&str] = &[
        "experience",
        "team",
        "work",
        "working",
        "role",
        "years",
        "strong",
        "ability",
        "skills",
        "building",
        "build",
        "design",
        "systems",
        "software",
        "product",
        "engineering",
        "engineer",
        "senior",
        "staff",
        "junior",
        "looking",
        "help",
        "join",
        "company",
        "remote",
        "benefits",
        "salary",
        "great",
        "high",
        "impact",
        "collaborate",
        "across",
    ];
    !GENERIC_JD_WORDS.contains(&term)
}

fn is_stopword(tok: &str) -> bool {
    const STOPWORDS: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "will", "have",
        "has", "had", "not", "but", "you", "your", "our", "all", "can", "who", "its", "into",
        "over", "more", "than", "also", "been", "about", "what", "when", "where", "which", "their",
        "they", "them", "we", "in", "on", "at", "to", "of", "is", "as", "by", "or", "an", "be",
        "it",
    ];
    STOPWORDS.contains(&tok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::JobTier;

    fn sample_job() -> JobRecord {
        JobRecord {
            title: "Senior Rust Engineer (Remote)".to_string(),
            company: "Acme Labs".to_string(),
            location: "Remote".to_string(),
            salary_min: Some(150_000),
            salary_max: Some(190_000),
            currency: Some("USD".to_string()),
            remote: true,
            posted: Some("2026-12-01".to_string()),
            apply_url: "https://example.com/jobs/1".to_string(),
            source: "greenhouse:acme".to_string(),
            country: "US".to_string(),
            snippet: Some("Build backend services in Rust and Tokio.".to_string()),
            tier: JobTier::Ats,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        }
    }

    #[test]
    fn cv_match_scorer_rewards_overlap_and_lists_missing_skills() {
        let cv = "Experienced Rust engineer working with Tokio, PostgreSQL, Docker, and gRPC.";
        let title = "Senior Rust Backend Engineer";
        let jd = "Looking for Rust, Tokio, Kubernetes, Kafka, and PostgreSQL experience.";

        let res = score_cv_match(cv, title, jd);
        assert!(res.score > 40, "expected solid score, got {}", res.score);
        assert!(res.matched_terms.contains(&"rust".to_string()));
        assert!(res.matched_terms.contains(&"tokio".to_string()));
        assert!(res.missing_skill_terms.contains(&"kubernetes".to_string()));
        assert!(res.missing_skill_terms.contains(&"kafka".to_string()));
    }

    #[test]
    fn authenticity_flags_fake_remote_stale_and_duplicate_reposts() {
        let mut job = sample_job();
        job.snippet = Some("This is a hybrid role with 3 days in office.".to_string());
        job.posted = Some("2026-10-01".to_string());

        let mut seen = HashSet::new();
        seen.insert(repost_key(&job));

        // 2026-12-20 in epoch seconds
        let now = days_from_civil(2026, 12, 20).unwrap() as u64 * 86_400;
        let auth = classify_job_authenticity(&job, now, &seen);

        assert!(auth.is_suspicious);
        assert!(auth.flags.contains(&AuthenticityFlag::FakeRemote));
        assert!(auth.flags.contains(&AuthenticityFlag::StalePosting));
        assert!(auth.flags.contains(&AuthenticityFlag::DuplicateRepost));
        assert_eq!(auth.risk_score, 100);
    }

    #[test]
    fn authenticity_accepts_clean_recent_remote_posting() {
        let job = sample_job();
        let now = days_from_civil(2026, 12, 10).unwrap() as u64 * 86_400;
        let auth = classify_job_authenticity(&job, now, &HashSet::new());

        assert!(!auth.is_suspicious);
        assert!(auth.flags.is_empty());
        assert_eq!(auth.risk_score, 0);
    }

    #[test]
    fn diff_job_snapshots_partitions_new_removed_and_unchanged() {
        let prev = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let curr = vec!["b".to_string(), "c".to_string(), "d".to_string()];

        let diff = diff_job_snapshots(&prev, &curr);
        assert_eq!(diff.new_ids, vec!["d"]);
        assert_eq!(diff.removed_ids, vec!["a"]);
        assert_eq!(diff.unchanged_ids, vec!["b", "c"]);
    }
}

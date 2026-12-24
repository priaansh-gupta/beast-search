#![forbid(unsafe_code)]
//! Zero-LLM JD/resume keyword match scorer returning compact score and
//! matched/missing skills JSON.
//!
//! Complements [`crate::intel::score_cv_match`] (BM25 term scoring) with a
//! deterministic, skill-centric overlap score suitable for compact JSON output.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::facets::extract_skills;
use crate::types::JobRecord;

/// Compact result of scoring a resume against a job description.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchScoreReport {
    /// Percentage score in `0..=100` (rounded).
    pub score: u8,
    /// Skills required/mentioned in the JD that are present in the resume.
    pub matched_skills: Vec<String>,
    /// Skills required/mentioned in the JD that are absent from the resume.
    pub missing_skills: Vec<String>,
    /// Total distinct JD skills evaluated.
    pub total_jd_skills: usize,
    /// Extra skills present in the resume not listed in the JD.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_resume_skills: Vec<String>,
}

impl MatchScoreReport {
    /// Serializes the report as compact JSON (single line, no pretty indentation).
    #[must_use]
    pub fn to_compact_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }
}

/// Scores a resume against a raw job description text using deterministic
/// dictionary-based skill extraction (zero LLM, zero API keys).
#[must_use]
pub fn score_resume_jd(resume_text: &str, jd_text: &str) -> MatchScoreReport {
    let jd_skills: BTreeSet<String> = extract_skills(jd_text).into_iter().collect();
    let resume_skills: BTreeSet<String> = extract_skills(resume_text).into_iter().collect();
    compute_skill_overlap(&jd_skills, &resume_skills)
}

/// Scores a resume against a normalized [`JobRecord`] (combining its title,
/// snippet, and pre-extracted `skills`).
#[must_use]
pub fn score_resume_for_job(resume_text: &str, job: &JobRecord) -> MatchScoreReport {
    let mut jd_skills: BTreeSet<String> = job
        .skills
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    let combined = match job.snippet.as_deref() {
        Some(snip) => format!("{} {}", job.title, snip),
        None => job.title.clone(),
    };
    jd_skills.extend(extract_skills(&combined));

    let resume_skills: BTreeSet<String> = extract_skills(resume_text).into_iter().collect();
    compute_skill_overlap(&jd_skills, &resume_skills)
}

fn compute_skill_overlap(
    jd_skills: &BTreeSet<String>,
    resume_skills: &BTreeSet<String>,
) -> MatchScoreReport {
    let matched_skills: Vec<String> = jd_skills.intersection(resume_skills).cloned().collect();
    let missing_skills: Vec<String> = jd_skills.difference(resume_skills).cloned().collect();
    let extra_resume_skills: Vec<String> = resume_skills.difference(jd_skills).cloned().collect();
    let total_jd_skills = jd_skills.len();

    let score = if total_jd_skills == 0 {
        0
    } else {
        let pct = (matched_skills.len() as f64 / total_jd_skills as f64) * 100.0;
        pct.round().clamp(0.0, 100.0) as u8
    };

    MatchScoreReport {
        score,
        matched_skills,
        missing_skills,
        total_jd_skills,
        extra_resume_skills,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::JobTier;

    #[test]
    fn exact_and_partial_skill_match_scores() {
        let jd = "Looking for a Senior Engineer skilled in Rust, Python, Postgres, Docker, and Kubernetes.";
        let full_resume = "Experienced with Rust, Python, PostgreSQL, Docker, Kubernetes, and Redis.";
        let full = score_resume_jd(full_resume, jd);
        assert_eq!(full.score, 100);
        assert!(full.missing_skills.is_empty());
        assert!(full.matched_skills.contains(&"rust".to_string()));
        assert!(full.matched_skills.contains(&"postgres".to_string()));
        assert!(full.extra_resume_skills.contains(&"redis".to_string()));

        let partial_resume = "I write Rust and Python services.";
        let partial = score_resume_jd(partial_resume, jd);
        assert_eq!(partial.total_jd_skills, 5);
        assert_eq!(partial.matched_skills.len(), 2);
        assert_eq!(partial.missing_skills.len(), 3);
        assert_eq!(partial.score, 40);

        let json = partial.to_compact_json();
        assert!(json.contains("\"score\":40"));
        assert!(json.contains("\"matched_skills\""));
        assert!(json.contains("\"missing_skills\""));
        assert!(!json.contains('\n'));
    }

    #[test]
    fn empty_jd_returns_zero_without_nan() {
        let report = score_resume_jd("Rust developer", "No technical keywords here");
        assert_eq!(report.score, 0);
        assert_eq!(report.total_jd_skills, 0);
        assert!(report.matched_skills.is_empty());
        assert!(report.missing_skills.is_empty());
    }

    #[test]
    fn scores_job_record_with_preextracted_skills() {
        let job = JobRecord {
            title: "Backend Engineer (Rust)".to_string(),
            company: "Acme".to_string(),
            location: "Remote".to_string(),
            salary_min: None,
            salary_max: None,
            currency: None,
            remote: true,
            posted: None,
            apply_url: "https://example.com/jobs/1".to_string(),
            source: "greenhouse:acme".to_string(),
            country: "US".to_string(),
            snippet: Some("Work with PostgreSQL and Docker".to_string()),
            tier: JobTier::Ats,
            score: 0.0,
            work_mode: Some("remote".to_string()),
            seniority: None,
            category: Some("backend".to_string()),
            skills: vec!["graphql".to_string()],
            employment_type: None,
        };
        let report = score_resume_for_job("Rust, Postgres, GraphQL", &job);
        assert_eq!(report.score, 75);
        assert_eq!(report.missing_skills, vec!["docker".to_string()]);
    }
}

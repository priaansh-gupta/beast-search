#![forbid(unsafe_code)]
//! Parser for SimplifyJobs-compatible curated JSON job feeds
//! (e.g. `Summer2025-Internships` / `New-Grad-Positions` `listings.json`).

use serde::{Deserialize, Serialize};

use crate::normalize::{canonicalize_url, detect_remote, infer_country};
use crate::types::{JobError, JobRecord, JobResult, JobTier};

/// Raw entry schema matching SimplifyJobs-style curated `listings.json` feeds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimplifyListing {
    /// Posting identifier when present.
    #[serde(default)]
    pub id: Option<String>,
    /// Hiring company name.
    pub company_name: String,
    /// Role title.
    pub title: String,
    /// Apply URL.
    pub url: String,
    /// List of locations (e.g. `["San Francisco, CA", "Remote"]`).
    #[serde(default)]
    pub locations: Vec<String>,
    /// Optional posting terms (e.g. `["Summer 2025"]`).
    #[serde(default)]
    pub terms: Vec<String>,
    /// Whether the listing is still active (defaults to `true` when omitted).
    #[serde(default = "default_true")]
    pub active: bool,
    /// Whether the listing is visible (defaults to `true` when omitted).
    #[serde(default = "default_true")]
    pub is_visible: bool,
    /// Unix epoch timestamp in seconds when first posted.
    #[serde(default)]
    pub date_posted: Option<i64>,
    /// Optional sponsorship note (e.g. `"Does Not Offer Sponsorship"`).
    #[serde(default)]
    pub sponsorship: Option<String>,
    /// Optional feed source label.
    #[serde(default)]
    pub source: Option<String>,
}

const fn default_true() -> bool {
    true
}

/// Parses a SimplifyJobs-compatible JSON array into normalized [`JobRecord`]
/// items, filtering out inactive or hidden entries.
pub fn parse_simplify_feed(json_str: &str, source_label: &str) -> JobResult<Vec<JobRecord>> {
    let entries: Vec<SimplifyListing> = serde_json::from_str(json_str).map_err(|e| {
        JobError::Parse {
            source_name: source_label.to_string(),
            message: e.to_string(),
        }
    })?;

    let mut records = Vec::with_capacity(entries.len());
    for entry in entries {
        if !entry.active || !entry.is_visible {
            continue;
        }
        let url = canonicalize_url(&entry.url);
        if url.is_empty() || entry.title.trim().is_empty() || entry.company_name.trim().is_empty() {
            continue;
        }
        let location = if entry.locations.is_empty() {
            "Unspecified".to_string()
        } else {
            entry.locations.join(" | ")
        };
        let remote = detect_remote(&entry.title, &location, "");
        let country = infer_country(&location, "US");
        let posted = entry.date_posted.map(|ts| ts.to_string());
        let snippet = match (entry.terms.is_empty(), entry.sponsorship.as_deref()) {
            (false, Some(s)) if !s.trim().is_empty() => {
                Some(format!("{} | {}", entry.terms.join(", "), s.trim()))
            }
            (false, _) => Some(entry.terms.join(", ")),
            (true, Some(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
            _ => None,
        };
        let source = entry
            .source
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| format!("{source_label}:{s}"))
            .unwrap_or_else(|| source_label.to_string());

        records.push(JobRecord {
            title: entry.title.trim().to_string(),
            company: entry.company_name.trim().to_string(),
            location,
            salary_min: None,
            salary_max: None,
            currency: None,
            remote,
            posted,
            apply_url: url,
            source,
            country,
            snippet,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: if remote {
                Some("remote".to_string())
            } else {
                None
            },
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }

    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_visible_entries_and_skips_inactive() {
        let payload = r#"[
            {
                "id": "1",
                "company_name": "Acme Corp",
                "title": "Software Engineer Intern",
                "url": "https://jobs.acme.com/intern?utm_source=simplify",
                "locations": ["Seattle, WA", "Remote"],
                "terms": ["Summer 2025"],
                "active": true,
                "is_visible": true,
                "date_posted": 1735689600,
                "sponsorship": "Offers Sponsorship",
                "source": "Simplify"
            },
            {
                "id": "2",
                "company_name": "Closed Inc",
                "title": "Old Role",
                "url": "https://jobs.closed.com/1",
                "locations": ["NYC"],
                "active": false,
                "is_visible": true
            },
            {
                "id": "3",
                "company_name": "Hidden Inc",
                "title": "Hidden Role",
                "url": "https://jobs.hidden.com/1",
                "locations": ["NYC"],
                "active": true,
                "is_visible": false
            }
        ]"#;

        let jobs = parse_simplify_feed(payload, "simplify").expect("valid simplify JSON");
        assert_eq!(jobs.len(), 1);
        let j = &jobs[0];
        assert_eq!(j.company, "Acme Corp");
        assert_eq!(j.title, "Software Engineer Intern");
        assert!(j.remote);
        assert_eq!(j.source, "simplify:Simplify");
        assert_eq!(j.posted.as_deref(), Some("1735689600"));
        assert_eq!(
            j.snippet.as_deref(),
            Some("Summer 2025 | Offers Sponsorship")
        );
        assert!(!j.apply_url.contains("utm_source"));
    }

    #[test]
    fn rejects_invalid_json() {
        let err = parse_simplify_feed("{not json}", "simplify").unwrap_err();
        assert!(matches!(err, JobError::Parse { .. }));
    }
}

#![forbid(unsafe_code)]
//! Unified cross-board job normalization and RFC 4180 CSV export helper.
//!
//! Provides selective spreadsheet-ready ergonomics (flat normalized rows and
//! strict CSV escaping) without any anti-bot, CAPTCHA, or login bypasses.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::normalize::{canonicalize_url, dedup_key};
use crate::types::JobRecord;

/// Ordered column headers emitted by [`jobs_to_csv`].
pub const CSV_HEADERS: &[&str] = &[
    "title",
    "company",
    "location",
    "country",
    "remote",
    "work_mode",
    "seniority",
    "category",
    "employment_type",
    "salary_min",
    "salary_max",
    "currency",
    "posted",
    "skills",
    "source",
    "tier",
    "score",
    "apply_url",
];

/// Flat, spreadsheet-friendly representation of a [`JobRecord`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedJobRow {
    /// Role title.
    pub title: String,
    /// Hiring company name.
    pub company: String,
    /// Normalized location string.
    pub location: String,
    /// Country code (`"US"`, `"IN"`, `"GLOBAL"`, etc.).
    pub country: String,
    /// Remote flag.
    pub remote: bool,
    /// Work mode (`"remote"`, `"hybrid"`, `"onsite"`).
    pub work_mode: String,
    /// Seniority level.
    pub seniority: String,
    /// Role category.
    pub category: String,
    /// Employment type.
    pub employment_type: String,
    /// Lower annual salary bound.
    pub salary_min: Option<u64>,
    /// Upper annual salary bound.
    pub salary_max: Option<u64>,
    /// ISO 4217 currency code.
    pub currency: String,
    /// Posting date string.
    pub posted: String,
    /// Semicolon-delimited normalized skills.
    pub skills: String,
    /// Source identifier.
    pub source: String,
    /// Tier name (`"ats"`, `"feed"`, `"dork"`).
    pub tier: String,
    /// Relevance score rounded to 4 decimal places.
    pub score: f64,
    /// Canonical apply URL.
    pub apply_url: String,
}

/// Converts a slice of [`JobRecord`] values into deduplicated, normalized rows
/// across heterogeneous boards.
#[must_use]
pub fn normalize_for_export(jobs: &[JobRecord]) -> Vec<NormalizedJobRow> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut rows = Vec::with_capacity(jobs.len());

    for job in jobs {
        let key = dedup_key(&job.company, &job.title);
        if !seen.insert(key) {
            continue;
        }
        let tier_str = match job.tier {
            crate::types::JobTier::Ats => "ats",
            crate::types::JobTier::Feed => "feed",
            crate::types::JobTier::Dork => "dork",
        };
        let canonical = canonicalize_url(&job.apply_url);
        let apply_url = if canonical.is_empty() {
            job.apply_url.trim().to_string()
        } else {
            canonical
        };
        rows.push(NormalizedJobRow {
            title: clean_cell(&job.title),
            company: clean_cell(&job.company),
            location: clean_cell(&job.location),
            country: clean_cell(&job.country),
            remote: job.remote,
            work_mode: job.work_mode.as_deref().map(clean_cell).unwrap_or_default(),
            seniority: job.seniority.as_deref().map(clean_cell).unwrap_or_default(),
            category: job.category.as_deref().map(clean_cell).unwrap_or_default(),
            employment_type: job
                .employment_type
                .as_deref()
                .map(clean_cell)
                .unwrap_or_default(),
            salary_min: job.salary_min,
            salary_max: job.salary_max,
            currency: job.currency.as_deref().map(clean_cell).unwrap_or_default(),
            posted: job.posted.as_deref().map(clean_cell).unwrap_or_default(),
            skills: job.skills.join("; "),
            source: clean_cell(&job.source),
            tier: tier_str.to_string(),
            score: (job.score * 10_000.0).round() / 10_000.0,
            apply_url,
        });
    }

    rows
}

/// Escapes a single CSV field according to RFC 4180 and neutralizes leading
/// spreadsheet formula triggers (`=`, `+`, `-`, `@`, `\t`, `\r`).
#[must_use]
pub fn escape_csv_field(field: &str) -> String {
    let neutralized;
    let value = if field.starts_with(['=', '+', '-', '@', '\t', '\r'])
        || field.trim_start().starts_with(['=', '+', '-', '@'])
    {
        neutralized = format!("'{field}");
        neutralized.as_str()
    } else {
        field
    };
    let needs_quoting = value.contains([',', '"', '\n', '\r']);
    if !needs_quoting {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        if ch == '"' {
            out.push('"');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

/// Exports deduplicated [`JobRecord`] items as an RFC 4180 CSV string with
/// header row and `\n` line endings.
#[must_use]
pub fn jobs_to_csv(jobs: &[JobRecord]) -> String {
    let rows = normalize_for_export(jobs);
    let mut out = String::new();
    out.push_str(&CSV_HEADERS.join(","));
    out.push('\n');

    for row in rows {
        let fields = [
            row.title,
            row.company,
            row.location,
            row.country,
            row.remote.to_string(),
            row.work_mode,
            row.seniority,
            row.category,
            row.employment_type,
            row.salary_min.map(|v| v.to_string()).unwrap_or_default(),
            row.salary_max.map(|v| v.to_string()).unwrap_or_default(),
            row.currency,
            row.posted,
            row.skills,
            row.source,
            row.tier,
            format!("{:.4}", row.score),
            row.apply_url,
        ];
        let escaped: Vec<String> = fields.iter().map(|f| escape_csv_field(f)).collect();
        out.push_str(&escaped.join(","));
        out.push('\n');
    }

    out
}

fn clean_cell(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::JobTier;

    fn sample_job(title: &str, company: &str, url: &str) -> JobRecord {
        JobRecord {
            title: title.to_string(),
            company: company.to_string(),
            location: "San Francisco, CA".to_string(),
            salary_min: Some(150_000),
            salary_max: Some(200_000),
            currency: Some("USD".to_string()),
            remote: true,
            posted: Some("2025-05-01".to_string()),
            apply_url: url.to_string(),
            source: "greenhouse:acme".to_string(),
            country: "US".to_string(),
            snippet: None,
            tier: JobTier::Ats,
            score: 0.91234,
            work_mode: Some("remote".to_string()),
            seniority: Some("senior".to_string()),
            category: Some("backend".to_string()),
            skills: vec!["rust".to_string(), "postgres".to_string()],
            employment_type: Some("full_time".to_string()),
        }
    }

    #[test]
    fn csv_escaping_handles_commas_quotes_and_newlines() {
        assert_eq!(escape_csv_field("plain"), "plain");
        assert_eq!(escape_csv_field("a,b"), "\"a,b\"");
        assert_eq!(escape_csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(escape_csv_field("line1\nline2"), "\"line1\nline2\"");
        assert_eq!(
            escape_csv_field("=cmd|' /C calc'!A0"),
            "'=cmd|' /C calc'!A0"
        );
        assert_eq!(
            escape_csv_field("  =cmd|' /C calc'!A0"),
            "'  =cmd|' /C calc'!A0"
        );
        assert_eq!(escape_csv_field(" +SUM(A1:A2)"), "' +SUM(A1:A2)");
        assert_eq!(escape_csv_field(" -1+1"), "' -1+1");
        assert_eq!(escape_csv_field(" @evil"), "' @evil");
        assert_eq!(escape_csv_field("\t=1"), "'\t=1");
        assert_eq!(escape_csv_field("\r=1"), "\"'\r=1\"");
    }

    #[test]
    fn jobs_to_csv_deduplicates_and_formats_header_and_rows() {
        let j1 = sample_job(
            "Staff \"Rust\" Engineer, Core",
            "Acme, Inc.",
            "https://boards.greenhouse.io/acme/jobs/1?utm_source=test",
        );
        let j2 = sample_job(
            "Staff \"Rust\" Engineer, Core",
            "Acme, Inc.",
            "https://boards.greenhouse.io/acme/jobs/1",
        );
        let csv = jobs_to_csv(&[j1, j2]);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 2, "expected header + 1 deduplicated row");
        assert!(lines[0].starts_with("title,company,location,"));
        assert!(lines[1].contains("\"Staff \"\"Rust\"\" Engineer, Core\""));
        assert!(lines[1].contains("\"Acme, Inc.\""));
        assert!(lines[1].contains("rust; postgres"));
        assert!(lines[1].contains("0.9123"));
        assert!(!lines[1].contains("utm_source"));
    }
}

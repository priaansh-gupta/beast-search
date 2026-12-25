#![forbid(unsafe_code)]
//! Generic pure-Rust `schema.org/JobPosting` JSON-LD extractor.
//!
//! Scans HTML for `<script type="application/ld+json">` blocks and parses single
//! objects, `@graph` containers, and top-level JSON arrays into [`JobRecord`] values.
//! Unlocks dozens of ATS platforms and direct company career pages with one parser.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::facets::enrich_job_facets;
use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{JobRecord, JobTier};

static LD_JSON_SCRIPT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<script[^>]*type\s*=\s*["']application/ld\+json["'][^>]*>(.*?)</script>"#)
        .expect("valid JSON-LD script regex")
});

/// Extracts all `schema.org/JobPosting` entries found in `<script type="application/ld+json">`
/// blocks within `html`.
#[must_use]
pub fn extract_jsonld_jobs(html: &str, page_url: &str, source_name: &str) -> Vec<JobRecord> {
    let mut out = Vec::new();
    for caps in LD_JSON_SCRIPT_RE.captures_iter(html) {
        let Some(body) = caps.get(1).map(|m| m.as_str().trim()) else {
            continue;
        };
        if body.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(body) else {
            continue;
        };
        collect_job_postings(&value, page_url, source_name, &mut out);
    }
    out
}

fn collect_job_postings(
    value: &Value,
    page_url: &str,
    source_name: &str,
    out: &mut Vec<JobRecord>,
) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_job_postings(item, page_url, source_name, out);
            }
        }
        Value::Object(map) => {
            if let Some(graph) = map.get("@graph") {
                collect_job_postings(graph, page_url, source_name, out);
                return;
            }
            if is_job_posting_type(map.get("@type"))
                && let Some(job) = parse_job_posting(value, page_url, source_name)
            {
                out.push(job);
            }
        }
        _ => {}
    }
}

fn is_job_posting_type(ty: Option<&Value>) -> bool {
    match ty {
        Some(Value::String(s)) => {
            let low = s.to_ascii_lowercase();
            low == "jobposting" || low.ends_with("/jobposting") || low.ends_with(":jobposting")
        }
        Some(Value::Array(arr)) => arr.iter().any(|v| is_job_posting_type(Some(v))),
        _ => false,
    }
}

fn parse_job_posting(obj: &Value, page_url: &str, source_name: &str) -> Option<JobRecord> {
    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();

    let company = obj
        .get("hiringOrganization")
        .and_then(|org| match org {
            Value::String(s) => Some(s.as_str()),
            Value::Object(m) => m.get("name").and_then(Value::as_str),
            _ => None,
        })
        .map(str::trim)
        .unwrap_or("")
        .to_string();

    let location = extract_location(obj);
    let snippet = obj
        .get("description")
        .and_then(Value::as_str)
        .and_then(|s| strip_html_snippet(s, 240))
        .filter(|s| !s.is_empty());

    let (salary_min, salary_max, currency) = extract_salary(obj, snippet.as_deref().unwrap_or(""));

    let telecommute = obj
        .get("jobLocationType")
        .and_then(Value::as_str)
        .is_some_and(|s| s.to_ascii_lowercase().contains("telecommute"));
    let remote = telecommute || detect_remote(&location, &title, snippet.as_deref());

    let posted = obj
        .get("datePosted")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let apply_url = obj
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(page_url)
        .to_string();

    let country = extract_country(obj, &location);
    let employment_type = extract_employment_type(obj.get("employmentType"));

    let mut record = JobRecord {
        title,
        company,
        location,
        salary_min,
        salary_max,
        currency,
        remote,
        posted,
        apply_url,
        source: source_name.to_string(),
        country,
        snippet,
        tier: JobTier::Ats,
        score: 0.0,
        work_mode: None,
        seniority: None,
        category: None,
        skills: Vec::new(),
        employment_type,
    };
    enrich_job_facets(&mut record);
    Some(record)
}

fn extract_location(obj: &Value) -> String {
    let Some(loc) = obj.get("jobLocation") else {
        return String::new();
    };
    let first = match loc {
        Value::Array(arr) => arr.first(),
        other => Some(other),
    };
    let Some(first) = first else {
        return String::new();
    };
    if let Some(s) = first.as_str() {
        return s.trim().to_string();
    }
    let Some(addr) = first.get("address") else {
        return String::new();
    };
    if let Some(s) = addr.as_str() {
        return s.trim().to_string();
    }
    let mut parts = Vec::new();
    for key in ["addressLocality", "addressRegion", "addressCountry"] {
        if let Some(val) = addr.get(key).and_then(Value::as_str) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed);
            }
        }
    }
    parts.join(", ")
}

fn extract_country(obj: &Value, location: &str) -> String {
    if let Some(loc) = obj.get("jobLocation") {
        let first = match loc {
            Value::Array(arr) => arr.first(),
            other => Some(other),
        };
        if let Some(c) = first
            .and_then(|l| l.get("address"))
            .and_then(|a| a.get("addressCountry"))
            .and_then(|v| match v {
                Value::String(s) => Some(s.as_str()),
                Value::Object(m) => m.get("name").and_then(Value::as_str),
                _ => None,
            })
        {
            let trimmed = c.trim();
            if trimmed.len() == 2 && trimmed.is_ascii() {
                return trimmed.to_ascii_uppercase();
            }
            return infer_country(trimmed, "");
        }
    }
    infer_country(location, "")
}

fn extract_salary(obj: &Value, fallback_text: &str) -> (Option<u64>, Option<u64>, Option<String>) {
    if let Some(base) = obj.get("baseSalary") {
        let currency = base
            .get("currency")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty());

        if let Some(val) = base.get("value") {
            let unit = val
                .get("unitText")
                .and_then(Value::as_str)
                .map(str::to_ascii_uppercase);
            let mult = match unit.as_deref() {
                Some("HOUR" | "HOURLY") => 2080.0,
                Some("DAY" | "DAILY") => 260.0,
                Some("WEEK" | "WEEKLY") => 52.0,
                Some("MONTH" | "MONTHLY") => 12.0,
                _ => 1.0,
            };

            let to_annual = |v: &Value| -> Option<u64> {
                let n = v.as_f64().or_else(|| {
                    v.as_str()
                        .and_then(|s| s.replace(',', "").parse::<f64>().ok())
                })?;
                if n > 0.0 {
                    Some((n * mult).round() as u64)
                } else {
                    None
                }
            };

            if let Some(single) = to_annual(val) {
                return (Some(single), Some(single), currency);
            }
            let min = val.get("minValue").and_then(to_annual);
            let max = val.get("maxValue").and_then(to_annual);
            if min.is_some() || max.is_some() {
                return (min, max, currency);
            }
        }
    }

    if let Some(parsed) = parse_salary(fallback_text) {
        return (parsed.min, parsed.max, Some(parsed.currency));
    }
    (None, None, None)
}

fn extract_employment_type(val: Option<&Value>) -> Option<String> {
    let raw = match val {
        Some(Value::String(s)) => s.as_str(),
        Some(Value::Array(arr)) => arr.first()?.as_str()?,
        _ => return None,
    };
    let low = raw.trim().to_ascii_lowercase();
    if low.contains("intern") {
        Some("internship".to_string())
    } else if low.contains("part") {
        Some("part_time".to_string())
    } else if low.contains("contract") || low.contains("temp") {
        Some("contract".to_string())
    } else if low.contains("full") {
        Some("full_time".to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_single_job_posting() {
        let html = r#"
        <html><head>
        <script type="application/ld+json">
        {
          "@context": "https://schema.org/",
          "@type": "JobPosting",
          "title": "Senior Rust Engineer",
          "description": "<p>Build fast services with Rust and Postgres.</p>",
          "datePosted": "2026-12-01",
          "employmentType": "FULL_TIME",
          "jobLocationType": "TELECOMMUTE",
          "hiringOrganization": { "@type": "Organization", "name": "Acme Corp" },
          "jobLocation": {
            "@type": "Place",
            "address": {
              "@type": "PostalAddress",
              "addressLocality": "San Francisco",
              "addressRegion": "CA",
              "addressCountry": "US"
            }
          },
          "baseSalary": {
            "@type": "MonetaryAmount",
            "currency": "USD",
            "value": {
              "@type": "QuantitativeValue",
              "minValue": 160000,
              "maxValue": 200000,
              "unitText": "YEAR"
            }
          },
          "url": "https://careers.acme.test/jobs/42"
        }
        </script>
        </head><body></body></html>
        "#;

        let jobs = extract_jsonld_jobs(html, "https://careers.acme.test/", "jsonld:acme");
        assert_eq!(jobs.len(), 1);
        let j = &jobs[0];
        assert_eq!(j.title, "Senior Rust Engineer");
        assert_eq!(j.company, "Acme Corp");
        assert_eq!(j.location, "San Francisco, CA, US");
        assert_eq!(j.country, "US");
        assert!(j.remote);
        assert_eq!(j.salary_min, Some(160_000));
        assert_eq!(j.salary_max, Some(200_000));
        assert_eq!(j.currency.as_deref(), Some("USD"));
        assert_eq!(j.employment_type.as_deref(), Some("full_time"));
        assert_eq!(j.seniority.as_deref(), Some("senior"));
        assert!(j.skills.contains(&"rust".to_string()));
        assert!(j.skills.contains(&"postgres".to_string()));
    }

    #[test]
    fn extracts_graph_and_array_blocks_and_skips_invalid_json() {
        let html = r#"
        <script type="application/ld+json">{ invalid json </script>
        <script type="application/ld+json">
        {
          "@context": "https://schema.org",
          "@graph": [
            { "@type": "Organization", "name": "Ignored" },
            {
              "@type": "JobPosting",
              "title": "Frontend Engineer",
              "hiringOrganization": { "name": "Beta" },
              "url": "https://beta.test/jobs/1"
            }
          ]
        }
        </script>
        <script type="application/ld+json">
        [
          {
            "@type": "JobPosting",
            "title": "DevOps Intern",
            "hiringOrganization": "Gamma",
            "employmentType": ["INTERN"]
          }
        ]
        </script>
        "#;

        let jobs = extract_jsonld_jobs(html, "https://fallback.test/", "jsonld:multi");
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].title, "Frontend Engineer");
        assert_eq!(jobs[0].company, "Beta");
        assert_eq!(jobs[1].title, "DevOps Intern");
        assert_eq!(jobs[1].company, "Gamma");
        assert_eq!(jobs[1].employment_type.as_deref(), Some("internship"));
        assert_eq!(jobs[1].apply_url, "https://fallback.test/");
    }
}

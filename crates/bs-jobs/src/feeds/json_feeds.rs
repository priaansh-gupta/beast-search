#![forbid(unsafe_code)]
//! Tier 2 JSON feed parsers: RemoteOK, Remotive, Arbeitnow, Jobicy, and Himalayas.

use serde_json::Value;

use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{JobError, JobRecord, JobResult, JobTier};

fn json_err(source: &str, err: serde_json::Error) -> JobError {
    JobError::Parse {
        source_name: source.to_string(),
        message: err.to_string(),
    }
}

/// Parses RemoteOK public API JSON (`https://remoteok.com/api`).
pub fn parse_remoteok(body: &str) -> JobResult<Vec<JobRecord>> {
    let val: Value = serde_json::from_str(body).map_err(|e| json_err("remoteok", e))?;
    let Some(arr) = val.as_array() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in arr {
        // First element is usually a legal metadata object without `position`.
        let Some(title) = item.get("position").and_then(Value::as_str) else {
            continue;
        };
        let company = item
            .get("company")
            .and_then(Value::as_str)
            .unwrap_or("Unknown")
            .to_string();
        let apply_url = item
            .get("apply_url")
            .or_else(|| item.get("url"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if apply_url.is_empty() {
            continue;
        }
        let location = item
            .get("location")
            .and_then(Value::as_str)
            .unwrap_or("Remote")
            .to_string();
        let posted = item
            .get("date")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let desc = item
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let min_num = item
            .get("salary_min")
            .and_then(Value::as_u64)
            .filter(|&v| v > 0);
        let max_num = item
            .get("salary_max")
            .and_then(Value::as_u64)
            .filter(|&v| v > 0);
        let (salary_min, salary_max, currency) = if min_num.is_some() || max_num.is_some() {
            (min_num, max_num, Some("USD".to_string()))
        } else if let Some(s) = parse_salary(desc).or_else(|| parse_salary(title)) {
            (s.min, s.max, Some(s.currency))
        } else {
            (None, None, None)
        };
        let country = infer_country(&location, "GLOBAL");
        out.push(JobRecord {
            title: title.to_string(),
            company,
            location,
            salary_min,
            salary_max,
            currency,
            remote: true,
            posted,
            apply_url,
            source: "remoteok".to_string(),
            country,
            snippet,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }
    Ok(out)
}

/// Parses Remotive public API JSON (`https://remotive.com/api/remote-jobs?search=...`).
pub fn parse_remotive(body: &str) -> JobResult<Vec<JobRecord>> {
    let val: Value = serde_json::from_str(body).map_err(|e| json_err("remotive", e))?;
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("title").and_then(Value::as_str) else {
            continue;
        };
        let Some(apply_url) = item.get("url").and_then(Value::as_str) else {
            continue;
        };
        let company = item
            .get("company_name")
            .and_then(Value::as_str)
            .unwrap_or("Unknown")
            .to_string();
        let location = item
            .get("candidate_required_location")
            .and_then(Value::as_str)
            .unwrap_or("Remote")
            .to_string();
        let posted = item
            .get("publication_date")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let salary_raw = item.get("salary").and_then(Value::as_str).unwrap_or("");
        let desc = item
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let salary = parse_salary(salary_raw).or_else(|| parse_salary(desc));
        let country = infer_country(&location, "GLOBAL");
        out.push(JobRecord {
            title: title.to_string(),
            company,
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote: true,
            posted,
            apply_url: apply_url.to_string(),
            source: "remotive".to_string(),
            country,
            snippet,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }
    Ok(out)
}

/// Parses Arbeitnow public job board JSON (`https://www.arbeitnow.com/api/job-board-api`).
pub fn parse_arbeitnow(body: &str) -> JobResult<Vec<JobRecord>> {
    let val: Value = serde_json::from_str(body).map_err(|e| json_err("arbeitnow", e))?;
    let Some(jobs) = val.get("data").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("title").and_then(Value::as_str) else {
            continue;
        };
        let Some(apply_url) = item.get("url").and_then(Value::as_str) else {
            continue;
        };
        let company = item
            .get("company_name")
            .and_then(Value::as_str)
            .unwrap_or("Unknown")
            .to_string();
        let location = item
            .get("location")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let is_remote = item.get("remote").and_then(Value::as_bool).unwrap_or(false);
        let posted = item
            .get("created_at")
            .and_then(Value::as_i64)
            .map(|ts| ts.to_string());
        let desc = item
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let salary = parse_salary(desc).or_else(|| parse_salary(title));
        let remote = is_remote || detect_remote(&location, title, snippet.as_deref());
        let country = infer_country(&location, "DE");
        out.push(JobRecord {
            title: title.to_string(),
            company,
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url: apply_url.to_string(),
            source: "arbeitnow".to_string(),
            country,
            snippet,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }
    Ok(out)
}

/// Parses Jobicy remote jobs API JSON (`https://jobicy.com/api/v2/remote-jobs`).
pub fn parse_jobicy(body: &str) -> JobResult<Vec<JobRecord>> {
    let val: Value = serde_json::from_str(body).map_err(|e| json_err("jobicy", e))?;
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("jobTitle").and_then(Value::as_str) else {
            continue;
        };
        let Some(apply_url) = item.get("url").and_then(Value::as_str) else {
            continue;
        };
        let company = item
            .get("companyName")
            .and_then(Value::as_str)
            .unwrap_or("Unknown")
            .to_string();
        let location = item
            .get("jobGeo")
            .and_then(Value::as_str)
            .unwrap_or("Remote")
            .to_string();
        let posted = item
            .get("pubDate")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let desc = item
            .get("jobExcerpt")
            .or_else(|| item.get("jobDescription"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let min_s = item.get("annualSalaryMin").and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        });
        let max_s = item.get("annualSalaryMax").and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        });
        let currency = item
            .get("salaryCurrency")
            .and_then(Value::as_str)
            .map(|c| c.to_ascii_uppercase());
        let (salary_min, salary_max, currency) = if min_s.is_some() || max_s.is_some() {
            (min_s, max_s, currency.or_else(|| Some("USD".to_string())))
        } else if let Some(s) = parse_salary(desc).or_else(|| parse_salary(title)) {
            (s.min, s.max, Some(s.currency))
        } else {
            (None, None, None)
        };
        let country = infer_country(&location, "GLOBAL");
        out.push(JobRecord {
            title: title.to_string(),
            company,
            location,
            salary_min,
            salary_max,
            currency,
            remote: true,
            posted,
            apply_url: apply_url.to_string(),
            source: "jobicy".to_string(),
            country,
            snippet,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }
    Ok(out)
}

/// Parses Himalayas public remote jobs JSON (`https://himalayas.app/jobs/api`).
pub fn parse_himalayas(body: &str) -> JobResult<Vec<JobRecord>> {
    let val: Value = serde_json::from_str(body).map_err(|e| json_err("himalayas", e))?;
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("title").and_then(Value::as_str) else {
            continue;
        };
        let Some(apply_url) = item
            .get("applicationLink")
            .or_else(|| item.get("guid"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        let company = item
            .get("companyName")
            .and_then(Value::as_str)
            .unwrap_or("Unknown")
            .to_string();
        let location = item
            .get("locationRestrictions")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Remote".to_string());
        let posted = item.get("pubDate").and_then(|v| {
            v.as_i64()
                .map(|t| t.to_string())
                .or_else(|| v.as_str().map(ToOwned::to_owned))
        });
        let desc = item
            .get("excerpt")
            .or_else(|| item.get("description"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let min_s = item.get("minSalary").and_then(Value::as_u64);
        let max_s = item.get("maxSalary").and_then(Value::as_u64);
        let currency = item
            .get("currency")
            .and_then(Value::as_str)
            .map(|c| c.to_ascii_uppercase());
        let (salary_min, salary_max, currency) = if min_s.is_some() || max_s.is_some() {
            (min_s, max_s, currency.or_else(|| Some("USD".to_string())))
        } else if let Some(s) = parse_salary(desc).or_else(|| parse_salary(title)) {
            (s.min, s.max, Some(s.currency))
        } else {
            (None, None, None)
        };
        let country = infer_country(&location, "GLOBAL");
        out.push(JobRecord {
            title: title.to_string(),
            company,
            location,
            salary_min,
            salary_max,
            currency,
            remote: true,
            posted,
            apply_url: apply_url.to_string(),
            source: "himalayas".to_string(),
            country,
            snippet,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }
    Ok(out)
}

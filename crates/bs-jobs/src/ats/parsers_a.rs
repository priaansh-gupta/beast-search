#![forbid(unsafe_code)]
//! Tier 1 ATS parsers: Greenhouse, Lever, Ashby, Workday CXS, and SmartRecruiters.

use serde_json::Value;

use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{AtsCompany, JobError, JobRecord, JobResult, JobTier};

fn json_err(source: &str, err: serde_json::Error) -> JobError {
    JobError::Parse {
        source_name: source.to_string(),
        message: err.to_string(),
    }
}

/// Parses Greenhouse Job Board API JSON (`/v1/boards/{slug}/jobs?content=true`).
pub fn parse_greenhouse(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("greenhouse:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("title").and_then(Value::as_str) else {
            continue;
        };
        let Some(apply_url) = item.get("absolute_url").and_then(Value::as_str) else {
            continue;
        };
        let location = item
            .get("location")
            .and_then(|l| l.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let posted = item
            .get("updated_at")
            .or_else(|| item.get("first_published"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let raw_content = item.get("content").and_then(Value::as_str).unwrap_or("");
        let snippet = strip_html_snippet(raw_content, 240);
        let salary = parse_salary(raw_content).or_else(|| parse_salary(title));
        let remote = detect_remote(&location, title, snippet.as_deref());
        let country = infer_country(&location, &company.country);
        out.push(JobRecord {
            title: title.to_string(),
            company: company.name.clone(),
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url: apply_url.to_string(),
            source: source.clone(),
            country,
            snippet,
            tier: JobTier::Ats,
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

/// Parses Lever Postings API JSON (`/v0/postings/{slug}?mode=json`).
pub fn parse_lever(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("lever:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let Some(jobs) = val.as_array() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("text").and_then(Value::as_str) else {
            continue;
        };
        let Some(apply_url) = item
            .get("hostedUrl")
            .or_else(|| item.get("applyUrl"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        let location = item
            .get("categories")
            .and_then(|c| c.get("location"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let workplace = item
            .get("workplaceType")
            .and_then(Value::as_str)
            .unwrap_or("");
        let desc = item
            .get("descriptionPlain")
            .or_else(|| item.get("description"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let salary = parse_lever_salary(item).or_else(|| parse_salary(desc));
        let remote = workplace.eq_ignore_ascii_case("remote")
            || detect_remote(&location, title, snippet.as_deref());
        let posted = item
            .get("createdAt")
            .and_then(Value::as_i64)
            .map(|ms| format!("{}", ms / 1000));
        let country = infer_country(&location, &company.country);
        out.push(JobRecord {
            title: title.to_string(),
            company: company.name.clone(),
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url: apply_url.to_string(),
            source: source.clone(),
            country,
            snippet,
            tier: JobTier::Ats,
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

fn parse_lever_salary(item: &Value) -> Option<crate::normalize::ParsedSalary> {
    let range = item.get("salaryRange")?;
    let min = range.get("min").and_then(Value::as_u64);
    let max = range.get("max").and_then(Value::as_u64);
    if min.is_none() && max.is_none() {
        return None;
    }
    let currency = range
        .get("currency")
        .and_then(Value::as_str)
        .unwrap_or("USD")
        .to_ascii_uppercase();
    Some(crate::normalize::ParsedSalary { min, max, currency })
}

/// Parses Ashby Public Posting API JSON (`/posting-api/job-board/{slug}`).
pub fn parse_ashby(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("ashby:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("title").and_then(Value::as_str) else {
            continue;
        };
        let Some(apply_url) = item.get("jobUrl").and_then(Value::as_str) else {
            continue;
        };
        let location = item
            .get("location")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let is_remote = item
            .get("isRemote")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let posted = item
            .get("publishedAt")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let comp_summary = item
            .get("compensation")
            .and_then(|c| c.get("compensationTierSummary"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let desc = item
            .get("descriptionPlain")
            .or_else(|| item.get("descriptionHtml"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let salary = parse_salary(comp_summary).or_else(|| parse_salary(desc));
        let remote = is_remote || detect_remote(&location, title, snippet.as_deref());
        let country = infer_country(&location, &company.country);
        out.push(JobRecord {
            title: title.to_string(),
            company: company.name.clone(),
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url: apply_url.to_string(),
            source: source.clone(),
            country,
            snippet,
            tier: JobTier::Ats,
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

/// Parses Workday CXS JSON (`POST /wday/cxs/{tenant}/{site}/jobs`).
pub fn parse_workday(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("workday:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let Some(jobs) = val.get("jobPostings").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let base_url = company.board_url.trim_end_matches('/');
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("title").and_then(Value::as_str) else {
            continue;
        };
        let ext_path = item
            .get("externalPath")
            .and_then(Value::as_str)
            .unwrap_or("");
        let apply_url = if ext_path.starts_with("http") {
            ext_path.to_string()
        } else {
            format!("{base_url}{ext_path}")
        };
        let location = item
            .get("locationsText")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let posted = item
            .get("postedOn")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let bullet = item
            .get("bulletFields")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" · ")
            });
        let remote = detect_remote(&location, title, bullet.as_deref());
        let salary = parse_salary(title).or_else(|| bullet.as_deref().and_then(parse_salary));
        let country = infer_country(&location, &company.country);
        out.push(JobRecord {
            title: title.to_string(),
            company: company.name.clone(),
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url,
            source: source.clone(),
            country,
            snippet: bullet,
            tier: JobTier::Ats,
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

/// Parses SmartRecruiters Public Postings API JSON (`/v1/companies/{slug}/postings`).
pub fn parse_smartrecruiters(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("smartrecruiters:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let Some(jobs) = val.get("content").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let id = item.get("id").and_then(Value::as_str).unwrap_or("");
        let apply_url = if !id.is_empty() {
            format!("https://jobs.smartrecruiters.com/{}/{id}", company.slug)
        } else {
            company.board_url.clone()
        };
        let loc_obj = item.get("location");
        let city = loc_obj
            .and_then(|l| l.get("city"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let country_raw = loc_obj
            .and_then(|l| l.get("country"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let location = [city, country_raw]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        let is_remote = loc_obj
            .and_then(|l| l.get("remote"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let posted = item
            .get("releasedDate")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let country = if !country_raw.is_empty() {
            country_raw.to_ascii_uppercase()
        } else {
            infer_country(&location, &company.country)
        };
        let remote = is_remote || detect_remote(&location, title, None);
        let salary = parse_salary(title);
        out.push(JobRecord {
            title: title.to_string(),
            company: company.name.clone(),
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url,
            source: source.clone(),
            country,
            snippet: None,
            tier: JobTier::Ats,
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

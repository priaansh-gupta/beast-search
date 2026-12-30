#![forbid(unsafe_code)]
//! Tier 1 ATS parsers: Workable, Recruitee, Personio XML, Teamtailor RSS, and Breezy HR.

use serde_json::Value;

use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{AtsCompany, JobError, JobRecord, JobResult, JobTier};
use crate::xml_safe::{MAX_XML_BYTES, MAX_XML_ITEMS, parse_xml_items};

fn json_err(source: &str, err: serde_json::Error) -> JobError {
    JobError::Parse {
        source_name: source.to_string(),
        message: err.to_string(),
    }
}

/// Parses Workable public account API JSON (`/spi/v3/accounts/{slug}/jobs?state=published`).
pub fn parse_workable(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("workable:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("title").and_then(Value::as_str) else {
            continue;
        };
        let shortcode = item.get("shortcode").and_then(Value::as_str).unwrap_or("");
        let apply_url = item
            .get("url")
            .or_else(|| item.get("application_url"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                format!("https://apply.workable.com/{}/j/{shortcode}/", company.slug)
            });
        let city = item.get("city").and_then(Value::as_str).unwrap_or("");
        let country_raw = item.get("country").and_then(Value::as_str).unwrap_or("");
        let location = [city, country_raw]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        let is_remote = item
            .get("telecommuting")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let posted = item
            .get("created_at")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let country = infer_country(&location, &company.country);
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

/// Parses Recruitee Careers Offer API JSON (`https://{slug}.recruitee.com/api/offers/`).
pub fn parse_recruitee(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("recruitee:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let Some(offers) = val.get("offers").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(offers.len());
    for item in offers {
        let Some(title) = item.get("title").and_then(Value::as_str) else {
            continue;
        };
        let Some(apply_url) = item.get("careers_url").and_then(Value::as_str) else {
            continue;
        };
        let location = item
            .get("location")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let is_remote = item.get("remote").and_then(Value::as_bool).unwrap_or(false);
        let posted = item
            .get("published_at")
            .or_else(|| item.get("created_at"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let desc = item
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let salary = parse_salary(desc).or_else(|| parse_salary(title));
        let remote = is_remote || detect_remote(&location, title, snippet.as_deref());
        let country = item
            .get("country_code")
            .and_then(Value::as_str)
            .map(|c| c.to_ascii_uppercase())
            .unwrap_or_else(|| infer_country(&location, &company.country));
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

/// Parses Breezy HR public positions JSON (`https://{slug}.breezy.hr/json`).
pub fn parse_breezy(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("breezy:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let Some(jobs) = val.as_array() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let Some(title) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(apply_url) = item.get("url").and_then(Value::as_str) else {
            continue;
        };
        let loc_obj = item.get("location");
        let location = loc_obj
            .and_then(|l| l.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let is_remote = loc_obj
            .and_then(|l| l.get("is_remote"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let posted = item
            .get("published_date")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let salary_raw = item.get("salary").and_then(Value::as_str).unwrap_or("");
        let salary = parse_salary(salary_raw).or_else(|| parse_salary(title));
        let remote = is_remote || detect_remote(&location, title, None);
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

/// Parses Personio public XML feed (`https://{slug}.jobs.personio.de/xml`) via `quick-xml 0.42`.
pub fn parse_personio_xml(company: &AtsCompany, xml: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("personio:{}", company.slug);
    let items = parse_xml_items(xml, "position", MAX_XML_BYTES, MAX_XML_ITEMS, &source)?;
    let mut out = Vec::with_capacity(items.len());
    for fields in items {
        let Some(title) = fields.get("name").cloned() else {
            continue;
        };
        let id = fields.get("id").cloned().unwrap_or_default();
        let apply_url = format!("{}/job/{id}", company.board_url.trim_end_matches('/'));
        let office = fields.get("office").cloned().unwrap_or_default();
        let posted = fields.get("createdAt").cloned();
        let desc = fields.get("value").cloned().unwrap_or_default();
        let snippet = strip_html_snippet(&desc, 240);
        let salary = parse_salary(&desc).or_else(|| parse_salary(&title));
        let remote = detect_remote(&office, &title, snippet.as_deref());
        let country = infer_country(&office, &company.country);
        out.push(JobRecord {
            title,
            company: company.name.clone(),
            location: office,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url,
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

/// Parses Teamtailor public RSS feed (`https://{slug}.teamtailor.com/jobs.rss`) via `quick-xml 0.42`.
pub fn parse_teamtailor_rss(company: &AtsCompany, xml: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("teamtailor:{}", company.slug);
    let items = parse_xml_items(xml, "item", MAX_XML_BYTES, MAX_XML_ITEMS, &source)?;
    let mut out = Vec::with_capacity(items.len());
    for fields in items {
        let Some(title) = fields.get("title").cloned() else {
            continue;
        };
        let Some(apply_url) = fields.get("link").cloned() else {
            continue;
        };
        let posted = fields.get("pubDate").cloned();
        let desc = fields.get("description").cloned().unwrap_or_default();
        let snippet = strip_html_snippet(&desc, 240);
        let remote = detect_remote("", &title, snippet.as_deref());
        let salary = parse_salary(&desc).or_else(|| parse_salary(&title));
        let country = infer_country(snippet.as_deref().unwrap_or(""), &company.country);
        out.push(JobRecord {
            title,
            company: company.name.clone(),
            location: String::new(),
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url,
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

/// Splits an XML document into slices corresponding to `<tag ...>...</tag>`.
pub(crate) fn split_xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut blocks = Vec::new();
    let mut cursor = 0;
    while let Some(rel_start) = xml[cursor..].find(&open) {
        let start = cursor + rel_start;
        let after_open = start + open.len();
        let next_ch = xml[after_open..].chars().next();
        if !matches!(next_ch, Some('>' | ' ' | '\t' | '\n' | '\r')) {
            cursor = after_open;
            continue;
        }
        let Some(rel_end) = xml[after_open..].find(&close) else {
            break;
        };
        let end = after_open + rel_end + close.len();
        blocks.push(&xml[start..end]);
        cursor = end;
    }
    blocks
}

/// Extracts inner text (stripping CDATA wrappers) of the first `<tag>...</tag>` match.
pub(crate) fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = block.find(&open)?;
    let gt = block[start..].find('>')? + start + 1;
    let end = block[gt..].find(&close)? + gt;
    let raw = block[gt..end].trim();
    let unwrapped = raw
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw)
        .trim();
    if unwrapped.is_empty() {
        None
    } else {
        Some(unwrapped.to_string())
    }
}

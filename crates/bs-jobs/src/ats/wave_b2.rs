#![forbid(unsafe_code)]
//! Wave B2 zero-key pure-Rust ATS parsers (Freehire-parity Wave 1/2/3 platforms).
//!
//! Supported platforms:
//! - [`WaveB2AtsKind::Rippling`] — public JSON board endpoint
//! - [`WaveB2AtsKind::Gem`] — public JSON/GraphQL board endpoint
//! - [`WaveB2AtsKind::Comeet`] — public JSON positions API
//! - [`WaveB2AtsKind::Join`] — public JSON or `schema.org/JobPosting` JSON-LD board
//! - [`WaveB2AtsKind::Deel`] — Next.js Flight / embedded JSON payload
//! - [`WaveB2AtsKind::JazzHr`] — `schema.org/JobPosting` JSON-LD / static HTML
//! - [`WaveB2AtsKind::Jobvite`] — XML feed with JSON-LD fallback
//!
//! Endpoint shapes and dictionary mappings informed by `strelov1/freehire` (MIT License).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ats::parsers_b::{extract_xml_tag, split_xml_blocks};
use crate::facets::enrich_job_facets;
use crate::jsonld::extract_jsonld_jobs;
use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{AtsCompany, JobError, JobRecord, JobResult, JobTier};

/// Supported Wave B2 zero-key ATS platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaveB2AtsKind {
    /// Rippling public ATS JSON board.
    Rippling,
    /// Gem public job board JSON/GraphQL API.
    Gem,
    /// Comeet public careers JSON API.
    Comeet,
    /// Join.com public JSON or JSON-LD board.
    Join,
    /// Deel careers Next.js Flight / embedded JSON payload.
    Deel,
    /// JazzHR static HTML / JSON-LD board.
    JazzHr,
    /// Jobvite XML feed or JSON-LD board.
    Jobvite,
}

impl WaveB2AtsKind {
    /// Canonical lowercase identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rippling => "rippling",
            Self::Gem => "gem",
            Self::Comeet => "comeet",
            Self::Join => "join",
            Self::Deel => "deel",
            Self::JazzHr => "jazzhr",
            Self::Jobvite => "jobvite",
        }
    }

    /// Parses a case-insensitive Wave B2 ATS identifier.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "rippling" => Some(Self::Rippling),
            "gem" => Some(Self::Gem),
            "comeet" => Some(Self::Comeet),
            "join" => Some(Self::Join),
            "deel" => Some(Self::Deel),
            "jazzhr" | "applytojob" => Some(Self::JazzHr),
            "jobvite" => Some(Self::Jobvite),
            _ => None,
        }
    }

    /// All Wave B2 platforms in canonical order.
    pub const ALL: [Self; 7] = [
        Self::Rippling,
        Self::Gem,
        Self::Comeet,
        Self::Join,
        Self::Deel,
        Self::JazzHr,
        Self::Jobvite,
    ];
}

/// Builds the canonical public human-facing board URL for a Wave B2 ATS slug.
#[must_use]
pub fn build_board_url(kind: WaveB2AtsKind, slug: &str) -> String {
    let s = slug.trim().trim_matches('/');
    match kind {
        WaveB2AtsKind::Rippling => format!("https://ats.rippling.com/{s}/jobs"),
        WaveB2AtsKind::Gem => format!("https://jobs.gem.com/{s}"),
        WaveB2AtsKind::Comeet => format!("https://www.comeet.com/jobs/{s}"),
        WaveB2AtsKind::Join => format!("https://join.com/companies/{s}"),
        WaveB2AtsKind::Deel => format!("https://www.deel.com/careers/{s}"),
        WaveB2AtsKind::JazzHr => format!("https://{s}.applytojob.com/apply"),
        WaveB2AtsKind::Jobvite => format!("https://jobs.jobvite.com/{s}/jobs"),
    }
}

/// Builds the canonical zero-key API / feed URL for a Wave B2 ATS slug.
#[must_use]
pub fn build_api_url(kind: WaveB2AtsKind, slug: &str) -> String {
    let s = slug.trim().trim_matches('/');
    match kind {
        WaveB2AtsKind::Rippling => {
            format!("https://api.rippling.com/platform/api/ats/v1/board/{s}/jobs")
        }
        WaveB2AtsKind::Gem => format!("https://api.gem.com/job_board/v0/{s}/job_posts/"),
        WaveB2AtsKind::Comeet => {
            let mut parts = s.splitn(2, '/');
            let uid = parts.next().unwrap_or(s);
            let token = parts.next().unwrap_or("");
            if token.is_empty() {
                format!("https://www.comeet.co/careers-api/2.0/company/{uid}/positions")
            } else {
                format!(
                    "https://www.comeet.co/careers-api/2.0/company/{uid}/positions?token={token}"
                )
            }
        }
        WaveB2AtsKind::Join => format!("https://join.com/companies/{s}"),
        WaveB2AtsKind::Deel => format!("https://www.deel.com/careers/{s}"),
        WaveB2AtsKind::JazzHr => format!("https://{s}.applytojob.com/apply"),
        WaveB2AtsKind::Jobvite => format!("https://app.jobvite.com/CompanyJobs/Xml.aspx?c={s}"),
    }
}

/// Dispatches a raw response body to the corresponding Wave B2 parser.
pub fn parse_wave_b2(
    kind: WaveB2AtsKind,
    company: &AtsCompany,
    body: &str,
) -> JobResult<Vec<JobRecord>> {
    match kind {
        WaveB2AtsKind::Rippling => parse_rippling(company, body),
        WaveB2AtsKind::Gem => parse_gem(company, body),
        WaveB2AtsKind::Comeet => parse_comeet(company, body),
        WaveB2AtsKind::Join => parse_join(company, body),
        WaveB2AtsKind::Deel => parse_deel(company, body),
        WaveB2AtsKind::JazzHr => parse_jazzhr(company, body),
        WaveB2AtsKind::Jobvite => parse_jobvite(company, body),
    }
}

fn json_err(source: &str, err: serde_json::Error) -> JobError {
    JobError::Parse {
        source_name: source.to_string(),
        message: err.to_string(),
    }
}

fn finalize_record(mut record: JobRecord) -> JobRecord {
    enrich_job_facets(&mut record);
    record
}

/// Parses Rippling public ATS JSON board (`https://api.rippling.com/platform/api/ats/v1/board/{slug}/jobs`).
pub fn parse_rippling(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("rippling:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let items = if let Some(arr) = val.as_array() {
        arr.as_slice()
    } else if let Some(arr) = val.get("jobs").and_then(Value::as_array) {
        arr.as_slice()
    } else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = item
            .get("name")
            .or_else(|| item.get("title"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let url = item
            .get("url")
            .or_else(|| item.get("applyUrl"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                let uuid = item.get("uuid").and_then(Value::as_str).unwrap_or("");
                format!("https://ats.rippling.com/{}/jobs/{uuid}", company.slug)
            });
        let location = item
            .get("workLocation")
            .and_then(|l| l.get("label").or_else(|| l.get("name")))
            .or_else(|| item.get("location"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let desc = item
            .get("description")
            .and_then(|d| d.as_str().or_else(|| d.get("role").and_then(Value::as_str)))
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let posted = item
            .get("createdOn")
            .or_else(|| item.get("postedAt"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let remote = detect_remote(&location, title, snippet.as_deref());
        let salary = parse_salary(desc).or_else(|| parse_salary(title));
        let country = infer_country(&location, &company.country);
        out.push(finalize_record(JobRecord {
            title: title.to_string(),
            company: company.name.clone(),
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url: url,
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
        }));
    }
    Ok(out)
}

/// Parses Gem public job board JSON or GraphQL response.
pub fn parse_gem(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("gem:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let items = val
        .as_array()
        .or_else(|| val.get("job_posts").and_then(Value::as_array))
        .or_else(|| val.get("jobs").and_then(Value::as_array))
        .or_else(|| {
            val.get("data")
                .and_then(|d| d.get("jobPosts").or_else(|| d.get("job_posts")))
                .and_then(Value::as_array)
        });
    let Some(items) = items else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = item
            .get("title")
            .or_else(|| item.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let url = item
            .get("absolute_url")
            .or_else(|| item.get("url"))
            .or_else(|| item.get("apply_url"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                let id = item.get("id").and_then(Value::as_str).unwrap_or("");
                format!("https://jobs.gem.com/{}/{id}", company.slug)
            });
        let location = item
            .get("location")
            .and_then(|l| l.as_str().or_else(|| l.get("name").and_then(Value::as_str)))
            .or_else(|| {
                item.get("locations")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.first())
                    .and_then(|l| l.as_str().or_else(|| l.get("name").and_then(Value::as_str)))
            })
            .unwrap_or("")
            .trim()
            .to_string();
        let desc = item
            .get("content")
            .or_else(|| item.get("description"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let posted = item
            .get("first_published_at")
            .or_else(|| item.get("updated_at"))
            .or_else(|| item.get("created_at"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let loc_type = item
            .get("location_type")
            .and_then(Value::as_str)
            .unwrap_or("");
        let remote = loc_type.eq_ignore_ascii_case("remote")
            || detect_remote(&location, title, snippet.as_deref());
        let salary = parse_salary(desc).or_else(|| parse_salary(title));
        let country = infer_country(&location, &company.country);
        out.push(finalize_record(JobRecord {
            title: title.to_string(),
            company: company.name.clone(),
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url: url,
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
        }));
    }
    Ok(out)
}

/// Parses Comeet public positions JSON (`https://www.comeet.co/careers-api/2.0/company/{uid}/positions`).
pub fn parse_comeet(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("comeet:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let items = if let Some(arr) = val.as_array() {
        arr.as_slice()
    } else if let Some(arr) = val.get("positions").and_then(Value::as_array) {
        arr.as_slice()
    } else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = item
            .get("name")
            .or_else(|| item.get("title"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let url = item
            .get("url_comeet_hosted_page")
            .or_else(|| item.get("url_active_page"))
            .or_else(|| item.get("url"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| company.board_url.clone());
        let location = item
            .get("location")
            .and_then(|l| {
                if let Some(s) = l.as_str() {
                    Some(s.to_string())
                } else {
                    let name = l.get("name").and_then(Value::as_str).unwrap_or("");
                    let city = l.get("city").and_then(Value::as_str).unwrap_or("");
                    let country = l.get("country").and_then(Value::as_str).unwrap_or("");
                    let joined = if !name.is_empty() {
                        name.to_string()
                    } else {
                        [city, country]
                            .iter()
                            .filter(|p| !p.is_empty())
                            .copied()
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    if joined.is_empty() {
                        None
                    } else {
                        Some(joined)
                    }
                }
            })
            .unwrap_or_default();
        let is_remote = item
            .get("location")
            .and_then(|l| l.get("is_remote"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let posted = item
            .get("time_updated")
            .or_else(|| item.get("time_created"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let desc = item
            .get("details")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|d| d.get("value"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let remote = is_remote || detect_remote(&location, title, snippet.as_deref());
        let salary = parse_salary(desc).or_else(|| parse_salary(title));
        let country = infer_country(&location, &company.country);
        out.push(finalize_record(JobRecord {
            title: title.to_string(),
            company: company.name.clone(),
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url: url,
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
        }));
    }
    Ok(out)
}

/// Parses Join.com public JSON or `schema.org/JobPosting` JSON-LD board.
pub fn parse_join(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("join:{}", company.slug);
    let trimmed = body.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let val: Value = serde_json::from_str(trimmed).map_err(|e| json_err(&source, e))?;
        let items = val
            .as_array()
            .or_else(|| val.get("jobs").and_then(Value::as_array))
            .or_else(|| val.get("items").and_then(Value::as_array));
        if let Some(items) = items {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let Some(title) = item
                    .get("title")
                    .or_else(|| item.get("name"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let url = item
                    .get("url")
                    .or_else(|| item.get("applyUrl"))
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| company.board_url.clone());
                let location = item
                    .get("city")
                    .and_then(|c| {
                        c.as_str()
                            .or_else(|| c.get("cityName").and_then(Value::as_str))
                    })
                    .or_else(|| item.get("location").and_then(Value::as_str))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let desc = item
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let snippet = strip_html_snippet(desc, 240);
                let posted = item
                    .get("createdAt")
                    .or_else(|| item.get("publishedAt"))
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                let is_remote = item
                    .get("workplaceType")
                    .and_then(Value::as_str)
                    .is_some_and(|w| w.eq_ignore_ascii_case("remote"));
                let remote = is_remote || detect_remote(&location, title, snippet.as_deref());
                let salary = parse_salary(desc).or_else(|| parse_salary(title));
                let country = infer_country(&location, &company.country);
                out.push(finalize_record(JobRecord {
                    title: title.to_string(),
                    company: company.name.clone(),
                    location,
                    salary_min: salary.as_ref().and_then(|s| s.min),
                    salary_max: salary.as_ref().and_then(|s| s.max),
                    currency: salary.map(|s| s.currency),
                    remote,
                    posted,
                    apply_url: url,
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
                }));
            }
            return Ok(out);
        }
    }

    Ok(extract_jsonld_jobs(body, &company.board_url, &source))
}

/// Parses Deel careers Next.js Flight / embedded JSON / `__NEXT_DATA__` payload.
pub fn parse_deel(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("deel:{}", company.slug);
    let trimmed = body.trim();

    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && let Ok(val) = serde_json::from_str::<Value>(trimmed)
    {
        return Ok(extract_deel_jobs_from_value(&val, company, &source));
    }

    // Try Next.js __NEXT_DATA__ script block.
    if let Some(json_str) = extract_script_json(body, "__NEXT_DATA__")
        && let Ok(val) = serde_json::from_str::<Value>(&json_str)
    {
        let jobs = extract_deel_jobs_from_value(&val, company, &source);
        if !jobs.is_empty() {
            return Ok(jobs);
        }
    }

    // Fallback to Next.js Flight chunks (`self.__next_f.push([1,"..."])`).
    let mut out = Vec::new();
    for chunk in extract_flight_chunks(body) {
        if let Ok(val) = serde_json::from_str::<Value>(&chunk) {
            out.extend(extract_deel_jobs_from_value(&val, company, &source));
        }
    }
    if !out.is_empty() {
        return Ok(out);
    }

    Ok(extract_jsonld_jobs(body, &company.board_url, &source))
}

fn extract_script_json(html: &str, id: &str) -> Option<String> {
    let marker = format!("id=\"{id}\"");
    let idx = html.find(&marker)?;
    let gt = html[idx..].find('>')? + idx + 1;
    let end = html[gt..].find("</script>")? + gt;
    Some(html[gt..end].trim().to_string())
}

fn extract_flight_chunks(html: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    let needle = "self.__next_f.push([1,\"";
    let mut cursor = 0;
    while let Some(rel) = html[cursor..].find(needle) {
        let start = cursor + rel + needle.len();
        let mut end = start;
        let bytes = html.as_bytes();
        while end < bytes.len() {
            if bytes[end] == b'\\' {
                end += 2;
                continue;
            }
            if bytes[end] == b'"' {
                break;
            }
            end += 1;
        }
        if end < bytes.len() {
            let escaped = &html[start..end];
            if let Ok(unescaped) = serde_json::from_str::<String>(&format!("\"{escaped}\"")) {
                chunks.push(unescaped);
            }
        }
        cursor = end.saturating_add(1);
    }
    chunks
}

fn extract_deel_jobs_from_value(val: &Value, company: &AtsCompany, source: &str) -> Vec<JobRecord> {
    let mut out = Vec::new();
    collect_deel_recursive(val, company, source, &mut out);
    out
}

fn collect_deel_recursive(
    val: &Value,
    company: &AtsCompany,
    source: &str,
    out: &mut Vec<JobRecord>,
) {
    match val {
        Value::Array(arr) => {
            for item in arr {
                collect_deel_recursive(item, company, source, out);
            }
        }
        Value::Object(map) => {
            let has_title = map.get("title").and_then(Value::as_str).is_some();
            let has_url = map
                .get("url")
                .or_else(|| map.get("jobUrl"))
                .or_else(|| map.get("applyUrl"))
                .and_then(Value::as_str)
                .is_some();
            if has_title && has_url {
                let title = map["title"].as_str().unwrap_or("").trim();
                let url = map
                    .get("url")
                    .or_else(|| map.get("jobUrl"))
                    .or_else(|| map.get("applyUrl"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if !title.is_empty() && !url.is_empty() {
                    let location = map
                        .get("location")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let desc = map.get("description").and_then(Value::as_str).unwrap_or("");
                    let snippet = strip_html_snippet(desc, 240);
                    let posted = map
                        .get("publishedAt")
                        .or_else(|| map.get("datePosted"))
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned);
                    let remote = map
                        .get("isRemote")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        || detect_remote(&location, title, snippet.as_deref());
                    let salary = parse_salary(desc).or_else(|| parse_salary(title));
                    let country = infer_country(&location, &company.country);
                    out.push(finalize_record(JobRecord {
                        title: title.to_string(),
                        company: company.name.clone(),
                        location,
                        salary_min: salary.as_ref().and_then(|s| s.min),
                        salary_max: salary.as_ref().and_then(|s| s.max),
                        currency: salary.map(|s| s.currency),
                        remote,
                        posted,
                        apply_url: url.to_string(),
                        source: source.to_string(),
                        country,
                        snippet,
                        tier: JobTier::Ats,
                        score: 0.0,
                        work_mode: None,
                        seniority: None,
                        category: None,
                        skills: Vec::new(),
                        employment_type: None,
                    }));
                    return;
                }
            }
            for child in map.values() {
                collect_deel_recursive(child, company, source, out);
            }
        }
        _ => {}
    }
}

/// Parses JazzHR static HTML pages via `schema.org/JobPosting` JSON-LD.
pub fn parse_jazzhr(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("jazzhr:{}", company.slug);
    Ok(extract_jsonld_jobs(body, &company.board_url, &source))
}

/// Parses Jobvite XML feeds (`<job>...</job>`), falling back to JSON-LD for HTML responses.
pub fn parse_jobvite(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("jobvite:{}", company.slug);
    let blocks = split_xml_blocks(body, "job");
    if blocks.is_empty() {
        return Ok(extract_jsonld_jobs(body, &company.board_url, &source));
    }

    let mut out = Vec::with_capacity(blocks.len());
    for block in blocks {
        let Some(title) = extract_xml_tag(block, "title") else {
            continue;
        };
        let apply_url = extract_xml_tag(block, "detail-url")
            .or_else(|| extract_xml_tag(block, "apply-url"))
            .unwrap_or_else(|| company.board_url.clone());
        let location = extract_xml_tag(block, "location").unwrap_or_default();
        let posted = extract_xml_tag(block, "date");
        let desc = extract_xml_tag(block, "description").unwrap_or_default();
        let snippet = strip_html_snippet(&desc, 240);
        let remote = detect_remote(&location, &title, snippet.as_deref());
        let salary = parse_salary(&desc).or_else(|| parse_salary(&title));
        let country = infer_country(&location, &company.country);
        out.push(finalize_record(JobRecord {
            title,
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
            snippet,
            tier: JobTier::Ats,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::AtsPlatform;

    fn mock_company(slug: &str, name: &str, country: &str, board_url: &str) -> AtsCompany {
        AtsCompany {
            name: name.to_string(),
            slug: slug.to_string(),
            ats: AtsPlatform::Greenhouse,
            board_url: board_url.to_string(),
            country: country.to_string(),
        }
    }

    #[test]
    fn url_builders_produce_valid_urls() {
        assert_eq!(
            build_api_url(WaveB2AtsKind::Rippling, "acme"),
            "https://api.rippling.com/platform/api/ats/v1/board/acme/jobs"
        );
        assert_eq!(
            build_api_url(WaveB2AtsKind::Gem, "beta"),
            "https://api.gem.com/job_board/v0/beta/job_posts/"
        );
        assert_eq!(
            build_api_url(WaveB2AtsKind::Comeet, "12.345/tok"),
            "https://www.comeet.co/careers-api/2.0/company/12.345/positions?token=tok"
        );
        assert_eq!(
            build_board_url(WaveB2AtsKind::JazzHr, "gamma"),
            "https://gamma.applytojob.com/apply"
        );
        assert_eq!(
            build_api_url(WaveB2AtsKind::Jobvite, "delta"),
            "https://app.jobvite.com/CompanyJobs/Xml.aspx?c=delta"
        );
    }

    #[test]
    fn parses_rippling_fixture() {
        let company = mock_company(
            "rippling",
            "Rippling",
            "US",
            "https://ats.rippling.com/rippling/jobs",
        );
        let body = r#"[
            {
                "uuid": "r-1",
                "name": "Senior Backend Engineer",
                "url": "https://ats.rippling.com/rippling/jobs/r-1",
                "workLocation": { "label": "San Francisco, CA" },
                "description": { "role": "<p>Build distributed Rust and Postgres APIs.</p>" },
                "createdOn": "2026-12-01T10:00:00Z"
            }
        ]"#;
        let jobs = parse_rippling(&company, body).expect("rippling parse");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Senior Backend Engineer");
        assert_eq!(jobs[0].source, "rippling:rippling");
        assert_eq!(jobs[0].seniority.as_deref(), Some("senior"));
        assert!(jobs[0].skills.contains(&"rust".to_string()));
    }

    #[test]
    fn parses_gem_fixture() {
        let company = mock_company("gem", "Gem", "US", "https://jobs.gem.com/gem");
        let body = r#"{
            "job_posts": [
                {
                    "id": "g-1",
                    "title": "Staff ML Engineer",
                    "absolute_url": "https://jobs.gem.com/gem/g-1",
                    "location": "Remote - US",
                    "location_type": "remote",
                    "content": "<p>Train LLMs using Python and PyTorch.</p>",
                    "first_published_at": "2026-12-02"
                }
            ]
        }"#;
        let jobs = parse_gem(&company, body).expect("gem parse");
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].work_mode.as_deref(), Some("remote"));
        assert_eq!(jobs[0].seniority.as_deref(), Some("staff"));
        assert!(jobs[0].skills.contains(&"python".to_string()));
    }

    #[test]
    fn parses_comeet_fixture() {
        let company = mock_company(
            "acme/tok",
            "Acme",
            "IL",
            "https://www.comeet.com/jobs/acme/tok",
        );
        let body = r#"[
            {
                "name": "DevOps Engineer",
                "url_comeet_hosted_page": "https://www.comeet.com/jobs/acme/1",
                "location": { "city": "Tel Aviv", "country": "Israel", "is_remote": false },
                "time_updated": "2026-12-03",
                "details": [{ "value": "<p>Manage Kubernetes and Terraform on AWS.</p>" }]
            }
        ]"#;
        let jobs = parse_comeet(&company, body).expect("comeet parse");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "DevOps Engineer");
        assert_eq!(jobs[0].location, "Tel Aviv, Israel");
        assert_eq!(jobs[0].category.as_deref(), Some("devops"));
    }

    #[test]
    fn parses_join_json_and_jsonld_fallback() {
        let company = mock_company(
            "joinco",
            "JoinCo",
            "DE",
            "https://join.com/companies/joinco",
        );
        let json_body = r#"{
            "jobs": [
                {
                    "title": "Frontend Engineer",
                    "url": "https://join.com/companies/joinco/123",
                    "city": { "cityName": "Berlin" },
                    "workplaceType": "remote",
                    "description": "<p>React and TypeScript full-time role.</p>"
                }
            ]
        }"#;
        let jobs = parse_join(&company, json_body).expect("join json");
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].location, "Berlin");

        let html_body = r#"<html><script type="application/ld+json">
        {"@type":"JobPosting","title":"QA Engineer","hiringOrganization":{"name":"JoinCo"},"url":"https://join.com/companies/joinco/456"}
        </script></html>"#;
        let html_jobs = parse_join(&company, html_body).expect("join jsonld");
        assert_eq!(html_jobs.len(), 1);
        assert_eq!(html_jobs[0].title, "QA Engineer");
    }

    #[test]
    fn parses_deel_next_data_and_flight() {
        let company = mock_company("deel", "Deel", "GLOBAL", "https://www.deel.com/careers");
        let next_html = r#"<html><script id="__NEXT_DATA__" type="application/json">
        {"props":{"pageProps":{"jobs":[{"title":"Senior Rust Engineer","url":"https://www.deel.com/careers/1","location":"Remote","isRemote":true,"description":"Rust and Postgres"}]}}}
        </script></html>"#;
        let jobs = parse_deel(&company, next_html).expect("deel next_data");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Senior Rust Engineer");
        assert!(jobs[0].remote);

        let flight_html = r#"<script>self.__next_f.push([1,"{\"jobs\":[{\"title\":\"Go Engineer\",\"url\":\"https://www.deel.com/careers/2\",\"location\":\"Global\"}]}"])</script>"#;
        let fjobs = parse_deel(&company, flight_html).expect("deel flight");
        assert_eq!(fjobs.len(), 1);
        assert_eq!(fjobs[0].title, "Go Engineer");
    }

    #[test]
    fn parses_jazzhr_jsonld_fixture() {
        let company = mock_company("jazz", "JazzCo", "US", "https://jazz.applytojob.com/apply");
        let html = r#"<html><head><script type="application/ld+json">
        {
            "@context": "https://schema.org",
            "@type": "JobPosting",
            "title": "Security Engineer",
            "hiringOrganization": { "name": "JazzCo" },
            "description": "<p>AppSec and cloud security role.</p>",
            "url": "https://jazz.applytojob.com/apply/abc"
        }
        </script></head></html>"#;
        let jobs = parse_jazzhr(&company, html).expect("jazzhr parse");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Security Engineer");
        assert_eq!(jobs[0].source, "jazzhr:jazz");
    }

    #[test]
    fn parses_jobvite_xml_fixture() {
        let company = mock_company("jv", "JvCo", "US", "https://jobs.jobvite.com/jv/jobs");
        let xml = r#"<result>
            <job>
                <title><![CDATA[Data Engineer]]></title>
                <detail-url><![CDATA[https://jobs.jobvite.com/jv/job/o123]]></detail-url>
                <location><![CDATA[Austin, TX]]></location>
                <date><![CDATA[12/01/2026]]></date>
                <description><![CDATA[<p>Build Airflow and Snowflake pipelines.</p>]]></description>
            </job>
        </result>"#;
        let jobs = parse_jobvite(&company, xml).expect("jobvite parse");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Data Engineer");
        assert_eq!(jobs[0].location, "Austin, TX");
        assert_eq!(jobs[0].category.as_deref(), Some("data"));
    }
}

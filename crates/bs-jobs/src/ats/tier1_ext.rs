#![forbid(unsafe_code)]
//! Extended Tier 1 zero-key ATS parsers and URL builders.
//!
//! Covers:
//! - [`Tier1ExtKind::WorkableXml`] — safe `quick-xml 0.42` Workable XML/RSS feed parser
//!   (bounded size/depth/item count, rejects `Event::DocType` and non-standard entities)
//! - [`Tier1ExtKind::BambooHr`] — BambooHR public JSON `careers/list` parser
//! - [`Tier1ExtKind::Pinpoint`] — Pinpoint public JSON `jobs.json` parser
//! - [`Tier1ExtKind::Join`] — JOIN.com public careers JSON / JSON-LD `JobPosting` parser
//!
//! Kept separate from [`crate::types::AtsPlatform`] to preserve exhaustive-match
//! backward compatibility for downstream crates (`bs-cli`, `bs-mcp`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ats::wave_b2;
use crate::facets::enrich_job_facets;
use crate::normalize::{
    decode_html_entities_fixed_point, detect_remote, infer_country, parse_salary,
    strip_html_snippet,
};
use crate::types::{AtsCompany, JobError, JobRecord, JobResult, JobTier};
use crate::xml_safe::parse_xml_items_any;

/// Maximum XML payload size accepted by [`parse_workable_xml`] (8 MiB).
pub const MAX_WORKABLE_XML_BYTES: usize = 8 * 1024 * 1024;
/// Maximum number of `<job>`/`<item>` entries emitted by [`parse_workable_xml`].
pub const MAX_WORKABLE_XML_ITEMS: usize = 5_000;

/// Supported extended Tier 1 zero-key ATS platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier1ExtKind {
    /// Workable public XML/RSS feed (`jobs.xml`).
    WorkableXml,
    /// BambooHR public JSON careers list (`careers/list`).
    BambooHr,
    /// Pinpoint public JSON jobs feed (`jobs.json`).
    Pinpoint,
    /// JOIN.com public JSON or `schema.org/JobPosting` JSON-LD feed.
    Join,
}

impl Tier1ExtKind {
    /// All extended Tier 1 platforms in canonical order.
    pub const ALL: [Self; 4] = [
        Self::WorkableXml,
        Self::BambooHr,
        Self::Pinpoint,
        Self::Join,
    ];

    /// Lowercase canonical identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WorkableXml => "workable_xml",
            Self::BambooHr => "bamboohr",
            Self::Pinpoint => "pinpoint",
            Self::Join => "join",
        }
    }

    /// Parses a case-insensitive extended Tier 1 identifier.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "workable_xml" | "workable-xml" | "workable.xml" => Some(Self::WorkableXml),
            "bamboohr" | "bamboo" => Some(Self::BambooHr),
            "pinpoint" | "pinpointhq" => Some(Self::Pinpoint),
            "join" | "join.com" | "joincom" => Some(Self::Join),
            _ => None,
        }
    }
}

fn clean_slug(slug: &str) -> String {
    slug.trim()
        .trim_matches('/')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
        .collect()
}

/// Builds the Workable public XML feed URL for an account slug.
#[must_use]
pub fn build_workable_xml_url(account: &str) -> String {
    let s = clean_slug(account);
    format!("https://apply.workable.com/{s}/jobs.xml")
}

/// Builds the BambooHR public JSON careers endpoint URL (`careers/list`).
#[must_use]
pub fn build_bamboohr_url(subdomain: &str) -> String {
    let s = clean_slug(subdomain);
    format!("https://{s}.bamboohr.com/careers/list")
}

/// Builds the Pinpoint public JSON jobs endpoint URL (`jobs.json`).
#[must_use]
pub fn build_pinpoint_url(subdomain: &str) -> String {
    let s = clean_slug(subdomain);
    format!("https://{s}.pinpointhq.com/jobs.json")
}

/// Builds the JOIN.com public careers URL for a company slug.
#[must_use]
pub fn build_join_url(company_slug: &str) -> String {
    let s = clean_slug(company_slug);
    format!("https://join.com/companies/{s}")
}

/// Builds the public zero-key endpoint URL for an extended Tier 1 ATS platform.
#[must_use]
pub fn build_tier1_ext_url(kind: Tier1ExtKind, slug: &str) -> String {
    match kind {
        Tier1ExtKind::WorkableXml => build_workable_xml_url(slug),
        Tier1ExtKind::BambooHr => build_bamboohr_url(slug),
        Tier1ExtKind::Pinpoint => build_pinpoint_url(slug),
        Tier1ExtKind::Join => build_join_url(slug),
    }
}

/// Dispatches response parsing to the corresponding extended Tier 1 parser.
pub fn parse_tier1_ext(
    kind: Tier1ExtKind,
    company: &AtsCompany,
    body: &str,
) -> JobResult<Vec<JobRecord>> {
    match kind {
        Tier1ExtKind::WorkableXml => parse_workable_xml(company, body),
        Tier1ExtKind::BambooHr => parse_bamboohr_careers(company, body),
        Tier1ExtKind::Pinpoint => parse_pinpoint_jobs(company, body),
        Tier1ExtKind::Join => parse_join_careers(company, body),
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

/// Parses a Workable public XML/RSS feed (`workable.xml`) safely via `quick-xml 0.42`.
///
/// Enforces [`MAX_WORKABLE_XML_BYTES`], [`MAX_WORKABLE_XML_ITEMS`], and max nesting
/// depth `16`, and rejects `Event::DocType` and non-standard entity references.
pub fn parse_workable_xml(company: &AtsCompany, xml: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("workable_xml:{}", company.slug);
    let mut items = parse_xml_items_any(
        xml,
        &["job"],
        MAX_WORKABLE_XML_BYTES,
        MAX_WORKABLE_XML_ITEMS,
        &source,
    )?;
    if items.is_empty() {
        items = parse_xml_items_any(
            xml,
            &["item"],
            MAX_WORKABLE_XML_BYTES,
            MAX_WORKABLE_XML_ITEMS,
            &source,
        )?;
    }

    let get_field = |map: &std::collections::BTreeMap<String, String>, key: &str| {
        map.get(key)
            .map(|v| decode_html_entities_fixed_point(v))
            .filter(|v| !v.is_empty())
    };

    let mut out = Vec::with_capacity(items.len());
    for fields in &items {
        let Some(title) = get_field(fields, "title") else {
            continue;
        };
        let shortcode = get_field(fields, "shortcode").unwrap_or_default();
        let apply_url = get_field(fields, "url")
            .or_else(|| get_field(fields, "link"))
            .unwrap_or_else(|| {
                if shortcode.is_empty() {
                    company.board_url.clone()
                } else {
                    format!("https://apply.workable.com/{}/j/{shortcode}/", company.slug)
                }
            });

        let location = get_field(fields, "location").unwrap_or_else(|| {
            let city = get_field(fields, "city").unwrap_or_default();
            let state = get_field(fields, "state").unwrap_or_default();
            let country = get_field(fields, "country").unwrap_or_default();
            [city, state, country]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        });
        let desc = get_field(fields, "description").unwrap_or_default();
        let snippet = strip_html_snippet(&desc, 240);
        let posted = get_field(fields, "pubDate")
            .or_else(|| get_field(fields, "date"))
            .or_else(|| get_field(fields, "created_at"));
        let remote_flag = get_field(fields, "remote")
            .or_else(|| get_field(fields, "telecommuting"))
            .is_some_and(|v| {
                matches!(
                    v.trim().to_ascii_lowercase().as_str(),
                    "true" | "1" | "yes" | "remote"
                )
            });
        let remote = remote_flag || detect_remote(&location, &title, snippet.as_deref());
        let salary = parse_salary(&desc).or_else(|| parse_salary(&title));
        let country = infer_country(&location, &company.country);
        let employment_type = get_field(fields, "employment_type")
            .or_else(|| get_field(fields, "type"))
            .map(|s| s.to_ascii_lowercase());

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
            employment_type,
        }));
    }
    Ok(out)
}

/// Parses BambooHR public JSON careers endpoint (`https://{slug}.bamboohr.com/careers/list`).
pub fn parse_bamboohr_careers(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("bamboohr:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let items = if let Some(arr) = val.get("result").and_then(Value::as_array) {
        arr.as_slice()
    } else if let Some(arr) = val.as_array() {
        arr.as_slice()
    } else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = item
            .get("jobOpeningName")
            .or_else(|| item.get("title"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };

        let id = item
            .get("id")
            .map(|v| match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => String::new(),
            })
            .unwrap_or_default();

        let apply_url = item
            .get("jobOpeningShareUrl")
            .or_else(|| item.get("applyUrl"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("https://{}.bamboohr.com/careers/{id}", company.slug));

        let location = format_location_value(item.get("location"));
        let is_remote = item
            .get("isRemote")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || item
                .get("locationType")
                .and_then(Value::as_str)
                .is_some_and(|s| s.eq_ignore_ascii_case("remote"));
        let posted = item
            .get("datePosted")
            .or_else(|| item.get("createdDate"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let desc = item
            .get("description")
            .or_else(|| item.get("jobOpeningDescription"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let comp = item
            .get("compensation")
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let salary = parse_salary(comp)
            .or_else(|| parse_salary(desc))
            .or_else(|| parse_salary(title));
        let remote = is_remote || detect_remote(&location, title, snippet.as_deref());
        let country = infer_country(&location, &company.country);
        let employment_type = item
            .get("employmentStatusLabel")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());

        out.push(finalize_record(JobRecord {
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
            snippet,
            tier: JobTier::Ats,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type,
        }));
    }
    Ok(out)
}

/// Parses Pinpoint public JSON jobs endpoint (`https://{slug}.pinpointhq.com/jobs.json`).
pub fn parse_pinpoint_jobs(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    let source = format!("pinpoint:{}", company.slug);
    let val: Value = serde_json::from_str(body).map_err(|e| json_err(&source, e))?;
    let items = val
        .get("data")
        .and_then(Value::as_array)
        .or_else(|| val.get("jobs").and_then(Value::as_array))
        .or_else(|| val.as_array());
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

        let apply_url = item
            .get("url")
            .or_else(|| item.get("application_url"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| company.board_url.clone());

        let location = format_location_value(item.get("location"));
        let workplace_type = item
            .get("workplace_type")
            .or_else(|| item.get("work_mode"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let is_remote = workplace_type.eq_ignore_ascii_case("remote");
        let desc = item
            .get("description")
            .or_else(|| item.get("summary"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let snippet = strip_html_snippet(desc, 240);
        let posted = item
            .get("published_at")
            .or_else(|| item.get("created_at"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);

        let (salary_min, salary_max, currency) = extract_pinpoint_compensation(item, desc, title);
        let remote = is_remote || detect_remote(&location, title, snippet.as_deref());
        let country = infer_country(&location, &company.country);
        let employment_type = item
            .get("employment_type")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());

        out.push(finalize_record(JobRecord {
            title: title.to_string(),
            company: company.name.clone(),
            location,
            salary_min,
            salary_max,
            currency,
            remote,
            posted,
            apply_url,
            source: source.clone(),
            country,
            snippet,
            tier: JobTier::Ats,
            score: 0.0,
            work_mode: if workplace_type.is_empty() {
                None
            } else {
                Some(workplace_type.to_ascii_lowercase())
            },
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type,
        }));
    }
    Ok(out)
}

/// Parses JOIN.com public careers JSON or `schema.org/JobPosting` JSON-LD feed.
pub fn parse_join_careers(company: &AtsCompany, body: &str) -> JobResult<Vec<JobRecord>> {
    wave_b2::parse_join(company, body)
}

fn format_location_value(loc: Option<&Value>) -> String {
    match loc {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Object(map)) => {
            if let Some(name) = map.get("name").and_then(Value::as_str)
                && !name.trim().is_empty()
            {
                return name.trim().to_string();
            }
            let city = map.get("city").and_then(Value::as_str).unwrap_or("").trim();
            let region = map
                .get("state")
                .or_else(|| map.get("province"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let country = map
                .get("country")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            [city, region, country]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        }
        _ => String::new(),
    }
}

fn extract_pinpoint_compensation(
    item: &Value,
    desc: &str,
    title: &str,
) -> (Option<u64>, Option<u64>, Option<String>) {
    if let Some(comp) = item.get("compensation") {
        if let Some(s) = comp.as_str()
            && let Some(parsed) = parse_salary(s)
        {
            return (parsed.min, parsed.max, Some(parsed.currency));
        }
        if let Some(obj) = comp.as_object() {
            let min = obj.get("minimum").and_then(Value::as_u64);
            let max = obj.get("maximum").and_then(Value::as_u64);
            let cur = obj
                .get("currency")
                .and_then(Value::as_str)
                .map(|c| c.to_ascii_uppercase());
            if min.is_some() || max.is_some() {
                return (min, max, cur);
            }
        }
    }
    let parsed = parse_salary(desc).or_else(|| parse_salary(title));
    (
        parsed.as_ref().and_then(|s| s.min),
        parsed.as_ref().and_then(|s| s.max),
        parsed.map(|s| s.currency),
    )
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
    fn url_builders_produce_canonical_endpoints() {
        assert_eq!(
            build_workable_xml_url("acme"),
            "https://apply.workable.com/acme/jobs.xml"
        );
        assert_eq!(
            build_bamboohr_url("acme"),
            "https://acme.bamboohr.com/careers/list"
        );
        assert_eq!(
            build_pinpoint_url("acme"),
            "https://acme.pinpointhq.com/jobs.json"
        );
        assert_eq!(build_join_url("acme"), "https://join.com/companies/acme");
        assert_eq!(
            build_tier1_ext_url(Tier1ExtKind::BambooHr, "beta"),
            "https://beta.bamboohr.com/careers/list"
        );
    }

    #[test]
    fn workable_xml_parses_job_entries_and_rejects_dtd() {
        let company = mock_company("acme", "Acme", "US", "https://apply.workable.com/acme");
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <source>
          <job>
            <title><![CDATA[Senior Rust Engineer]]></title>
            <shortcode>ABC123</shortcode>
            <city>Berlin</city>
            <country>Germany</country>
            <remote>true</remote>
            <description><![CDATA[<p>Build fast APIs. $140k - $180k</p>]]></description>
            <pubDate>2026-12-01</pubDate>
          </job>
        </source>"#;
        let jobs = parse_workable_xml(&company, xml).expect("workable xml parse");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Senior Rust Engineer");
        assert_eq!(
            jobs[0].apply_url,
            "https://apply.workable.com/acme/j/ABC123/"
        );
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].country, "DE");
        assert_eq!(jobs[0].salary_min, Some(140_000));
        assert_eq!(jobs[0].salary_max, Some(180_000));

        let dtd = r#"<!DOCTYPE foo [<!ENTITY xxe "boom">]><source></source>"#;
        assert!(parse_workable_xml(&company, dtd).is_err());

        let custom_entity = r#"<source><job><title>&evil;</title></job></source>"#;
        assert!(parse_workable_xml(&company, custom_entity).is_err());

        let mut deep = String::new();
        for i in 0..17 {
            deep.push_str(&format!("<d{i}>"));
        }
        deep.push('x');
        for i in (0..17).rev() {
            deep.push_str(&format!("</d{i}>"));
        }
        assert!(parse_workable_xml(&company, &deep).is_err());
    }

    #[test]
    fn bamboohr_parses_careers_list_fixture() {
        let company = mock_company("acme", "Acme", "US", "https://acme.bamboohr.com/careers");
        let body = r#"{
            "result": [
                {
                    "id": "42",
                    "jobOpeningName": "Platform Engineer",
                    "employmentStatusLabel": "Full-Time",
                    "isRemote": true,
                    "location": { "city": "Austin", "state": "TX", "country": "United States" },
                    "datePosted": "2026-12-10",
                    "compensation": "$150,000 - $175,000"
                }
            ]
        }"#;
        let jobs = parse_bamboohr_careers(&company, body).expect("bamboohr parse");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Platform Engineer");
        assert_eq!(jobs[0].apply_url, "https://acme.bamboohr.com/careers/42");
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].country, "US");
        assert_eq!(jobs[0].salary_min, Some(150_000));
        assert_eq!(jobs[0].salary_max, Some(175_000));
    }

    #[test]
    fn pinpoint_parses_jobs_json_fixture() {
        let company = mock_company("acme", "Acme", "UK", "https://acme.pinpointhq.com");
        let body = r#"{
            "data": [
                {
                    "title": "Staff ML Engineer",
                    "url": "https://acme.pinpointhq.com/en/postings/123",
                    "workplace_type": "remote",
                    "employment_type": "full_time",
                    "location": { "name": "London, UK" },
                    "compensation": { "minimum": 120000, "maximum": 145000, "currency": "gbp" },
                    "description": "<p>Python and PyTorch systems.</p>",
                    "published_at": "2026-12-05T12:00:00Z"
                }
            ]
        }"#;
        let jobs = parse_pinpoint_jobs(&company, body).expect("pinpoint parse");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Staff ML Engineer");
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].currency.as_deref(), Some("GBP"));
        assert_eq!(jobs[0].salary_min, Some(120_000));
        assert_eq!(jobs[0].salary_max, Some(145_000));
    }

    #[test]
    fn join_parses_jsonld_fixture() {
        let company = mock_company("acme", "Acme", "DE", "https://join.com/companies/acme");
        let html = r#"<html><head><script type="application/ld+json">
        {
            "@context": "https://schema.org/",
            "@type": "JobPosting",
            "title": "Backend Rust Developer",
            "hiringOrganization": { "name": "Acme" },
            "jobLocationType": "TELECOMMUTE",
            "datePosted": "2026-12-02",
            "url": "https://join.com/companies/acme/999-backend-rust",
            "description": "<p>Remote role in Berlin.</p>"
        }
        </script></head></html>"#;
        let jobs = parse_join_careers(&company, html).expect("join parse");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Backend Rust Developer");
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].source, "join:acme");
    }
}

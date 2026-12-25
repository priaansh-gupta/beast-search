#![forbid(unsafe_code)]
//! Generic runner and multi-format parser for zero-key public job sources
//! cataloged in [`crate::ats::freehire`]. Licensed under `AGPL-3.0-only` as
//! part of Beast Search.

use std::sync::LazyLock;

use bs_core::traits::{FetchRequest, Fetcher, HttpMethod};
use regex::Regex;
use serde_json::Value;

use crate::ats::parsers_b::{extract_xml_tag, split_xml_blocks};
use crate::facets::enrich_job_facets;
use crate::jsonld::extract_jsonld_jobs;
use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{JobRecord, JobTier};

static NEXT_DATA_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<script[^>]*id\s*=\s*["']__NEXT_DATA__["'][^>]*>(.*?)</script>"#)
        .expect("valid __NEXT_DATA__ regex")
});

static ANCHOR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<a[^>]+href\s*=\s*["']([^"'#]+)["'][^>]*>(.*?)</a>"#)
        .expect("valid anchor regex")
});

static TAG_STRIP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<[^>]+>").expect("valid tag strip regex"));

/// Candidate JSON keys commonly holding an array of job objects.
const JSON_JOB_ARRAY_KEYS: &[&str] = &[
    "jobs",
    "data",
    "results",
    "items",
    "postings",
    "offers",
    "vacancies",
    "list",
    "records",
];

/// Supported response formats in the freehire zero-key source catalogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FreehireFormat {
    JsonApi,
    GraphQl,
    XmlFeed,
    RssFeed,
    Sitemap,
    JsonLd,
    NextData,
    StaticHtml,
}

impl FreehireFormat {
    /// Parses a catalog format string (case-insensitive) into a [`FreehireFormat`].
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "jsonapi" | "json_api" | "json-api" | "json" => Some(Self::JsonApi),
            "graphql" | "graph_ql" | "graph-ql" | "gql" => Some(Self::GraphQl),
            "xmlfeed" | "xml_feed" | "xml-feed" | "xml" => Some(Self::XmlFeed),
            "rssfeed" | "rss_feed" | "rss-feed" | "rss" | "atom" => Some(Self::RssFeed),
            "sitemap" => Some(Self::Sitemap),
            "jsonld" | "json_ld" | "json-ld" => Some(Self::JsonLd),
            "nextdata" | "next_data" | "next-data" | "__next_data__" => Some(Self::NextData),
            "statichtml" | "static_html" | "static-html" | "html" => Some(Self::StaticHtml),
            _ => None,
        }
    }

    /// Canonical format label matching the catalog tuple strings.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::JsonApi => "JsonApi",
            Self::GraphQl => "GraphQl",
            Self::XmlFeed => "XmlFeed",
            Self::RssFeed => "RssFeed",
            Self::Sitemap => "Sitemap",
            Self::JsonLd => "JsonLd",
            Self::NextData => "NextData",
            Self::StaticHtml => "StaticHtml",
        }
    }
}

/// Typed specification for a single freehire catalog source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreehireSourceSpec<'a> {
    pub name: &'a str,
    pub format: FreehireFormat,
    pub method: &'a str,
    pub endpoint_template: &'a str,
    pub notes: &'a str,
}

impl<'a> FreehireSourceSpec<'a> {
    /// Converts a catalog tuple `(name, format, method, endpoint_or_url_template, notes)`
    /// into a [`FreehireSourceSpec`], returning `None` if the format is unrecognized.
    #[must_use]
    pub fn from_entry(entry: (&'a str, &'a str, &'a str, &'a str, &'a str)) -> Option<Self> {
        let format = FreehireFormat::parse(entry.1)?;
        Some(Self {
            name: entry.0,
            format,
            method: entry.2,
            endpoint_template: entry.3,
            notes: entry.4,
        })
    }
}

/// Query parameters used to expand endpoint templates and bound results.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FreehireQuery {
    pub query: Option<String>,
    pub company_slug: Option<String>,
    pub location: Option<String>,
    pub limit: Option<usize>,
}

fn percent_encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(&mut out, "%{byte:02X}");
        }
    }
    out
}

fn sanitize_company_slug(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect()
}

/// Expands common `{placeholder}` tokens in a catalog endpoint or URL template.
#[must_use]
pub fn expand_endpoint_template(template: &str, query: &FreehireQuery) -> String {
    let q = percent_encode_component(query.query.as_deref().unwrap_or(""));
    let slug = sanitize_company_slug(query.company_slug.as_deref().unwrap_or(""));
    let loc = percent_encode_component(query.location.as_deref().unwrap_or(""));
    let limit = query.limit.unwrap_or(25).to_string();

    template
        .replace("{query}", &q)
        .replace("{q}", &q)
        .replace("{keyword}", &q)
        .replace("{keywords}", &q)
        .replace("{company}", &slug)
        .replace("{company_slug}", &slug)
        .replace("{slug}", &slug)
        .replace("{board}", &slug)
        .replace("{tenant}", &slug)
        .replace("{location}", &loc)
        .replace("{loc}", &loc)
        .replace("{limit}", &limit)
}

/// Parses a raw HTTP response body for `spec` into enriched [`JobRecord`] values.
#[must_use]
pub fn parse_source_response(
    spec: &FreehireSourceSpec<'_>,
    body: &str,
    base_url: &str,
) -> Vec<JobRecord> {
    let source_name = format!("freehire:{}", spec.name);
    let mut records = match spec.format {
        FreehireFormat::JsonApi | FreehireFormat::GraphQl => {
            parse_json_jobs(body, base_url, &source_name)
        }
        FreehireFormat::XmlFeed | FreehireFormat::RssFeed => {
            parse_xml_jobs(body, base_url, &source_name)
        }
        FreehireFormat::Sitemap => parse_sitemap_jobs(body, base_url, &source_name),
        FreehireFormat::JsonLd => extract_jsonld_jobs(body, base_url, &source_name),
        FreehireFormat::NextData => parse_next_data_jobs(body, base_url, &source_name),
        FreehireFormat::StaticHtml => parse_static_html_jobs(body, base_url, &source_name),
    };

    for record in &mut records {
        enrich_job_facets(record);
    }
    records
}

/// Executes a single freehire source request using `fetcher` and parses the response.
pub async fn execute_source(
    spec: &FreehireSourceSpec<'_>,
    fetcher: &dyn Fetcher,
    query: &FreehireQuery,
) -> Result<Vec<JobRecord>, String> {
    let url = expand_endpoint_template(spec.endpoint_template, query);
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(format!(
            "freehire source '{}' has non-HTTP endpoint after expansion: {url}",
            spec.name
        ));
    }

    let is_post = spec.method.trim().eq_ignore_ascii_case("post");
    let req = if is_post {
        let payload = serde_json::json!({
            "query": query.query.as_deref().unwrap_or(""),
            "location": query.location.as_deref().unwrap_or(""),
            "limit": query.limit.unwrap_or(25),
        });
        FetchRequest {
            url: url.clone(),
            method: HttpMethod::Post,
            content_type: Some("application/json".to_string()),
            body: Some(payload.to_string().into_bytes()),
            solve_challenges: false,
            allow_fallbacks: false,
            timeout_ms: 15_000,
            ..FetchRequest::default()
        }
    } else {
        FetchRequest {
            solve_challenges: false,
            allow_fallbacks: false,
            timeout_ms: 15_000,
            ..FetchRequest::get(url.clone())
        }
    };

    let resp = fetcher
        .fetch(req)
        .await
        .map_err(|e| format!("freehire source '{}' fetch failed: {e}", spec.name))?;

    if resp.status >= 400 {
        return Err(format!(
            "freehire source '{}' returned HTTP {}",
            spec.name, resp.status
        ));
    }

    let body = String::from_utf8_lossy(&resp.body);
    let mut records = parse_source_response(spec, &body, &url);
    if let Some(limit) = query.limit {
        records.truncate(limit);
    }
    Ok(records)
}

fn parse_json_jobs(body: &str, base_url: &str, source_name: &str) -> Vec<JobRecord> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    parse_json_value(&value, base_url, source_name)
}

fn parse_json_value(value: &Value, base_url: &str, source_name: &str) -> Vec<JobRecord> {
    let mut items = Vec::new();
    discover_job_array(value, 0, &mut items);
    items
        .into_iter()
        .filter_map(|item| map_json_job(item, base_url, source_name))
        .collect()
}

fn discover_job_array<'a>(value: &'a Value, depth: usize, out: &mut Vec<&'a Value>) {
    if depth > 6 {
        return;
    }
    match value {
        Value::Array(arr) => {
            if arr.iter().any(looks_like_job_object) {
                for item in arr {
                    if item.is_object() {
                        out.push(item);
                    }
                }
            }
        }
        Value::Object(map) => {
            for key in JSON_JOB_ARRAY_KEYS {
                if let Some(child) = map.get(*key) {
                    let before = out.len();
                    discover_job_array(child, depth + 1, out);
                    if out.len() > before {
                        return;
                    }
                }
            }
            for child in map.values() {
                if matches!(child, Value::Object(_) | Value::Array(_)) {
                    let before = out.len();
                    discover_job_array(child, depth + 1, out);
                    if out.len() > before {
                        return;
                    }
                }
            }
        }
        _ => {}
    }
}

fn looks_like_job_object(value: &Value) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    map.contains_key("title")
        || map.contains_key("name")
        || map.contains_key("position")
        || map.contains_key("role")
        || map.contains_key("jobTitle")
}

fn first_str<'a>(map: &'a serde_json::Map<String, Value>, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(s) = map.get(*key).and_then(Value::as_str) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

fn map_json_job(value: &Value, base_url: &str, source_name: &str) -> Option<JobRecord> {
    let map = value.as_object()?;
    let title = first_str(map, &["title", "jobTitle", "name", "position", "role"])?.to_string();

    let raw_url = first_str(
        map,
        &[
            "url",
            "apply_url",
            "applyUrl",
            "absolute_url",
            "careers_url",
            "link",
            "href",
        ],
    );
    let apply_url = match raw_url {
        Some(u) => resolve_url(base_url, u),
        None => {
            let id = map.get("id").and_then(|v| match v {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            });
            match id {
                Some(id) if !base_url.is_empty() => {
                    format!("{}/{}", base_url.trim_end_matches('/'), id)
                }
                _ => base_url.to_string(),
            }
        }
    };

    let company = first_str(
        map,
        &["company", "company_name", "companyName", "organization"],
    )
    .or_else(|| {
        map.get("company")
            .and_then(Value::as_object)
            .and_then(|c| first_str(c, &["name", "title"]))
    })
    .unwrap_or("")
    .to_string();

    let location = first_str(
        map,
        &[
            "location",
            "location_name",
            "locationName",
            "city",
            "region",
        ],
    )
    .or_else(|| {
        map.get("location")
            .and_then(Value::as_object)
            .and_then(|l| first_str(l, &["name", "city", "text"]))
    })
    .unwrap_or("")
    .to_string();

    let raw_desc = first_str(
        map,
        &["description", "summary", "snippet", "content", "body"],
    )
    .unwrap_or("");
    let snippet = if raw_desc.is_empty() {
        None
    } else {
        strip_html_snippet(raw_desc, 240)
    };

    let salary_text = first_str(
        map,
        &["salary", "compensation", "salary_range", "salaryRange"],
    )
    .unwrap_or(raw_desc);
    let salary = parse_salary(salary_text).or_else(|| parse_salary(&title));

    let remote_flag = map.get("remote").and_then(Value::as_bool).unwrap_or(false)
        || map
            .get("is_remote")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let remote = remote_flag || detect_remote(&location, &title, snippet.as_deref());

    let posted = first_str(
        map,
        &[
            "posted_at",
            "postedAt",
            "published_at",
            "publishedAt",
            "datePosted",
            "created_at",
            "createdAt",
            "date",
        ],
    )
    .map(ToOwned::to_owned);

    let country = first_str(map, &["country_code", "countryCode", "country"])
        .map(|c| c.to_ascii_uppercase())
        .unwrap_or_else(|| infer_country(&location, "GLOBAL"));

    Some(JobRecord {
        title,
        company,
        location,
        salary_min: salary.as_ref().and_then(|s| s.min),
        salary_max: salary.as_ref().and_then(|s| s.max),
        currency: salary.map(|s| s.currency),
        remote,
        posted,
        apply_url,
        source: source_name.to_string(),
        country,
        snippet,
        tier: JobTier::Feed,
        score: 0.0,
        work_mode: None,
        seniority: None,
        category: None,
        skills: Vec::new(),
        employment_type: None,
    })
}

fn parse_xml_jobs(body: &str, base_url: &str, source_name: &str) -> Vec<JobRecord> {
    let mut blocks = split_xml_blocks(body, "job");
    if blocks.is_empty() {
        blocks = split_xml_blocks(body, "item");
    }
    if blocks.is_empty() {
        blocks = split_xml_blocks(body, "entry");
    }

    let mut out = Vec::with_capacity(blocks.len());
    for block in blocks {
        let Some(title) = extract_xml_tag(block, "title") else {
            continue;
        };
        let raw_url = extract_xml_tag(block, "url")
            .or_else(|| extract_xml_tag(block, "link"))
            .or_else(|| extract_xml_tag(block, "guid"));
        let apply_url = raw_url
            .as_deref()
            .map(|u| resolve_url(base_url, u))
            .unwrap_or_else(|| base_url.to_string());
        let company = extract_xml_tag(block, "company")
            .or_else(|| extract_xml_tag(block, "author"))
            .unwrap_or_default();
        let location = extract_xml_tag(block, "location")
            .or_else(|| extract_xml_tag(block, "city"))
            .unwrap_or_default();
        let posted = extract_xml_tag(block, "pubDate")
            .or_else(|| extract_xml_tag(block, "published"))
            .or_else(|| extract_xml_tag(block, "updated"))
            .or_else(|| extract_xml_tag(block, "date"));
        let desc = extract_xml_tag(block, "description")
            .or_else(|| extract_xml_tag(block, "summary"))
            .or_else(|| extract_xml_tag(block, "content"))
            .unwrap_or_default();
        let snippet = if desc.is_empty() {
            None
        } else {
            strip_html_snippet(&desc, 240)
        };
        let salary = parse_salary(&desc).or_else(|| parse_salary(&title));
        let remote = detect_remote(&location, &title, snippet.as_deref());
        let country = infer_country(&location, "GLOBAL");

        out.push(JobRecord {
            title,
            company,
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url,
            source: source_name.to_string(),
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
    out
}

fn parse_sitemap_jobs(body: &str, base_url: &str, source_name: &str) -> Vec<JobRecord> {
    let blocks = split_xml_blocks(body, "url");
    let mut out = Vec::with_capacity(blocks.len());
    for block in blocks {
        let Some(loc) = extract_xml_tag(block, "loc") else {
            continue;
        };
        let apply_url = resolve_url(base_url, &loc);
        let posted = extract_xml_tag(block, "lastmod");
        let title = title_from_url(&apply_url);
        let remote = detect_remote("", &title, None);
        out.push(JobRecord {
            title,
            company: String::new(),
            location: String::new(),
            salary_min: None,
            salary_max: None,
            currency: None,
            remote,
            posted,
            apply_url,
            source: source_name.to_string(),
            country: "GLOBAL".to_string(),
            snippet: None,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }
    out
}

fn parse_next_data_jobs(body: &str, base_url: &str, source_name: &str) -> Vec<JobRecord> {
    if let Some(caps) = NEXT_DATA_RE.captures(body)
        && let Some(json_str) = caps.get(1).map(|m| m.as_str().trim())
    {
        let jobs = parse_json_jobs(json_str, base_url, source_name);
        if !jobs.is_empty() {
            return jobs;
        }
    }
    let ld_jobs = extract_jsonld_jobs(body, base_url, source_name);
    if !ld_jobs.is_empty() {
        return ld_jobs;
    }
    parse_json_jobs(body, base_url, source_name)
}

fn parse_static_html_jobs(body: &str, base_url: &str, source_name: &str) -> Vec<JobRecord> {
    let ld_jobs = extract_jsonld_jobs(body, base_url, source_name);
    if !ld_jobs.is_empty() {
        return ld_jobs;
    }

    let mut out = Vec::new();
    for caps in ANCHOR_RE.captures_iter(body) {
        let Some(href) = caps.get(1).map(|m| m.as_str().trim()) else {
            continue;
        };
        let Some(raw_text) = caps.get(2).map(|m| m.as_str()) else {
            continue;
        };
        let text = TAG_STRIP_RE.replace_all(raw_text, " ");
        let title = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.len() < 4 || title.len() > 140 {
            continue;
        }
        let href_low = href.to_ascii_lowercase();
        let looks_like_job_link = href_low.contains("/job")
            || href_low.contains("/career")
            || href_low.contains("/position")
            || href_low.contains("/opening")
            || href_low.contains("/vacancy")
            || href_low.contains("/role");
        if !looks_like_job_link {
            continue;
        }
        let apply_url = resolve_url(base_url, href);
        let remote = detect_remote("", &title, None);
        out.push(JobRecord {
            title,
            company: String::new(),
            location: String::new(),
            salary_min: None,
            salary_max: None,
            currency: None,
            remote,
            posted: None,
            apply_url,
            source: source_name.to_string(),
            country: "GLOBAL".to_string(),
            snippet: None,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }
    out
}

fn resolve_url(base_url: &str, candidate: &str) -> String {
    let trimmed = candidate.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return trimmed.to_string();
    }
    if base_url.is_empty() {
        return trimmed.to_string();
    }
    if trimmed.starts_with('/') {
        let origin = base_url
            .find("://")
            .and_then(|scheme_pos| {
                let rest = &base_url[scheme_pos + 3..];
                rest.find('/').map(|idx| &base_url[..scheme_pos + 3 + idx])
            })
            .unwrap_or(base_url.trim_end_matches('/'));
        format!("{origin}{trimmed}")
    } else {
        format!("{}/{}", base_url.trim_end_matches('/'), trimmed)
    }
}

fn title_from_url(url: &str) -> String {
    let slug = url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("Job Listing");
    let cleaned = slug.replace(['-', '_'], " ");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Job Listing".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(name: &'static str, format: FreehireFormat) -> FreehireSourceSpec<'static> {
        FreehireSourceSpec {
            name,
            format,
            method: "GET",
            endpoint_template: "https://example.com/jobs?q={query}",
            notes: "",
        }
    }

    #[test]
    fn expands_endpoint_template_placeholders() {
        let q = FreehireQuery {
            query: Some("rust".to_string()),
            company_slug: Some("acme".to_string()),
            location: Some("Berlin".to_string()),
            limit: Some(10),
        };
        let url = expand_endpoint_template(
            "https://api.example.com/{company_slug}/jobs?q={query}&loc={location}&limit={limit}",
            &q,
        );
        assert_eq!(
            url,
            "https://api.example.com/acme/jobs?q=rust&loc=Berlin&limit=10"
        );
    }

    #[test]
    fn parses_json_api_jobs() {
        let body = r#"{
            "jobs": [
                {
                    "title": "Senior Rust Engineer",
                    "company": "Acme Corp",
                    "location": "Remote, US",
                    "url": "https://acme.example/jobs/1",
                    "description": "Build fast Rust services",
                    "posted_at": "2026-01-15"
                }
            ]
        }"#;
        let jobs = parse_source_response(
            &spec("acme", FreehireFormat::JsonApi),
            body,
            "https://acme.example",
        );
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Senior Rust Engineer");
        assert_eq!(jobs[0].company, "Acme Corp");
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].source, "freehire:acme");
    }

    #[test]
    fn parses_graphql_jobs() {
        let body = r#"{
            "data": {
                "postings": [
                    {
                        "jobTitle": "Backend Go Developer",
                        "companyName": "Beta",
                        "city": "London",
                        "applyUrl": "https://beta.example/jobs/2"
                    }
                ]
            }
        }"#;
        let jobs = parse_source_response(
            &spec("beta", FreehireFormat::GraphQl),
            body,
            "https://beta.example",
        );
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Backend Go Developer");
        assert_eq!(jobs[0].apply_url, "https://beta.example/jobs/2");
    }

    #[test]
    fn parses_xml_feed_jobs() {
        let body = r#"<jobs><job><title>Staff Rust Dev</title><company>Gamma</company><url>https://gamma.example/j/1</url><location>Remote</location></job></jobs>"#;
        let jobs = parse_source_response(
            &spec("gamma", FreehireFormat::XmlFeed),
            body,
            "https://gamma.example",
        );
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Staff Rust Dev");
        assert_eq!(jobs[0].company, "Gamma");
    }

    #[test]
    fn parses_rss_feed_jobs() {
        let body = r#"<rss><channel><item><title><![CDATA[Systems Engineer]]></title><link>https://delta.example/jobs/9</link><pubDate>Mon, 01 Jan 2026 00:00:00 GMT</pubDate><description>Rust and Linux</description></item></channel></rss>"#;
        let jobs = parse_source_response(
            &spec("delta", FreehireFormat::RssFeed),
            body,
            "https://delta.example",
        );
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Systems Engineer");
        assert_eq!(jobs[0].apply_url, "https://delta.example/jobs/9");
    }

    #[test]
    fn parses_sitemap_jobs() {
        let body = r#"<urlset><url><loc>https://eps.example/jobs/senior-rust-engineer</loc><lastmod>2026-02-01</lastmod></url></urlset>"#;
        let jobs = parse_source_response(
            &spec("eps", FreehireFormat::Sitemap),
            body,
            "https://eps.example",
        );
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "senior rust engineer");
        assert_eq!(jobs[0].posted.as_deref(), Some("2026-02-01"));
    }

    #[test]
    fn parses_jsonld_jobs() {
        let body = r#"<html><head><script type="application/ld+json">{"@context":"https://schema.org","@type":"JobPosting","title":"Platform Engineer","hiringOrganization":{"name":"Zeta"},"url":"https://zeta.example/jobs/3"}</script></head></html>"#;
        let jobs = parse_source_response(
            &spec("zeta", FreehireFormat::JsonLd),
            body,
            "https://zeta.example",
        );
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Platform Engineer");
        assert_eq!(jobs[0].company, "Zeta");
    }

    #[test]
    fn parses_next_data_jobs() {
        let body = r#"<html><body><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"jobs":[{"title":"Frontend Engineer","url":"/jobs/fe-1"}]}}}</script></body></html>"#;
        let jobs = parse_source_response(
            &spec("nextco", FreehireFormat::NextData),
            body,
            "https://nextco.example",
        );
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Frontend Engineer");
        assert_eq!(jobs[0].apply_url, "https://nextco.example/jobs/fe-1");
    }

    #[test]
    fn parses_static_html_job_links() {
        let body = r#"<html><body><a href="/about">About</a><a href="/jobs/42">Principal Security Engineer</a></body></html>"#;
        let jobs = parse_source_response(
            &spec("statco", FreehireFormat::StaticHtml),
            body,
            "https://statco.example",
        );
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Principal Security Engineer");
        assert_eq!(jobs[0].apply_url, "https://statco.example/jobs/42");
    }
}

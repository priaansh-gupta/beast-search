#![forbid(unsafe_code)]
// SPDX-License-Identifier: AGPL-3.0-only
// Ported from github.com/public ATS endpoint specifications — internal/ingest/sources/{n..s}*.go
//! Dedicated pure-Rust ATS/board parsers ported from freehire (`n`–`s` range).
//!
//! Each parser preserves the originating Go adapter's exact endpoint URL shape and
//! exact JSON/XML/HTML field names/paths, and calls [`crate::facets::enrich_job_facets`]
//! on every emitted [`JobRecord`].

use serde_json::Value;

use crate::facets::enrich_job_facets;
use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{JobRecord, JobTier};

/// Supported parser names in this module (`n`–`s` range).
pub const SUPPORTED_FH_N_S: &[&str] = &[
    "nodesk",
    "oracle",
    "orion",
    "ozon",
    "paylocity",
    "polymer",
    "powertofly",
    "quickin",
    "recruiterflow",
    "recrutei",
    "remotive",
    "remotli",
    "rippling",
    "rostelecom",
    "rwb",
    "sber",
    "scalis",
    "senior",
    "smartrecruiters",
    "solides",
    "solidjobs",
    "sourceflow",
    "spark",
    "speedrun",
];

/// Returns the list of ATS/board parser names supported by this module.
#[must_use]
pub fn supported_fh_n_s() -> &'static [&'static str] {
    SUPPORTED_FH_N_S
}

/// Dispatches a raw response body to the matching dedicated `n`–`s` parser.
#[must_use]
pub fn dispatch_fh_n_s(name: &str, body: &str, base: &str) -> Option<Vec<JobRecord>> {
    match name.trim().to_ascii_lowercase().as_str() {
        "nodesk" => Some(parse_nodesk(body, base)),
        "oracle" => Some(parse_oracle(body, base)),
        "orion" => Some(parse_orion(body, base)),
        "ozon" => Some(parse_ozon(body, base)),
        "paylocity" => Some(parse_paylocity(body, base)),
        "polymer" => Some(parse_polymer(body, base)),
        "powertofly" => Some(parse_powertofly(body, base)),
        "quickin" => Some(parse_quickin(body, base)),
        "recruiterflow" => Some(parse_recruiterflow(body, base)),
        "recrutei" => Some(parse_recrutei(body, base)),
        "remotive" => Some(parse_remotive(body, base)),
        "remotli" => Some(parse_remotli(body, base)),
        "rippling" => Some(parse_rippling(body, base)),
        "rostelecom" => Some(parse_rostelecom(body, base)),
        "rwb" => Some(parse_rwb(body, base)),
        "sber" => Some(parse_sber(body, base)),
        "scalis" => Some(parse_scalis(body, base)),
        "senior" => Some(parse_senior(body, base)),
        "smartrecruiters" => Some(parse_smartrecruiters(body, base)),
        "solides" => Some(parse_solides(body, base)),
        "solidjobs" => Some(parse_solidjobs(body, base)),
        "sourceflow" => Some(parse_sourceflow(body, base)),
        "spark" => Some(parse_spark(body, base)),
        "speedrun" => Some(parse_speedrun(body, base)),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_record(
    source: &str,
    title: &str,
    company: &str,
    location: &str,
    apply_url: &str,
    raw_desc: &str,
    posted: Option<String>,
    country_hint: &str,
    force_remote: Option<bool>,
    work_mode_hint: Option<&str>,
    employment_type_hint: Option<&str>,
) -> JobRecord {
    let snippet = strip_html_snippet(raw_desc, 240);
    let salary = parse_salary(raw_desc).or_else(|| parse_salary(title));
    let remote = force_remote.unwrap_or_else(|| detect_remote(location, title, snippet.as_deref()));
    let country = infer_country(location, country_hint);
    let mut rec = JobRecord {
        title: title.trim().to_string(),
        company: company.trim().to_string(),
        location: location.trim().to_string(),
        salary_min: salary.as_ref().and_then(|s| s.min),
        salary_max: salary.as_ref().and_then(|s| s.max),
        currency: salary.map(|s| s.currency),
        remote,
        posted,
        apply_url: apply_url.trim().to_string(),
        source: source.to_string(),
        country,
        snippet,
        tier: JobTier::Ats,
        score: 0.0,
        work_mode: work_mode_hint
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned),
        seniority: None,
        category: None,
        skills: Vec::new(),
        employment_type: employment_type_hint
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned),
    };
    enrich_job_facets(&mut rec);
    rec
}

fn non_empty(s: &str) -> Option<&str> {
    let t = s.trim();
    if t.is_empty() { None } else { Some(t) }
}

fn join_non_empty(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn val_str<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn val_id_string(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn bracket_slice<'a>(s: &'a str, key: &str, open: u8, close: u8) -> Option<&'a str> {
    let at = s.find(key)?;
    let bytes = s.as_bytes();
    let rel = bytes[at..].iter().position(|&b| b == open)?;
    let start = at + rel;
    let mut depth = 0usize;
    let mut in_str = false;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == open {
            depth += 1;
        } else if b == close {
            depth -= 1;
            if depth == 0 {
                return Some(&s[start..=i]);
            }
        }
        i += 1;
    }
    None
}

fn extract_xml_tag<'a>(block: &'a str, tag: &str) -> &'a str {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let Some(s) = block.find(&open).map(|i| i + open.len()) else {
        return "";
    };
    let Some(e) = block[s..].find(&close).map(|i| s + i) else {
        return "";
    };
    block[s..e].trim()
}

fn unescape_basic_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&rsquo;", "\u{2019}")
        .replace("&lsquo;", "\u{2018}")
        .replace("&ndash;", "\u{2013}")
        .replace("&mdash;", "\u{2014}")
}

fn map_employment_type(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "full time" | "full-time" | "fulltime" | "full_time" | "permanent" => Some("full_time"),
        "part time" | "part-time" | "parttime" | "part_time" => Some("part_time"),
        "contract" | "contractor" | "temporary" | "freelance" => Some("contract"),
        "internship" | "intern" => Some("internship"),
        _ => None,
    }
}

fn map_work_mode(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "remote" | "remoto" => Some("remote"),
        "hybrid" | "hibrido" => Some("hybrid"),
        "onsite" | "on_site" | "on-site" | "in_person" | "presencial" => Some("onsite"),
        _ => None,
    }
}

/// Parses NoDesk RSS XML (`https://nodesk.co/remote-jobs/index.xml`).
#[must_use]
pub fn parse_nodesk(body: &str, _base: &str) -> Vec<JobRecord> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("<item>") {
        let after = &rest[start + 6..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let block = &after[..end];
        rest = &after[end + 7..];

        let raw_title = unescape_basic_xml(extract_xml_tag(block, "title"));
        let guid = extract_xml_tag(block, "guid");
        let link = extract_xml_tag(block, "link");
        let pub_date = non_empty(extract_xml_tag(block, "pubDate")).map(ToOwned::to_owned);
        let desc = unescape_basic_xml(extract_xml_tag(block, "description"));

        if guid.is_empty() {
            continue;
        }
        let Some((title, company)) = raw_title.split_once(" at ") else {
            continue;
        };
        if company.trim().is_empty() {
            continue;
        }
        out.push(build_record(
            "nodesk",
            title,
            company,
            "Remote",
            if link.is_empty() { guid } else { link },
            &desc,
            pub_date,
            "GLOBAL",
            Some(true),
            Some("remote"),
            None,
        ));
    }
    out
}

/// Parses Oracle Recruiting Cloud JSON (`https://{host}/hcmRestApi/resources/latest/recruitingCEJobRequisitions`).
#[must_use]
pub fn parse_oracle(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val
        .get("items")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|p| p.get("requisitionList"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let (host, site) = base
        .trim_end_matches('/')
        .split_once('/')
        .unwrap_or((base, "CX_1"));
    items
        .iter()
        .filter_map(|r| {
            let id = val_id_string(r, "Id");
            let title = val_str(r, "Title");
            if id.is_empty() || title.is_empty() {
                return None;
            }
            let location = val_str(r, "PrimaryLocation");
            let wp = val_str(r, "WorkplaceTypeCode");
            let posted = non_empty(val_str(r, "PostedDate")).map(ToOwned::to_owned);
            let url = format!("https://{host}/hcmUI/CandidateExperience/en/sites/{site}/job/{id}");
            let wm = map_work_mode(wp);
            Some(build_record(
                "oracle",
                title,
                host,
                location,
                &url,
                "",
                posted,
                "GLOBAL",
                if wm == Some("remote") {
                    Some(true)
                } else {
                    None
                },
                wm,
                None,
            ))
        })
        .collect()
}

/// Parses Orion Group JSON (`https://www.orionjobs.com/api/recruitment/job/data/?folder=uk&hasexpired=false&page={page}`).
#[must_use]
pub fn parse_orion(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            let id = it.get("id").and_then(Value::as_i64).unwrap_or(0);
            let title = it
                .get("title")
                .and_then(|v| v.get("value"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if id == 0 || title.trim().is_empty() {
                return None;
            }
            let rel_url = val_str(it, "url");
            let url = format!("https://www.orionjobs.com{rel_url}");
            let location = it
                .get("locationtext")
                .and_then(|v| v.get("value"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let desc = it
                .get("description")
                .and_then(|v| v.get("value"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let posted = it
                .get("postdate")
                .and_then(|v| v.get("value"))
                .and_then(Value::as_str)
                .and_then(non_empty)
                .map(ToOwned::to_owned);
            let emp = it
                .get("employment_type")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|v| v.get("value"))
                .and_then(Value::as_str)
                .and_then(map_employment_type);
            Some(build_record(
                "orion",
                title,
                "Orion Group",
                location,
                &url,
                desc,
                posted,
                "GB",
                None,
                None,
                emp,
            ))
        })
        .collect()
}

/// Parses Ozon list JSON (`https://job-api.ozon.ru/v2/vacancy?page={page}&limit=50`).
#[must_use]
pub fn parse_ozon(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            if val_str(it, "vacancyType") != "external_vacancy" {
                return None;
            }
            let hhid = val_id_string(it, "hhId");
            let title = val_str(it, "title");
            if hhid.is_empty() || title.is_empty() {
                return None;
            }
            let city = val_str(it, "city");
            let work_format = it
                .get("workFormat")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let slug = val_str(it, "slug");
            let url = if slug.is_empty() {
                format!("https://career.ozon.ru/vacancy/{hhid}/")
            } else {
                format!("https://career.ozon.ru/vacancy/{slug}/")
            };
            let desc = val_str(it, "descr");
            let posted = non_empty(val_str(it, "publishedAt")).map(ToOwned::to_owned);
            let is_rem = work_format.to_ascii_lowercase().contains("remot")
                || work_format.to_lowercase().contains("удал");
            Some(build_record(
                "ozon",
                title,
                "Ozon",
                city,
                &url,
                desc,
                posted,
                "RU",
                if is_rem { Some(true) } else { None },
                None,
                None,
            ))
        })
        .collect()
}

/// Parses Paylocity listing HTML or JSON (`https://recruiting.paylocity.com/Recruiting/Jobs/All/{guid}`).
#[must_use]
pub fn parse_paylocity(body: &str, base: &str) -> Vec<JobRecord> {
    let json_slice = if body.trim_start().starts_with('[') || body.trim_start().starts_with('{') {
        body
    } else if let Some(arr) = bracket_slice(body, "\"Jobs\":", b'[', b']') {
        arr
    } else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(json_slice) else {
        return Vec::new();
    };
    let items = if let Some(arr) = val.as_array() {
        arr
    } else if let Some(arr) = val.get("Jobs").and_then(Value::as_array) {
        arr
    } else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|b| {
            let id = val_id_string(b, "JobId");
            let title = val_str(b, "JobTitle");
            if id.is_empty() || id == "0" || title.is_empty() {
                return None;
            }
            let loc = val_str(b, "LocationName");
            let posted = non_empty(val_str(b, "PublishedDate")).map(ToOwned::to_owned);
            let is_remote = b.get("IsRemote").and_then(Value::as_bool).unwrap_or(false);
            let remote_type = b
                .get("IndeedRemoteType")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let wm = match (is_remote, remote_type) {
                (true, 2) => Some("hybrid"),
                (true, _) => Some("remote"),
                _ => None,
            };
            let country = b
                .get("JobLocation")
                .and_then(|jl| jl.get("Country"))
                .and_then(Value::as_str)
                .unwrap_or("US");
            let url = format!("https://recruiting.paylocity.com/Recruiting/Jobs/Details/{id}");
            Some(build_record(
                "paylocity",
                title,
                base,
                loc,
                &url,
                "",
                posted,
                country,
                if wm == Some("remote") {
                    Some(true)
                } else {
                    None
                },
                wm,
                None,
            ))
        })
        .collect()
}

/// Parses Polymer JSON (`https://api.polymer.co/v1/hire/organizations/{board}/jobs?page={page}`).
#[must_use]
pub fn parse_polymer(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    let board = base.trim().to_ascii_lowercase();
    items
        .iter()
        .filter_map(|p| {
            let id = val_id_string(p, "id");
            let title = val_str(p, "title");
            if id.is_empty() || id == "0" || title.is_empty() {
                return None;
            }
            let loc = join_non_empty(&[
                val_str(p, "city"),
                val_str(p, "state_region"),
                val_str(p, "country"),
            ]);
            let company = non_empty(val_str(p, "organization_name")).unwrap_or(base);
            let posted = non_empty(val_str(p, "published_at")).map(ToOwned::to_owned);
            let rem_pretty = val_str(p, "remoteness_pretty");
            let wm = if rem_pretty.to_ascii_lowercase().contains("remote") {
                Some("remote")
            } else if rem_pretty.to_ascii_lowercase().contains("hybrid") {
                Some("hybrid")
            } else {
                None
            };
            let url = format!("https://jobs.polymer.co/{board}/{id}");
            Some(build_record(
                "polymer",
                title,
                company,
                &loc,
                &url,
                "",
                posted,
                non_empty(val_str(p, "country")).unwrap_or("GLOBAL"),
                if wm == Some("remote") {
                    Some(true)
                } else {
                    None
                },
                wm,
                None,
            ))
        })
        .collect()
}

/// Parses PowerToFly JSON (`https://powertofly.com/api/v1/jobs/?page={page}`).
#[must_use]
pub fn parse_powertofly(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|p| {
            let id = val_id_string(p, "id");
            let company = p
                .get("company")
                .and_then(|c| c.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if id.is_empty() || id == "0" || company.is_empty() {
                return None;
            }
            let title = val_str(p, "title");
            let desc = val_str(p, "description");
            let loc_mode = val_str(p, "location");
            let city = p
                .get("city")
                .and_then(|c| c.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let state = p
                .get("state")
                .and_then(|c| c.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let country = p
                .get("country")
                .and_then(|c| c.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let mut location = join_non_empty(&[city, state, country]);
            if location.is_empty() {
                location = p
                    .get("location_regions")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
            }
            let wm = map_work_mode(loc_mode);
            let emp = map_employment_type(val_str(p, "employment_type"));
            let url = format!("https://powertofly.com/jobs/detail/{id}");
            Some(build_record(
                "powertofly",
                title,
                company,
                &location,
                &url,
                desc,
                None,
                "GLOBAL",
                if wm == Some("remote") {
                    Some(true)
                } else {
                    None
                },
                wm,
                emp,
            ))
        })
        .collect()
}

/// Parses Quickin JSON (`https://api.quickin.io/public/{accountID}/jobs?page={page}&limit=100`).
#[must_use]
pub fn parse_quickin(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(docs) = val.get("docs").and_then(Value::as_array) else {
        return Vec::new();
    };
    docs.iter()
        .filter_map(|p| {
            if val_str(p, "publicate") != "published" {
                return None;
            }
            let id = val_str(p, "_id");
            if id.is_empty() {
                return None;
            }
            let title = val_str(p, "title");
            let desc = format!(
                "{}\n\n{}",
                val_str(p, "description"),
                val_str(p, "requirements")
            );
            let loc = join_non_empty(&[
                val_str(p, "city"),
                val_str(p, "region"),
                val_str(p, "country"),
            ]);
            let wm = map_work_mode(val_str(p, "workplace_type"));
            let career_url = val_str(p, "career_url");
            let url = if career_url.is_empty() {
                format!("https://jobs.quickin.io/{base}/jobs/{id}")
            } else {
                career_url.to_string()
            };
            let posted = non_empty(val_str(p, "created_at")).map(ToOwned::to_owned);
            Some(build_record(
                "quickin",
                title,
                base,
                &loc,
                &url,
                &desc,
                posted,
                non_empty(val_str(p, "country")).unwrap_or("BR"),
                if wm == Some("remote") {
                    Some(true)
                } else {
                    None
                },
                wm,
                None,
            ))
        })
        .collect()
}

/// Parses RecruiterFlow `window.jobsList` HTML or JSON (`https://recruiterflow.com/{board}/jobs`).
#[must_use]
pub fn parse_recruiterflow(body: &str, base: &str) -> Vec<JobRecord> {
    let json_slice = if body.trim_start().starts_with('{') {
        body
    } else if let Some(obj) = bracket_slice(body, "window.jobsList = ", b'{', b'}') {
        obj
    } else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(json_slice) else {
        return Vec::new();
    };
    let Some(depts) = val.get("department").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for pair in depts {
        let Some(items) = pair.get(1).and_then(Value::as_array) else {
            continue;
        };
        for it in items {
            let id = val_id_string(it, "job_id");
            let title = val_str(it, "job_name");
            if id.is_empty() || title.is_empty() {
                continue;
            }
            let apply_link = val_str(it, "apply_link");
            let url = format!("https://recruiterflow.com/{apply_link}");
            let loc = val_str(it, "details");
            let wm = map_work_mode(val_str(it, "remote_type"));
            let emp = map_employment_type(val_str(it, "employment_type"));
            let posted = non_empty(val_str(it, "last_opened")).map(ToOwned::to_owned);
            out.push(build_record(
                "recruiterflow",
                title,
                base,
                loc,
                &url,
                "",
                posted,
                "GLOBAL",
                if wm == Some("remote") {
                    Some(true)
                } else {
                    None
                },
                wm,
                emp,
            ));
        }
    }
    out
}

/// Parses Recrutei JSON (`POST https://api.recrutei.com.br/api/v2/vacancies/per-departments/{board}`).
#[must_use]
pub fn parse_recrutei(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(depts) = val
        .get("data")
        .and_then(|d| d.get("vacancies"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for dept in depts {
        let Some(items) = dept.get("items").and_then(Value::as_array) else {
            continue;
        };
        for it in items {
            let id = val_id_string(it, "id");
            let title = val_str(it, "title");
            if id.is_empty() || title.is_empty() {
                continue;
            }
            let company = non_empty(val_str(it, "company_name")).unwrap_or(base);
            let loc = match it.get("location") {
                Some(Value::Array(arr)) => arr
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
                Some(Value::String(s)) if !s.is_empty() && s != "Não informado" => s.clone(),
                _ => String::new(),
            };
            let url = val_str(it, "public_link");
            let emp = map_employment_type(val_str(it, "regime"));
            out.push(build_record(
                "recrutei", title, company, &loc, url, "", None, "BR", None, None, emp,
            ));
        }
    }
    out
}

/// Parses Remotive JSON (`https://remotive.com/api/remote-jobs`).
#[must_use]
pub fn parse_remotive(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    jobs.iter()
        .filter_map(|p| {
            let id = val_id_string(p, "id");
            let company = val_str(p, "company_name");
            if id.is_empty() || id == "0" || company.is_empty() {
                return None;
            }
            let title = val_str(p, "title");
            let url = val_str(p, "url");
            let loc = val_str(p, "candidate_required_location");
            let desc = val_str(p, "description");
            let posted = non_empty(val_str(p, "publication_date")).map(ToOwned::to_owned);
            Some(build_record(
                "remotive",
                title,
                company,
                loc,
                url,
                desc,
                posted,
                "GLOBAL",
                Some(true),
                Some("remote"),
                None,
            ))
        })
        .collect()
}

/// Parses Remotli JSON (`https://remotli.ch/api/jobs?page={page}`).
#[must_use]
pub fn parse_remotli(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    jobs.iter()
        .filter_map(|wrapper| {
            let p = wrapper.get("jobs").unwrap_or(wrapper);
            let id = val_id_string(p, "id");
            let company = val_str(p, "company");
            if id.is_empty() || id == "0" || company.is_empty() || val_str(p, "status") != "active"
            {
                return None;
            }
            let title = val_str(p, "title");
            let loc = val_str(p, "location");
            let desc = val_str(p, "description");
            let url = val_str(p, "applyUrl");
            let emp = map_employment_type(&val_str(p, "type").replace('-', "_"));
            let posted = non_empty(val_str(p, "publishedAt")).map(ToOwned::to_owned);
            Some(build_record(
                "remotli", title, company, loc, url, desc, posted, "CH", None, None, emp,
            ))
        })
        .collect()
}

/// Parses Rippling ATS board JSON (`https://ats.rippling.com/api/v1/board/{board}/jobs`).
#[must_use]
pub fn parse_rippling(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(postings) = val.as_array() else {
        return Vec::new();
    };
    postings
        .iter()
        .filter_map(|p| {
            let uuid = val_str(p, "uuid");
            let name = val_str(p, "name");
            if uuid.is_empty() || name.is_empty() {
                return None;
            }
            let url = val_str(p, "url");
            let loc = p
                .get("workLocation")
                .and_then(|wl| wl.get("label"))
                .and_then(Value::as_str)
                .unwrap_or("");
            Some(build_record(
                "rippling", name, base, loc, url, "", None, "US", None, None, None,
            ))
        })
        .collect()
}

/// Parses Rostelecom JSON (`https://job.rt.ru/backend/api/vacancies?page={page}&size=100`).
#[must_use]
pub fn parse_rostelecom(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(vacancies) = val.get("vacancies").and_then(Value::as_array) else {
        return Vec::new();
    };
    vacancies
        .iter()
        .filter_map(|v| {
            let id = val_id_string(v, "id");
            let name = val_str(v, "name");
            if id.is_empty() || id == "0" || name.trim().is_empty() {
                return None;
            }
            let city = v
                .get("city")
                .and_then(|c| c.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let desc = format!(
                "{}\n{}\n{}",
                val_str(v, "whatWeToDo"),
                val_str(v, "whatWeExpect"),
                val_str(v, "whatWeOffer")
            );
            let mut wm = None;
            let mut emp = None;
            if let Some(tags) = v.get("tags").and_then(Value::as_array) {
                for t in tags {
                    match t.get("id").and_then(Value::as_i64) {
                        Some(11) => wm = Some("hybrid"),
                        Some(3 | 10) => emp = Some("part_time"),
                        _ => {}
                    }
                }
            }
            let url = format!("https://job.rt.ru/vacancy/{id}");
            let mut rec = build_record(
                "rostelecom",
                name,
                "Rostelecom",
                city,
                &url,
                &desc,
                None,
                "RU",
                None,
                wm,
                emp,
            );
            if rec.salary_min.is_none() {
                rec.salary_min = v
                    .get("salaryFrom")
                    .and_then(Value::as_f64)
                    .map(|x| x as u64);
                rec.salary_max = v.get("salaryTo").and_then(Value::as_f64).map(|x| x as u64);
                if rec.salary_min.is_some() || rec.salary_max.is_some() {
                    rec.currency = Some("RUB".to_string());
                }
            }
            Some(rec)
        })
        .collect()
}

/// Parses Wildberries / RWB JSON (`https://career.rwb.ru/crm-api/api/v1/pub/vacancies?limit=50&offset=0`).
#[must_use]
pub fn parse_rwb(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val
        .get("data")
        .and_then(|d| d.get("items"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            let id = val_id_string(it, "id");
            let name = val_str(it, "name");
            if id.is_empty() || name.is_empty() {
                return None;
            }
            let city = val_str(it, "city_title");
            let emp_titles = it
                .get("employment_types")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|e| e.get("title").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let is_rem = emp_titles.to_ascii_lowercase().contains("remot")
                || emp_titles.to_lowercase().contains("удал");
            let url = format!("https://career.rwb.ru/vacancies/{id}");
            Some(build_record(
                "rwb",
                name,
                "Wildberries",
                city,
                &url,
                "",
                None,
                "RU",
                if is_rem { Some(true) } else { None },
                None,
                None,
            ))
        })
        .collect()
}

/// Parses Sber candidate API JSON (`https://rabota.sber.ru/public/app-candidate-public-api-gateway/api/v1/publications?skip=0&take=200`).
#[must_use]
pub fn parse_sber(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(vacs) = val
        .get("data")
        .and_then(|d| d.get("vacancies"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    vacs.iter()
        .filter_map(|v| {
            let title = val_str(v, "title");
            let internal_id = val_id_string(v, "internalId");
            if title.is_empty() || internal_id.is_empty() {
                return None;
            }
            let company = non_empty(val_str(v, "company")).unwrap_or("Sber");
            let city = val_str(v, "city");
            let posted = non_empty(val_str(v, "publicationDate")).map(ToOwned::to_owned);
            let desc = format!(
                "{}\n{}\n{}\n{}",
                val_str(v, "introduction"),
                val_str(v, "duties"),
                val_str(v, "requirements"),
                val_str(v, "conditions")
            );
            let url = format!("https://rabota.sber.ru/search/{internal_id}");
            Some(build_record(
                "sber", title, company, city, &url, &desc, posted, "RU", None, None, None,
            ))
        })
        .collect()
}

/// Parses Scalis Next.js RSC flight or JSON (`https://{board}.scalis.ai/jobs?page=1&limit=10&sortBy=SORT_BEST_MATCH`).
#[must_use]
pub fn parse_scalis(body: &str, base: &str) -> Vec<JobRecord> {
    let json_slice = if body.trim_start().starts_with('{') {
        body
    } else if let Some(obj) = bracket_slice(body, "\"initialData\":{\"results\"", b'{', b'}') {
        obj
    } else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(json_slice) else {
        return Vec::new();
    };
    let Some(results) = val.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    results
        .iter()
        .filter_map(|p| {
            let id = val_str(p, "id");
            if id.is_empty() {
                return None;
            }
            let title = val_str(p, "title");
            let loc = p
                .get("locations")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .map(|l| join_non_empty(&[val_str(l, "city"), val_str(l, "country")]))
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("; ")
                })
                .unwrap_or_default();
            let wm = map_work_mode(val_str(p, "workplace"));
            let emp = map_employment_type(val_str(p, "employment"));
            let posted = non_empty(val_str(p, "createdAt")).map(ToOwned::to_owned);
            let desc_html = val_str(p, "descriptionHtml");
            let desc = if !desc_html.is_empty() && !desc_html.starts_with('$') {
                desc_html
            } else {
                let d = val_str(p, "description");
                if d.starts_with('$') { "" } else { d }
            };
            let url = format!("https://{base}.scalis.ai/job/{id}");
            let mut rec = build_record(
                "scalis",
                title,
                base,
                &loc,
                &url,
                desc,
                posted,
                "US",
                if wm == Some("remote") {
                    Some(true)
                } else {
                    None
                },
                wm,
                emp,
            );
            if let Some(sal) = p.get("salary")
                && rec.salary_min.is_none()
            {
                rec.salary_min = sal.get("min").and_then(Value::as_u64);
                rec.salary_max = sal.get("max").and_then(Value::as_u64);
                rec.currency = non_empty(val_str(sal, "currency")).map(ToOwned::to_owned);
            }
            if let Some(sk) = p.get("skills").and_then(Value::as_array) {
                for s in sk.iter().filter_map(Value::as_str) {
                    if !rec
                        .skills
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(s))
                    {
                        rec.skills.push(s.to_string());
                    }
                }
            }
            Some(rec)
        })
        .collect()
}

/// Parses Senior Portal de Talentos search JSON (`POST .../careersmanagercandidate/queries/searchVacancies`).
#[must_use]
pub fn parse_senior(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(contents) = val.get("contents").and_then(Value::as_array) else {
        return Vec::new();
    };
    contents
        .iter()
        .filter_map(|c| {
            let v = c.get("vacancy")?;
            let id = val_str(v, "id");
            let title = val_str(v, "title");
            if id.is_empty() || title.is_empty() {
                return None;
            }
            let loc = v
                .get("localization")
                .map(|l| {
                    join_non_empty(&[
                        val_str(l, "city"),
                        val_str(l, "province"),
                        val_str(l, "country"),
                    ])
                })
                .unwrap_or_default();
            let models: Vec<&str> = v
                .get("jobModel")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let wm = if models.iter().any(|m| m.eq_ignore_ascii_case("REMOTE")) {
                Some("remote")
            } else if models.iter().any(|m| m.eq_ignore_ascii_case("HYBRID")) {
                Some("hybrid")
            } else if models.iter().any(|m| m.eq_ignore_ascii_case("IN_PERSON")) {
                Some("onsite")
            } else {
                None
            };
            let posted = v
                .get("publication")
                .and_then(|p| p.get("startDate"))
                .and_then(Value::as_str)
                .and_then(non_empty)
                .map(ToOwned::to_owned);
            let url = format!("https://{base}.portaldetalentos.senior.com.br/vacancy/{id}");
            Some(build_record(
                "senior",
                title,
                base,
                &loc,
                &url,
                "",
                posted,
                "BR",
                if wm == Some("remote") {
                    Some(true)
                } else {
                    None
                },
                wm,
                None,
            ))
        })
        .collect()
}

/// Parses SmartRecruiters postings list JSON (`https://api.smartrecruiters.com/v1/companies/{board}/postings`).
#[must_use]
pub fn parse_smartrecruiters(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(content) = val.get("content").and_then(Value::as_array) else {
        return Vec::new();
    };
    content
        .iter()
        .filter_map(|p| {
            let id = val_str(p, "id");
            let name = val_str(p, "name");
            if id.is_empty() || name.is_empty() {
                return None;
            }
            let loc_obj = p.get("location");
            let loc = loc_obj
                .map(|l| {
                    join_non_empty(&[
                        val_str(l, "city"),
                        val_str(l, "region"),
                        val_str(l, "country"),
                    ])
                })
                .unwrap_or_default();
            let is_rem = loc_obj
                .and_then(|l| l.get("remote"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let is_hyb = loc_obj
                .and_then(|l| l.get("hybrid"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let wm = if is_rem {
                Some("remote")
            } else if is_hyb {
                Some("hybrid")
            } else {
                None
            };
            let posted = non_empty(val_str(p, "releasedDate")).map(ToOwned::to_owned);
            let url = format!("https://jobs.smartrecruiters.com/{base}/{id}");
            Some(build_record(
                "smartrecruiters",
                name,
                base,
                &loc,
                &url,
                "",
                posted,
                loc_obj
                    .and_then(|l| l.get("country"))
                    .and_then(Value::as_str)
                    .unwrap_or("GLOBAL"),
                if is_rem { Some(true) } else { None },
                wm,
                None,
            ))
        })
        .collect()
}

/// Parses Solides JSON (`https://apigw.solides.com.br/jobs/v3/home/vacancy?slug={board}&take=25&page=1`).
#[must_use]
pub fn parse_solides(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val
        .get("data")
        .and_then(|d| d.get("data"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|p| {
            let state = val_str(p, "currentState");
            if !state.is_empty() && state != "em_andamento" {
                return None;
            }
            let id = val_id_string(p, "id");
            let title = val_str(p, "title");
            if id.is_empty() || title.is_empty() {
                return None;
            }
            let city = p
                .get("city")
                .and_then(|c| c.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let code = p
                .get("state")
                .and_then(|s| s.get("code"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let loc = if code.is_empty() {
                city.to_string()
            } else {
                join_non_empty(&[city, code, "Brasil"])
            };
            let desc = val_str(p, "description");
            let home_office = p
                .get("homeOffice")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let wm = map_work_mode(val_str(p, "jobType"));
            let posted = non_empty(val_str(p, "createdAt")).map(ToOwned::to_owned);
            let url = format!("https://{base}.vagas.solides.com.br/vaga/{id}");
            Some(build_record(
                "solides",
                title,
                base,
                &loc,
                &url,
                desc,
                posted,
                "BR",
                Some(home_office),
                wm,
                None,
            ))
        })
        .collect()
}

/// Parses SolidJobs JSON (`https://solid.jobs/public-api/offers/{division}?campaign=freehire`).
#[must_use]
pub fn parse_solidjobs(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    jobs.iter()
        .filter_map(|p| {
            let key = val_str(p, "jobOfferKey");
            let company = val_str(p, "company");
            if key.is_empty() || company.is_empty() {
                return None;
            }
            let title = val_str(p, "title");
            let url = val_str(p, "url");
            let loc = p
                .get("locations")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let desc = val_str(p, "description");
            let is_rem = p.get("isRemote").and_then(Value::as_bool).unwrap_or(false);
            let is_hyb = p.get("isHybrid").and_then(Value::as_bool).unwrap_or(false);
            let wm = if is_rem {
                Some("remote")
            } else if is_hyb {
                Some("hybrid")
            } else {
                None
            };
            let emp = map_employment_type(val_str(p, "contractTime"));
            let posted = non_empty(val_str(p, "validFrom")).map(ToOwned::to_owned);
            let mut rec = build_record(
                "solidjobs",
                title,
                company,
                &loc,
                url,
                desc,
                posted,
                "PL",
                Some(is_rem),
                wm,
                emp,
            );
            if let Some(sk) = p.get("skills").and_then(Value::as_array) {
                for s in sk
                    .iter()
                    .filter_map(|x| x.get("name").and_then(Value::as_str))
                {
                    if !rec.skills.iter().any(|e| e.eq_ignore_ascii_case(s)) {
                        rec.skills.push(s.to_string());
                    }
                }
            }
            Some(rec)
        })
        .collect()
}

/// Parses SourceFlow JSON (`POST https://{host}/_sf/api/v1/jobs/search.json`).
#[must_use]
pub fn parse_sourceflow(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(results) = val.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let host = base.trim_end_matches('/');
    results
        .iter()
        .filter_map(|r| {
            let j = r.get("job")?;
            let id = val_str(j, "id");
            let title = val_str(j, "title");
            if id.is_empty() || title.is_empty() {
                return None;
            }
            let slug = val_str(j, "url_slug");
            let url = format!("https://{host}/jobs/{slug}");
            let orig_loc = val_str(j, "original_location");
            let loc = if !orig_loc.is_empty() {
                orig_loc.to_string()
            } else {
                j.get("addresses")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default()
            };
            let desc = val_str(j, "description");
            let posted = j
                .get("published_at")
                .and_then(Value::as_i64)
                .filter(|&t| t > 0)
                .map(|t| t.to_string());
            Some(build_record(
                "sourceflow",
                title,
                host,
                &loc,
                &url,
                desc,
                posted,
                "GB",
                None,
                None,
                None,
            ))
        })
        .collect()
}

/// Parses Spark.work JSON (`https://hub.spark.work/api/jobOpenings?pageNumber=1&pageSize=100`).
#[must_use]
pub fn parse_spark(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            if it
                .get("vacancyStatusId")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                != 20
            {
                return None;
            }
            let id = val_id_string(it, "id");
            let name = val_str(it, "name");
            if id.is_empty() || name.trim().is_empty() {
                return None;
            }
            if name
                .trim()
                .to_ascii_lowercase()
                .replace('\u{2019}', "'")
                .starts_with("didn't see the right role?")
            {
                return None;
            }
            let mut best_desc = "";
            let mut wm = None;
            if let Some(fields) = it.get("fields").and_then(Value::as_object) {
                for v in fields.values().filter_map(Value::as_str) {
                    if v.contains('<') && v.len() > best_desc.len() {
                        best_desc = v;
                    }
                    if wm.is_none() {
                        wm = map_work_mode(v);
                    }
                }
            }
            let slug = name.split_whitespace().collect::<Vec<_>>().join("-");
            let url = format!("https://{base}.spark.work/career/job/{id}/{slug}");
            let posted = non_empty(val_str(it, "openDate")).map(ToOwned::to_owned);
            Some(build_record(
                "spark",
                name,
                base,
                "",
                &url,
                best_desc,
                posted,
                "GLOBAL",
                if wm == Some("remote") {
                    Some(true)
                } else {
                    None
                },
                wm,
                None,
            ))
        })
        .collect()
}

/// Parses a16z speedrun talent-network job detail JSON (`https://speedrun-talent-network.com/api/v1/jobs/{id}?source=freehire`).
#[must_use]
pub fn parse_speedrun(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(j) = val.get("job") else {
        return Vec::new();
    };
    if val_str(j, "status") == "closed" {
        return Vec::new();
    }
    let title = val_str(j, "title");
    if title.trim().is_empty() {
        return Vec::new();
    }
    let apply_url = j
        .get("apply")
        .and_then(|a| a.get("url"))
        .and_then(Value::as_str)
        .and_then(non_empty)
        .unwrap_or_else(|| val_str(j, "url"));
    let loc = val_str(j, "location");
    let wm = map_work_mode(val_str(j, "workplace_type"));
    let emp = match val_str(j, "employment_type") {
        "FullTime" => Some("full_time"),
        "PartTime" => Some("part_time"),
        "Contract" | "Temporary" => Some("contract"),
        "Intern" | "Internship" => Some("internship"),
        _ => None,
    };
    let desc = format!(
        "{}\n{}",
        val_str(j, "comp_summary"),
        val_str(j, "description_text")
    );
    let posted = non_empty(val_str(j, "published_at")).map(ToOwned::to_owned);
    let remote = j.get("remote").and_then(Value::as_bool).unwrap_or(false);
    vec![build_record(
        "speedrun",
        title,
        base,
        loc,
        apply_url,
        &desc,
        posted,
        "US",
        if remote { Some(true) } else { None },
        wm,
        emp,
    )]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_supported_and_dispatch() {
        assert!(supported_fh_n_s().len() >= 24);
        assert!(dispatch_fh_n_s("unknown_ats", "{}", "x").is_none());
        assert!(dispatch_fh_n_s("remotive", r#"{"jobs":[]}"#, "").is_some());
    }

    #[test]
    fn test_parse_nodesk_rss() {
        let xml = r#"<rss><channel><item>
            <title>Staff Rust Engineer at Acme Corp</title>
            <link>https://nodesk.co/remote-jobs/acme-rust/</link>
            <guid>https://nodesk.co/remote-jobs/acme-rust/</guid>
            <pubDate>Mon, 01 Jun 2026 10:00:00 +0000</pubDate>
            <description>Build &amp; scale distributed systems.</description>
        </item></channel></rss>"#;
        let jobs = parse_nodesk(xml, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Staff Rust Engineer");
        assert_eq!(jobs[0].company, "Acme Corp");
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].work_mode.as_deref(), Some("remote"));
    }

    #[test]
    fn test_parse_oracle() {
        let body = r#"{"items":[{"TotalJobsCount":1,"requisitionList":[{"Id":"12345","Title":"Backend Engineer","PostedDate":"2026-06-01","PrimaryLocation":"Austin, TX","WorkplaceTypeCode":"REMOTE"}]}]}"#;
        let jobs = parse_oracle(body, "acme.fa.ocs.oraclecloud.com/CX_1");
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].apply_url,
            "https://acme.fa.ocs.oraclecloud.com/hcmUI/CandidateExperience/en/sites/CX_1/job/12345"
        );
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_orion() {
        let body = r#"{"items":[{"id":77,"url":"/job/77","title":{"value":"Systems Engineer"},"postdate":{"value":"01/06/2026"},"description":{"value":"<p>Great role</p>"},"locationtext":{"value":"Aberdeen"},"employment_type":[{"value":"Permanent"}]}],"pagination":{"total":1,"to":1}}"#;
        let jobs = parse_orion(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Orion Group");
        assert_eq!(jobs[0].employment_type.as_deref(), Some("full_time"));
    }

    #[test]
    fn test_parse_ozon() {
        let body = r#"{"items":[{"hhId":999,"title":"Go Developer","city":"Moscow","vacancyType":"external_vacancy","workFormat":["remote"]},{"hhId":1000,"title":"Internal Only","city":"Moscow","vacancyType":"internal"}],"meta":{"totalPages":1}}"#;
        let jobs = parse_ozon(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Go Developer");
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_paylocity_embedded() {
        let html = r#"<script>window.pageData = {"Jobs":[{"JobId":42,"JobTitle":"Data Engineer","LocationName":"Remote Worker","PublishedDate":"2026-06-01T00:00:00Z","IsRemote":true,"IndeedRemoteType":1,"JobLocation":{"Country":"US"}}]};</script>"#;
        let jobs = parse_paylocity(html, "Acme");
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].apply_url,
            "https://recruiting.paylocity.com/Recruiting/Jobs/Details/42"
        );
        assert_eq!(jobs[0].work_mode.as_deref(), Some("remote"));
    }

    #[test]
    fn test_parse_remotive() {
        let body = r#"{"jobs":[{"id":555,"url":"https://remotive.com/remote-jobs/555","title":"Senior Rust Dev","company_name":"Remotely","candidate_required_location":"Worldwide","description":"<p>Rust & Tokio</p>","publication_date":"2026-06-16T06:59:30"}]}"#;
        let jobs = parse_remotive(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Remotely");
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_rippling() {
        let body = r#"[{"uuid":"abc-123","name":"Frontend Engineer","url":"https://ats.rippling.com/acme/jobs/abc-123","workLocation":{"label":"San Francisco, CA"}}]"#;
        let jobs = parse_rippling(body, "Acme");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].location, "San Francisco, CA");
    }

    #[test]
    fn test_parse_sber() {
        let body = r#"{"data":{"total":1,"vacancies":[{"requisitionId":"REQ-1","internalId":321,"title":"ML Engineer","company":"SberTech","city":"Moscow","publicationDate":"2026-06-01T12:00:00Z","introduction":"Hi","duties":"Code","requirements":"Python","conditions":"Great"}]}}"#;
        let jobs = parse_sber(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "SberTech");
        assert_eq!(jobs[0].apply_url, "https://rabota.sber.ru/search/321");
    }

    #[test]
    fn test_parse_smartrecruiters() {
        let body = r#"{"totalFound":1,"content":[{"id":"sr-1","name":"Security Engineer","releasedDate":"2026-06-01T00:00:00Z","location":{"city":"Berlin","region":"BE","country":"de","remote":true,"hybrid":false}}]}"#;
        let jobs = parse_smartrecruiters(body, "acme");
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].apply_url,
            "https://jobs.smartrecruiters.com/acme/sr-1"
        );
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_solidjobs() {
        let body = r#"{"jobs":[{"jobOfferKey":"SJ-1","title":"Rust Engineer","company":"PolTech","locations":["Warsaw"],"description":"<p>Rust</p>","url":"https://solid.jobs/o/SJ-1/freehire","isRemote":true,"isHybrid":false,"contractTime":"full_time","experienceLevel":"Senior","validFrom":"2026-06-01T00:00:00Z","skills":[{"name":"Rust"}]}]}"#;
        let jobs = parse_solidjobs(body, "it");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "PolTech");
        assert!(
            jobs[0]
                .skills
                .iter()
                .any(|s| s.eq_ignore_ascii_case("Rust"))
        );
    }

    #[test]
    fn test_parse_sourceflow() {
        let body = r#"{"total_size":1,"results":[{"job":{"id":"sf-1","title":"DevOps Engineer","description":"<p>K8s</p>","original_location":"London","url_slug":"devops-engineer","published_at":1750000000}}]}"#;
        let jobs = parse_sourceflow(body, "www.kodastaff.com");
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].apply_url,
            "https://www.kodastaff.com/jobs/devops-engineer"
        );
    }

    #[test]
    fn test_parse_speedrun() {
        let body = r#"{"job":{"id":"sp-1","status":"open","url":"https://speedrun-talent-network.com/jobs/sp-1","title":"Founding Engineer","location":"SF","workplace_type":"remote","employment_type":"FullTime","remote":true,"comp_summary":"$180k - $220k","published_at":"2026-06-01","apply":{"url":"https://jobs.ashbyhq.com/acme/1"},"description_text":"Build fast."}}"#;
        let jobs = parse_speedrun(body, "Acme");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].apply_url, "https://jobs.ashbyhq.com/acme/1");
        assert_eq!(jobs[0].employment_type.as_deref(), Some("full_time"));
    }
}

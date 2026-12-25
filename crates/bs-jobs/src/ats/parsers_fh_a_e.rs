#![forbid(unsafe_code)]
//! Dedicated pure-Rust ATS/job-board parsers (a-e) ported from
//! `strelov1/freehire` (`internal/ingest/sources/{a..e}*.go`).
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Port attribution: field names, URL templates, and parsing logic are derived
//! from MIT-licensed `strelov1/freehire` (`https://github.com/strelov1/freehire`).

use serde_json::Value;

use crate::facets::enrich_job_facets;
use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{JobRecord, JobTier};

// ---------------------------------------------------------------------------
// Endpoint URL templates (preserved verbatim from freehire Go sources)
// ---------------------------------------------------------------------------

pub const AARIVI_URL_TEMPLATE: &str = "https://aarivi.com/sitemaps/jobs-1.xml";
pub const ALIGNERR_URL_TEMPLATE: &str = "https://www.alignerr.com/jobs/{id}";
pub const AMAZON_URL_TEMPLATE: &str =
    "https://www.amazon.jobs/en/search.json?result_limit={limit}&offset={offset}&sort=recent";
pub const ARBEITNOW_URL_TEMPLATE: &str = "https://www.arbeitnow.com/api/job-board-api";
pub const AWWWARDS_URL_TEMPLATE: &str = "https://www.awwwards.com/jobs/";
pub const BEEHIRE_URL_TEMPLATE: &str = "https://app.beehire.com/users/getPublicCampaigns/{board}";
pub const BEESITE_URL_TEMPLATE: &str = "https://{host}/search?data={query}";
pub const BETTERTEAM_URL_TEMPLATE: &str = "https://{board}.betterteam.com/";
pub const BRIEFHQ_URL_TEMPLATE: &str = "https://{board}";
pub const CAREERPLUG_URL_TEMPLATE: &str = "https://{board}.careerplug.com/jobs?page={page}";
pub const CATSONE_URL_TEMPLATE: &str = "https://{board}/careers";
pub const CLEARANCEJOBS_URL_TEMPLATE: &str =
    "https://www.clearancejobs.com/data/sitemaps/index.xml";
pub const CLEAREDJOBS_URL_TEMPLATE: &str = "https://clearedjobs.net/sitemap.xml";
pub const COMEET_URL_TEMPLATE: &str =
    "https://www.comeet.co/careers-api/2.0/company/{uid}/positions?token={token}&details=true";
pub const COMPLEO_URL_TEMPLATE: &str = "https://jobs.compleo.app/sitemap.xml";
pub const CONCLUDIS_URL_TEMPLATE: &str = "https://{board}.concludis.de/prj/lst/a181a603769c1f98ad927e7367c7aa51/GesamtlisteOffenePositionen.htm";
pub const COVETO_URL_TEMPLATE: &str = "https://{board}.coveto.de/public/rss/";
pub const CVONLINE_URL_TEMPLATE: &str = "https://www.cv.{board}/jobs-sitemap.xml";
pub const CVWAREHOUSE_URL_TEMPLATE: &str = "https://jobpage.cvwarehouse.com/?companyGuid={board}";
pub const DEEL_URL_TEMPLATE: &str = "https://jobs.deel.com/{board}/job-details/{id}/overview";
pub const DIGITALRECRUITERS_URL_TEMPLATE: &str =
    "https://api.digitalrecruiters.com/public/v1/careers-site/job-ads?domainName={host}";
pub const DJINNI_URL_TEMPLATE: &str = "https://djinni.co/jobs/?page={page}";
pub const DOU_URL_TEMPLATE: &str = "https://jobs.dou.ua/vacancies/feeds/?category={category}";
pub const EARCU_URL_TEMPLATE: &str = "https://{board}/jobs/rss";
pub const EFINANCIALCAREERS_URL_TEMPLATE: &str =
    "https://job-search-api.efinancialcareers.com/v1/efc/jobs/search";
pub const EPAM_URL_TEMPLATE: &str = "https://{board}/sitemap.xml.gz";
pub const EPLOY_URL_TEMPLATE: &str = "https://{board}/live-jobs.xml";
pub const ERECRUITER_URL_TEMPLATE: &str =
    "https://skk.erecruiter.pl/GetHtml.ashx?cfg={board}&grid=rows&pn={page}";

// ---------------------------------------------------------------------------
// Supported registry & dispatcher
// ---------------------------------------------------------------------------

const SUPPORTED: &[&str] = &[
    "aarivi",
    "alignerr",
    "amazon",
    "arbeitnow",
    "awwwards",
    "beehire",
    "beesite",
    "betterteam",
    "briefhq",
    "careerplug",
    "catsone",
    "clearancejobs",
    "clearedjobs",
    "comeet",
    "compleo",
    "concludis",
    "coveto",
    "cvonline",
    "cvwarehouse",
    "deel",
    "digitalrecruiters",
    "djinni",
    "dou",
    "earcu",
    "efinancialcareers",
    "epam",
    "eploy",
    "erecruiter",
];

/// Returns all freehire `a`–`e` ATS/job-board identifiers supported by this module.
#[must_use]
pub fn supported_fh_a_e() -> &'static [&'static str] {
    SUPPORTED
}

/// Dispatches to the dedicated `a`–`e` parser for `name`.
#[must_use]
pub fn dispatch_fh_a_e(name: &str, body: &str, base: &str) -> Option<Vec<JobRecord>> {
    match name.trim().to_ascii_lowercase().as_str() {
        "aarivi" => Some(parse_aarivi(body, base)),
        "alignerr" => Some(parse_alignerr(body, base)),
        "amazon" => Some(parse_amazon(body, base)),
        "arbeitnow" => Some(parse_arbeitnow(body, base)),
        "awwwards" => Some(parse_awwwards(body, base)),
        "beehire" => Some(parse_beehire(body, base)),
        "beesite" => Some(parse_beesite(body, base)),
        "betterteam" => Some(parse_betterteam(body, base)),
        "briefhq" => Some(parse_briefhq(body, base)),
        "careerplug" => Some(parse_careerplug(body, base)),
        "catsone" => Some(parse_catsone(body, base)),
        "clearancejobs" => Some(parse_clearancejobs(body, base)),
        "clearedjobs" => Some(parse_clearedjobs(body, base)),
        "comeet" => Some(parse_comeet(body, base)),
        "compleo" => Some(parse_compleo(body, base)),
        "concludis" => Some(parse_concludis(body, base)),
        "coveto" => Some(parse_coveto(body, base)),
        "cvonline" => Some(parse_cvonline(body, base)),
        "cvwarehouse" => Some(parse_cvwarehouse(body, base)),
        "deel" => Some(parse_deel(body, base)),
        "digitalrecruiters" => Some(parse_digitalrecruiters(body, base)),
        "djinni" => Some(parse_djinni(body, base)),
        "dou" => Some(parse_dou(body, base)),
        "earcu" => Some(parse_earcu(body, base)),
        "efinancialcareers" => Some(parse_efinancialcareers(body, base)),
        "epam" => Some(parse_epam(body, base)),
        "eploy" => Some(parse_eploy(body, base)),
        "erecruiter" => Some(parse_erecruiter(body, base)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn make_record(
    source: &str,
    title: impl Into<String>,
    company: impl Into<String>,
    location: impl Into<String>,
    apply_url: impl Into<String>,
    desc: &str,
    posted: Option<String>,
    remote_hint: Option<bool>,
    country_hint: &str,
    employment_type: Option<String>,
    salary_min_max: Option<(f64, f64, String)>,
) -> JobRecord {
    let title = title.into().trim().to_string();
    let company = company.into().trim().to_string();
    let location = location.into().trim().to_string();
    let apply_url = apply_url.into().trim().to_string();
    let snippet = strip_html_snippet(desc, 240);
    let parsed_sal = parse_salary(desc).or_else(|| parse_salary(&title));
    let (salary_min, salary_max, currency) = match salary_min_max {
        Some((mn, mx, cur)) => (
            (mn >= 0.0).then_some(mn.round() as u64),
            (mx >= 0.0).then_some(mx.round() as u64),
            Some(cur),
        ),
        None => (
            parsed_sal.as_ref().and_then(|s| s.min),
            parsed_sal.as_ref().and_then(|s| s.max),
            parsed_sal.map(|s| s.currency),
        ),
    };
    let remote =
        remote_hint.unwrap_or(false) || detect_remote(&location, &title, snippet.as_deref());
    let country = infer_country(&location, country_hint);
    let mut rec = JobRecord {
        title,
        company,
        location,
        salary_min,
        salary_max,
        currency,
        remote,
        posted,
        apply_url,
        source: source.to_string(),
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
    enrich_job_facets(&mut rec);
    rec
}

fn non_empty_str(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn xml_tag_value(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = block.find(&open)?;
    let after_open = block[start..].find('>')? + start + 1;
    let end = block[after_open..].find(&close)? + after_open;
    let raw = block[after_open..end].trim();
    let stripped = raw
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw)
        .trim();
    if stripped.is_empty() {
        None
    } else {
        Some(stripped.to_string())
    }
}

fn extract_script_json(body: &str, id_marker: &str) -> Option<String> {
    let idx = body.find(id_marker)?;
    let after = &body[idx..];
    let gt = after.find('>')?;
    let content = &after[gt + 1..];
    let end = content.find("</script>")?;
    let trimmed = content[..end].trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn extract_json_ld_blocks(body: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(idx) = rest.find("application/ld+json") {
        let after = &rest[idx..];
        let Some(gt) = after.find('>') else { break };
        let content = &after[gt + 1..];
        let Some(end) = content.find("</script>") else {
            break;
        };
        let raw = content[..end].trim();
        if let Ok(val) = serde_json::from_str::<Value>(raw) {
            collect_job_postings(&val, &mut out);
        }
        rest = &content[end + 9..];
    }
    if out.is_empty()
        && let Ok(val) = serde_json::from_str::<Value>(body.trim())
    {
        collect_job_postings(&val, &mut out);
    }
    out
}

fn collect_job_postings(val: &Value, out: &mut Vec<Value>) {
    match val {
        Value::Array(arr) => {
            for item in arr {
                collect_job_postings(item, out);
            }
        }
        Value::Object(obj) => {
            if let Some(t) = obj.get("@type").and_then(Value::as_str)
                && t.eq_ignore_ascii_case("JobPosting")
            {
                out.push(val.clone());
                return;
            }
            if let Some(graph) = obj.get("@graph") {
                collect_job_postings(graph, out);
            }
        }
        _ => {}
    }
}

fn schema_location(v: &Value) -> String {
    let loc = match v.get("jobLocation") {
        Some(Value::Array(arr)) => arr.first(),
        other => other,
    };
    let Some(loc) = loc else {
        if let Some(reqs) = v
            .get("applicantLocationRequirements")
            .and_then(Value::as_array)
        {
            return reqs
                .iter()
                .filter_map(|r| non_empty_str(r.get("name")))
                .collect::<Vec<_>>()
                .join(", ");
        }
        return String::new();
    };
    if let Some(addr) = loc.get("address") {
        let parts: Vec<String> = ["addressLocality", "addressRegion", "addressCountry"]
            .iter()
            .filter_map(|k| {
                addr.get(*k).and_then(|x| {
                    x.as_str()
                        .or_else(|| x.get("name").and_then(Value::as_str))
                        .map(|s| s.trim().to_string())
                })
            })
            .filter(|s| !s.is_empty())
            .collect();
        if !parts.is_empty() {
            return parts.join(", ");
        }
    }
    non_empty_str(loc.get("name")).unwrap_or_default()
}

fn parse_ld_job_postings(
    source: &str,
    body: &str,
    base: &str,
    default_company: &str,
) -> Vec<JobRecord> {
    extract_json_ld_blocks(body)
        .into_iter()
        .filter_map(|p| {
            let title = non_empty_str(p.get("title"))?;
            let apply_url = non_empty_str(p.get("url")).unwrap_or_else(|| base.to_string());
            let company = p
                .get("hiringOrganization")
                .and_then(|h| non_empty_str(h.get("name")))
                .unwrap_or_else(|| default_company.to_string());
            let location = schema_location(&p);
            let desc = p.get("description").and_then(Value::as_str).unwrap_or("");
            let posted = non_empty_str(p.get("datePosted"));
            let emp = non_empty_str(p.get("employmentType"));
            let remote = p
                .get("jobLocationType")
                .and_then(Value::as_str)
                .map(|s| s.eq_ignore_ascii_case("TELECOMMUTE"));
            let country_hint = p
                .get("jobLocation")
                .and_then(|l| l.get("address"))
                .and_then(|a| a.get("addressCountry"))
                .and_then(Value::as_str)
                .unwrap_or("GLOBAL");
            Some(make_record(
                source,
                title,
                company,
                location,
                apply_url,
                desc,
                posted,
                remote,
                country_hint,
                emp,
                None,
            ))
        })
        .collect()
}

fn parse_rss_items(source: &str, body: &str, base: &str, default_company: &str) -> Vec<JobRecord> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("<item") {
        let after = &rest[start..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let block = &after[..end + 7];
        rest = &after[end + 7..];
        let Some(title) = xml_tag_value(block, "title") else {
            continue;
        };
        let apply_url = xml_tag_value(block, "link")
            .or_else(|| xml_tag_value(block, "guid"))
            .unwrap_or_else(|| base.to_string());
        let desc = xml_tag_value(block, "description").unwrap_or_default();
        let posted = xml_tag_value(block, "pubDate");
        out.push(make_record(
            source,
            title,
            default_company,
            "",
            apply_url,
            &desc,
            posted,
            None,
            "GLOBAL",
            None,
            None,
        ));
    }
    out
}

fn join_non_empty(parts: &[Option<String>], sep: &str) -> String {
    parts
        .iter()
        .filter_map(|p| p.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .collect::<Vec<_>>()
        .join(sep)
}

// ---------------------------------------------------------------------------
// Dedicated parsers (28 adapters)
// ---------------------------------------------------------------------------

/// Parses Aarivi `__PUBLIC_PAGE__` JSON or raw JSON `{ kind: "job", job: { ... } }`.
#[must_use]
pub fn parse_aarivi(body: &str, base: &str) -> Vec<JobRecord> {
    let raw = extract_script_json(body, "__PUBLIC_PAGE__").unwrap_or_else(|| body.to_string());
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    if val.get("kind").and_then(Value::as_str) != Some("job") {
        return Vec::new();
    }
    let Some(j) = val.get("job") else {
        return Vec::new();
    };
    if j.get("closed").and_then(Value::as_bool).unwrap_or(false) {
        return Vec::new();
    }
    let Some(title) = non_empty_str(j.get("title")) else {
        return Vec::new();
    };
    let Some(company) = non_empty_str(j.get("company")) else {
        return Vec::new();
    };
    let location = non_empty_str(j.get("location")).unwrap_or_default();
    let country = non_empty_str(j.get("country")).unwrap_or_else(|| "GLOBAL".to_string());
    let desc = j.get("overview").and_then(Value::as_str).unwrap_or("");
    let emp = non_empty_str(j.get("employment"));
    let remote = j
        .get("workMode")
        .and_then(Value::as_str)
        .map(|s| s.eq_ignore_ascii_case("remote"));
    let posted = j
        .get("postedAt")
        .and_then(Value::as_i64)
        .filter(|&ms| ms > 0)
        .map(|ms| (ms / 1000).to_string());
    vec![make_record(
        "aarivi", title, company, location, base, desc, posted, remote, &country, emp, None,
    )]
}

/// Parses Alignerr `__NEXT_DATA__` JSON (`props.pageProps.initialJobs` / `props.pageProps.job`).
#[must_use]
pub fn parse_alignerr(body: &str, base: &str) -> Vec<JobRecord> {
    let raw = extract_script_json(body, "__NEXT_DATA__").unwrap_or_else(|| body.to_string());
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let Some(pp) = val.get("props").and_then(|p| p.get("pageProps")) else {
        return Vec::new();
    };
    if let Some(j) = pp.get("job").filter(|v| v.is_object()) {
        if !j.get("isActive").and_then(Value::as_bool).unwrap_or(true) {
            return Vec::new();
        }
        let Some(title) = non_empty_str(j.get("name")) else {
            return Vec::new();
        };
        let desc = j
            .get("htmlLongDescription")
            .or_else(|| j.get("shortDescription"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let location = non_empty_str(j.get("location")).unwrap_or_default();
        let posted =
            non_empty_str(j.get("firstPostDate")).or_else(|| non_empty_str(j.get("createdAt")));
        let emp = non_empty_str(j.get("jobType"));
        return vec![make_record(
            "alignerr", title, "Alignerr", location, base, desc, posted, None, "GLOBAL", emp, None,
        )];
    }
    let Some(items) = pp.get("initialJobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            let id = non_empty_str(it.get("id"))?;
            let title = non_empty_str(it.get("title"))?;
            let location = non_empty_str(it.get("location")).unwrap_or_default();
            let url = format!("https://www.alignerr.com/jobs/{id}");
            Some(make_record(
                "alignerr", title, "Alignerr", location, url, "", None, None, "GLOBAL", None, None,
            ))
        })
        .collect()
}

/// Parses Amazon Jobs search JSON (`https://www.amazon.jobs/en/search.json`).
#[must_use]
pub fn parse_amazon(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    jobs.iter()
        .filter_map(|j| {
            let title = non_empty_str(j.get("title"))?;
            let job_path = non_empty_str(j.get("job_path"))?;
            let url = if job_path.starts_with("http") {
                job_path
            } else {
                format!("https://www.amazon.jobs{job_path}")
            };
            let location = non_empty_str(j.get("normalized_location")).unwrap_or_default();
            let desc = j.get("description").and_then(Value::as_str).unwrap_or("");
            let posted = non_empty_str(j.get("posted_date"));
            Some(make_record(
                "amazon", title, "Amazon", location, url, desc, posted, None, "GLOBAL", None, None,
            ))
        })
        .collect()
}

/// Parses Arbeitnow job board API JSON (`https://www.arbeitnow.com/api/job-board-api`).
#[must_use]
pub fn parse_arbeitnow(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(data) = val.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    data.iter()
        .filter_map(|p| {
            let _slug = non_empty_str(p.get("slug"))?;
            let company = non_empty_str(p.get("company_name"))?;
            let title = non_empty_str(p.get("title"))?;
            let url = non_empty_str(p.get("url"))?;
            let location = non_empty_str(p.get("location")).unwrap_or_default();
            let desc = p.get("description").and_then(Value::as_str).unwrap_or("");
            let remote = p.get("remote").and_then(Value::as_bool);
            let posted = p
                .get("created_at")
                .and_then(Value::as_i64)
                .filter(|&s| s > 0)
                .map(|s| s.to_string());
            Some(make_record(
                "arbeitnow",
                title,
                company,
                location,
                url,
                desc,
                posted,
                remote,
                "DE",
                None,
                None,
            ))
        })
        .collect()
}

/// Parses Awwwards Jobs schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_awwwards(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("awwwards", body, base, "")
}

/// Parses Beehire public campaigns JSON (`app.beehire.com/users/getPublicCampaigns/{board}`).
#[must_use]
pub fn parse_beehire(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(campaigns) = val.get("campaigns").and_then(Value::as_array) else {
        return Vec::new();
    };
    let pick_localized = |v: Option<&Value>, lang: &str| -> String {
        let Some(obj) = v.and_then(Value::as_object) else {
            return v.and_then(Value::as_str).unwrap_or("").trim().to_string();
        };
        if !lang.is_empty()
            && let Some(s) = obj
                .get(lang)
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
        {
            return s.trim().to_string();
        }
        if let Some(s) = obj
            .get("0")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            return s.trim().to_string();
        }
        obj.values()
            .filter_map(Value::as_str)
            .map(str::trim)
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .to_string()
    };
    campaigns
        .iter()
        .filter_map(|item| {
            let _id = non_empty_str(item.get("id"))?;
            let lang = item
                .get("language")
                .and_then(|v| {
                    v.as_str()
                        .map(ToOwned::to_owned)
                        .or_else(|| v.as_i64().map(|n| n.to_string()))
                })
                .unwrap_or_default();
            let title = pick_localized(item.get("title"), &lang);
            if title.is_empty() {
                return None;
            }
            let apply_url = non_empty_str(item.get("inviteLink"))
                .or_else(|| {
                    non_empty_str(item.get("inviteKey"))
                        .map(|k| format!("https://app.beehire.com/invite/{k}"))
                })
                .unwrap_or_else(|| base.to_string());
            let loc_obj = item.get("location");
            let location = loc_obj
                .and_then(|l| non_empty_str(l.get("name")))
                .unwrap_or_else(|| {
                    if let Some(l) = loc_obj {
                        join_non_empty(
                            &[
                                non_empty_str(l.get("city")),
                                non_empty_str(l.get("state")),
                                non_empty_str(l.get("country")),
                            ],
                            ", ",
                        )
                    } else {
                        String::new()
                    }
                });
            let country = loc_obj
                .and_then(|l| non_empty_str(l.get("country")))
                .unwrap_or_else(|| "GLOBAL".to_string());
            let mut desc = pick_localized(item.get("fullDescription"), &lang);
            if desc.is_empty() {
                desc = pick_localized(item.get("description"), &lang);
            }
            let remote = item
                .get("details")
                .and_then(|d| d.get("contract"))
                .and_then(|c| c.get("remote"))
                .and_then(Value::as_str)
                .map(|s| s.eq_ignore_ascii_case("remote") || s.eq_ignore_ascii_case("yes"));
            Some(make_record(
                "beehire", title, "", location, apply_url, &desc, None, remote, &country, None,
                None,
            ))
        })
        .collect()
}

/// Parses BeeSite search JSON (`https://{host}/search?data=...`).
#[must_use]
pub fn parse_beesite(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val
        .get("SearchResult")
        .and_then(|s| s.get("SearchResultItems"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            let d = it.get("MatchedObjectDescriptor")?;
            let title = non_empty_str(d.get("PositionTitle"))?;
            let apply_url = non_empty_str(d.get("PositionURI")).unwrap_or_else(|| base.to_string());
            let posted = non_empty_str(d.get("PublicationStartDate"));
            let (location, country) = d
                .get("PositionLocation")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .map(|l| {
                    let loc = join_non_empty(
                        &[
                            non_empty_str(l.get("CityName")),
                            non_empty_str(l.get("CountryName")),
                        ],
                        ", ",
                    );
                    let cc =
                        non_empty_str(l.get("CountryCode")).unwrap_or_else(|| "DE".to_string());
                    (loc, cc)
                })
                .unwrap_or_else(|| (String::new(), "DE".to_string()));
            let desc = d
                .get("PositionFormattedDescription")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .map(|fd| {
                    join_non_empty(
                        &[
                            non_empty_str(fd.get("Content")),
                            non_empty_str(fd.get("Tasks")),
                            non_empty_str(fd.get("Qualifications")),
                        ],
                        " ",
                    )
                })
                .unwrap_or_default();
            let emp = d
                .get("PositionSchedule")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|s| non_empty_str(s.get("Name")));
            Some(make_record(
                "beesite", title, "", location, apply_url, &desc, posted, None, &country, emp, None,
            ))
        })
        .collect()
}

/// Parses Betterteam schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_betterteam(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("betterteam", body, base, "")
}

/// Parses BriefHQ static careers page schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_briefhq(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("briefhq", body, base, "")
}

/// Parses CareerPlug schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_careerplug(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("careerplug", body, base, "")
}

/// Parses CATSOne (`catsone`) HTML portal table rows (`<a class="table-row">`).
#[must_use]
pub fn parse_catsone(body: &str, base: &str) -> Vec<JobRecord> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(idx) = rest.find("table-row") {
        let slice_start = rest[..idx].rfind("<a").unwrap_or(idx);
        let after = &rest[slice_start..];
        let Some(end) = after.find("</a>") else {
            break;
        };
        let block = &after[..end + 4];
        rest = &after[end + 4..];

        let href = block
            .find("href=\"")
            .and_then(|h| {
                let s = &block[h + 6..];
                s.find('"').map(|q| s[..q].to_string())
            })
            .unwrap_or_else(|| base.to_string());
        let apply_url = if href.starts_with("http") {
            href
        } else {
            format!("{}{}", base.trim_end_matches('/'), href)
        };
        let title = extract_class_text(block, "title-cell").unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let location = extract_attr_text(block, "data-label=\"Location\"").unwrap_or_default();
        out.push(make_record(
            "catsone", title, "", location, apply_url, "", None, None, "GLOBAL", None, None,
        ));
    }
    out
}

fn extract_class_text(block: &str, class_name: &str) -> Option<String> {
    let idx = block.find(class_name)?;
    let after = &block[idx..];
    let gt = after.find('>')?;
    let content = &after[gt + 1..];
    let lt = content.find('<')?;
    let text = content[..lt].trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn extract_attr_text(block: &str, attr_marker: &str) -> Option<String> {
    let idx = block.find(attr_marker)?;
    let after = &block[idx..];
    let gt = after.find('>')?;
    let content = &after[gt + 1..];
    let lt = content.find('<')?;
    let text = content[..lt].trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// Parses ClearanceJobs schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_clearancejobs(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("clearancejobs", body, base, "")
}

/// Parses ClearedJobs schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_clearedjobs(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("clearedjobs", body, base, "")
}

/// Parses Comeet Careers API v2.0 JSON positions array.
#[must_use]
pub fn parse_comeet(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(positions) = val.as_array() else {
        return Vec::new();
    };
    positions
        .iter()
        .filter_map(|p| {
            let _uid = non_empty_str(p.get("uid"))?;
            let title = non_empty_str(p.get("name"))?;
            let company = non_empty_str(p.get("company_name")).unwrap_or_default();
            let apply_url =
                non_empty_str(p.get("url_active_page")).unwrap_or_else(|| base.to_string());
            let loc_obj = p.get("location");
            let location = loc_obj
                .map(|l| {
                    let city_state = join_non_empty(
                        &[non_empty_str(l.get("city")), non_empty_str(l.get("state"))],
                        ", ",
                    );
                    if !city_state.is_empty() {
                        city_state
                    } else {
                        non_empty_str(l.get("country"))
                            .or_else(|| non_empty_str(l.get("name")))
                            .unwrap_or_default()
                    }
                })
                .unwrap_or_default();
            let country = loc_obj
                .and_then(|l| non_empty_str(l.get("country")))
                .unwrap_or_else(|| "GLOBAL".to_string());
            let desc = p
                .get("details")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| non_empty_str(s.get("value")))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let remote = p
                .get("workplace_type")
                .and_then(Value::as_str)
                .map(|s| s.eq_ignore_ascii_case("remote"));
            let posted = non_empty_str(p.get("time_updated"));
            Some(make_record(
                "comeet", title, company, location, apply_url, &desc, posted, remote, &country,
                None, None,
            ))
        })
        .collect()
}

/// Parses Compleo schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_compleo(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("compleo", body, base, "")
}

/// Parses Concludis schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_concludis(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("concludis", body, base, "")
}

/// Parses Coveto RSS XML feed (`https://{board}.coveto.de/public/rss/`).
#[must_use]
pub fn parse_coveto(body: &str, base: &str) -> Vec<JobRecord> {
    parse_rss_items("coveto", body, base, "")
}

/// Parses CV-Online (`cv.lv` / `cv.ee`) `__NEXT_DATA__` or JSON-LD.
#[must_use]
pub fn parse_cvonline(body: &str, base: &str) -> Vec<JobRecord> {
    let mut records = parse_ld_job_postings("cvonline", body, base, "");
    if !records.is_empty() {
        return records;
    }
    let raw = extract_script_json(body, "__NEXT_DATA__").unwrap_or_else(|| body.to_string());
    if let Ok(val) = serde_json::from_str::<Value>(&raw)
        && let Some(v) = val
            .get("props")
            .and_then(|p| p.get("pageProps"))
            .and_then(|p| p.get("vacancy"))
        && let Some(title) =
            non_empty_str(v.get("positionTitle")).or_else(|| non_empty_str(v.get("title")))
    {
        let company = non_empty_str(v.get("employerName")).unwrap_or_default();
        let desc = v
            .get("positionContent")
            .or_else(|| v.get("description"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let posted = non_empty_str(v.get("publishDate"));
        records.push(make_record(
            "cvonline", title, company, "", base, desc, posted, None, "GLOBAL", None, None,
        ));
    }
    records
}

/// Parses CVWarehouse schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_cvwarehouse(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("cvwarehouse", body, base, "")
}

/// Parses Deel ATS `jobPostings` JSON payload (`https://jobs.deel.com/{board}`).
#[must_use]
pub fn parse_deel(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let arr = val
        .get("jobPostings")
        .and_then(Value::as_array)
        .or_else(|| val.as_array());
    let Some(postings) = arr else {
        return Vec::new();
    };
    let org = val
        .get("careerPageSettings")
        .and_then(|s| non_empty_str(s.get("preferredOrganizationName")))
        .unwrap_or_default();
    postings
        .iter()
        .filter_map(|p| {
            let id = non_empty_str(p.get("id"))?;
            let title = non_empty_str(p.get("title"))?;
            let desc = p
                .get("richtextDescription")
                .and_then(Value::as_str)
                .unwrap_or("");
            let posted = non_empty_str(p.get("createdAt"));
            let location = p
                .get("job")
                .and_then(|j| j.get("jobLocations"))
                .and_then(Value::as_array)
                .map(|locs| {
                    locs.iter()
                        .filter_map(|jl| {
                            jl.get("location")
                                .and_then(|l| non_empty_str(l.get("name")))
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let apply_url = if base.is_empty() {
                id
            } else {
                format!("{}/job-details/{id}/overview", base.trim_end_matches('/'))
            };
            Some(make_record(
                "deel", title, &org, location, apply_url, desc, posted, None, "GLOBAL", None, None,
            ))
        })
        .collect()
}

/// Parses Cegid DigitalRecruiters public JSON API (`items` / `data`).
#[must_use]
pub fn parse_digitalrecruiters(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val
        .get("items")
        .or_else(|| val.get("data"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            let title = non_empty_str(it.get("title"))?;
            let company = non_empty_str(it.get("company_name"))
                .or_else(|| non_empty_str(it.get("brand_name")))
                .unwrap_or_default();
            let apply_url = non_empty_str(it.get("url"))
                .or_else(|| non_empty_str(it.get("apply_url")))
                .unwrap_or_else(|| base.to_string());
            let location = non_empty_str(it.get("location")).unwrap_or_default();
            let desc = it.get("description").and_then(Value::as_str).unwrap_or("");
            let posted = non_empty_str(it.get("published_at"))
                .or_else(|| non_empty_str(it.get("created_at")));
            Some(make_record(
                "digitalrecruiters",
                title,
                company,
                location,
                apply_url,
                desc,
                posted,
                None,
                "FR",
                None,
                None,
            ))
        })
        .collect()
}

/// Parses Djinni (`djinni.co/jobs/?page=N`) schema.org `JobPosting` JSON-LD array.
#[must_use]
pub fn parse_djinni(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("djinni", body, base, "")
}

/// Parses DOU Vacancies RSS XML feed (`https://jobs.dou.ua/vacancies/feeds/?category=...`).
#[must_use]
pub fn parse_dou(body: &str, base: &str) -> Vec<JobRecord> {
    parse_rss_items("dou", body, base, "")
}

/// Parses eArcu RSS XML feed (`https://{board}/jobs/rss`).
#[must_use]
pub fn parse_earcu(body: &str, base: &str) -> Vec<JobRecord> {
    parse_rss_items("earcu", body, base, "")
}

/// Parses eFinancialCareers search API JSON (`job-search-api.efinancialcareers.com`).
#[must_use]
pub fn parse_efinancialcareers(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(data) = val.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    data.iter()
        .filter_map(|r| {
            let title = non_empty_str(r.get("title"))?;
            let company = non_empty_str(r.get("companyName"))
                .or_else(|| non_empty_str(r.get("clientBrandName")))
                .unwrap_or_default();
            let apply_url = non_empty_str(r.get("detailsPageUrl"))
                .map(|u| {
                    if u.starts_with("http") {
                        u
                    } else {
                        format!("https://www.efinancialcareers.com{u}")
                    }
                })
                .unwrap_or_else(|| base.to_string());
            let location = r
                .get("jobLocation")
                .and_then(|l| non_empty_str(l.get("displayName")))
                .unwrap_or_default();
            let desc = r.get("description").and_then(Value::as_str).unwrap_or("");
            let posted = non_empty_str(r.get("postedDate"));
            let emp = non_empty_str(r.get("employmentType"));
            let remote = r
                .get("workArrangementType")
                .and_then(Value::as_str)
                .map(|s| s.eq_ignore_ascii_case("remote"));
            let salary = match (
                r.get("minSalary")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<f64>().ok()),
                r.get("maxSalary")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<f64>().ok()),
            ) {
                (Some(mn), Some(mx)) => {
                    let cur =
                        non_empty_str(r.get("salaryCurrency")).unwrap_or_else(|| "USD".to_string());
                    Some((mn, mx, cur))
                }
                _ => None,
            };
            Some(make_record(
                "efinancialcareers",
                title,
                company,
                location,
                apply_url,
                desc,
                posted,
                remote,
                "GLOBAL",
                emp,
                salary,
            ))
        })
        .collect()
}

/// Parses EPAM Careers schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_epam(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("epam", body, base, "EPAM")
}

/// Parses Eploy schema.org `JobPosting` JSON-LD.
#[must_use]
pub fn parse_eploy(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_postings("eploy", body, base, "")
}

/// Parses eRecruiter Polska JSONP/JSON (`{"htm": "<tr...>"}`) or JSON-LD fallback.
#[must_use]
pub fn parse_erecruiter(body: &str, base: &str) -> Vec<JobRecord> {
    let trimmed = body.trim();
    if let Ok(val) = serde_json::from_str::<Value>(trimmed)
        && let Some(htm) = val.get("htm").and_then(Value::as_str)
    {
        let mut out = Vec::new();
        let mut rest = htm;
        while let Some(start) = rest.find("Offer.aspx") {
            let after = &rest[start..];
            let Some(end) = after.find("</a>") else {
                break;
            };
            let link_block = &after[..end];
            rest = &after[end + 4..];
            let href = link_block
                .find('"')
                .map(|q| format!("https://skk.erecruiter.pl/{}", &link_block[..q]))
                .unwrap_or_else(|| base.to_string());
            let title = link_block
                .rfind('>')
                .map(|gt| link_block[gt + 1..].trim().to_string())
                .unwrap_or_default();
            if title.is_empty() {
                continue;
            }
            out.push(make_record(
                "erecruiter",
                title,
                "",
                "",
                href,
                "",
                None,
                None,
                "PL",
                None,
                None,
            ));
        }
        return out;
    }
    parse_ld_job_postings("erecruiter", body, base, "")
}

// ---------------------------------------------------------------------------
// Offline unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_and_dispatch_cover_all_entries() {
        let names = supported_fh_a_e();
        assert_eq!(names.len(), 28);
        for &name in names {
            assert!(
                dispatch_fh_a_e(name, "{}", "https://example.com").is_some(),
                "dispatch missing for {name}"
            );
        }
        assert!(dispatch_fh_a_e("nonexistent_ats", "{}", "https://example.com").is_none());
    }

    #[test]
    fn test_parse_aarivi() {
        let html = r#"<script id="__PUBLIC_PAGE__" type="application/json">{"kind":"job","job":{"code":"abc1234567","title":"Senior Rust Engineer","company":"Aarivi Labs","location":"Remote","country":"US","overview":"Build fast systems.","workMode":"remote","employment":"FULL_TIME","postedAt":1700000000000,"closed":false}}</script>"#;
        let jobs = parse_aarivi(html, "https://aarivi.com/job/rust-abc1234567");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Senior Rust Engineer");
        assert_eq!(jobs[0].company, "Aarivi Labs");
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].source, "aarivi");
    }

    #[test]
    fn test_parse_alignerr() {
        let html = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"job":{"name":"AI Trainer - Code","htmlLongDescription":"<p>Evaluate Rust code.</p>","isActive":true,"firstPostDate":"2026-01-10","jobType":"CONTRACTOR","location":"Remote"}}}}</script>"#;
        let jobs = parse_alignerr(html, "https://www.alignerr.com/jobs/123");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "AI Trainer - Code");
        assert_eq!(jobs[0].company, "Alignerr");
        assert_eq!(jobs[0].employment_type.as_deref(), Some("CONTRACTOR"));
    }

    #[test]
    fn test_parse_amazon() {
        let body = r#"{"hits":1,"jobs":[{"id_icims":"2890123","title":"SDE II","job_path":"/en/jobs/2890123/sde-ii","normalized_location":"Seattle, WA, USA","description":"<p>Build AWS services.</p>","posted_date":"June 15, 2026"}]}"#;
        let jobs = parse_amazon(body, "https://www.amazon.jobs");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "SDE II");
        assert_eq!(
            jobs[0].apply_url,
            "https://www.amazon.jobs/en/jobs/2890123/sde-ii"
        );
        assert_eq!(jobs[0].location, "Seattle, WA, USA");
    }

    #[test]
    fn test_parse_arbeitnow() {
        let body = r#"{"data":[{"slug":"rust-dev-123","company_name":"Acme GmbH","title":"Rust Developer","description":"<p>Remote role in Germany.</p>","remote":true,"url":"https://www.arbeitnow.com/jobs/rust-dev-123","location":"Berlin","created_at":1700000000}],"links":{"next":""}}"#;
        let jobs = parse_arbeitnow(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Acme GmbH");
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].posted.as_deref(), Some("1700000000"));
    }

    #[test]
    fn test_parse_beehire() {
        let body = r#"{"campaigns":[{"id":"c1","language":"en","title":{"en":"Backend Engineer"},"fullDescription":{"en":"<p>Go and Rust.</p>"},"inviteLink":"https://app.beehire.com/invite/xyz","location":{"city":"Paris","country":"FR"},"details":{"contract":{"remote":"remote"}}}]}"#;
        let jobs = parse_beehire(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Backend Engineer");
        assert_eq!(jobs[0].location, "Paris, FR");
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_beesite() {
        let body = r#"{"SearchResult":{"SearchResultCountAll":1,"SearchResultItems":[{"MatchedObjectId":"42","MatchedObjectDescriptor":{"PositionTitle":"Embedded Engineer","PositionURI":"https://jobs.porsche.com/42","PublicationStartDate":"2026-02-01","PositionFormattedDescription":[{"Content":"AUTOSAR C++"}],"PositionLocation":[{"CityName":"Stuttgart","CountryName":"Germany","CountryCode":"DE"}],"PositionSchedule":[{"Name":"Full-time"}]}}]}}"#;
        let jobs = parse_beesite(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Embedded Engineer");
        assert_eq!(jobs[0].location, "Stuttgart, Germany");
        assert_eq!(jobs[0].employment_type.as_deref(), Some("Full-time"));
    }

    #[test]
    fn test_parse_comeet() {
        let body = r#"[{"uid":"u1","name":"Platform Engineer","company_name":"ComeetCo","url_active_page":"https://www.comeet.com/jobs/co/1","workplace_type":"remote","time_updated":"2026-02-10T10:00:00Z","location":{"city":"Tel Aviv","country":"IL"},"details":[{"name":"Description","value":"<p>Kubernetes and Terraform.</p>"}]}]"#;
        let jobs = parse_comeet(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "ComeetCo");
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_deel() {
        let body = r#"{"careerPageSettings":{"preferredOrganizationName":"Deel Inc"},"jobPostings":[{"id":"job-1","title":"Senior SRE","richtextDescription":"<p>Maintain global infra.</p>","createdAt":"2026-03-01T00:00:00Z","job":{"jobLocations":[{"location":{"name":"Remote - EMEA"}}]}}]}"#;
        let jobs = parse_deel(body, "https://jobs.deel.com/deel");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Deel Inc");
        assert_eq!(
            jobs[0].apply_url,
            "https://jobs.deel.com/deel/job-details/job-1/overview"
        );
    }

    #[test]
    fn test_parse_djinni_ld_json() {
        let html = r#"<script type="application/ld+json">[{"@type":"JobPosting","title":"Go Developer","description":"<p>Backend microservices.</p>","url":"https://djinni.co/jobs/123-go-dev/","datePosted":"2026-03-02","employmentType":"FULL_TIME","jobLocationType":"TELECOMMUTE","hiringOrganization":{"name":"DjinniCo"}}]</script>"#;
        let jobs = parse_djinni(html, "https://djinni.co/jobs/");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Go Developer");
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_coveto_rss() {
        let xml = r#"<rss><channel><title>Jobs</title><item><title>IT Admin</title><link>https://k60360.coveto.de/job-id-1934.html</link><description>Manage Linux servers</description><pubDate>Mon, 01 Jun 2026 10:00:00 +0000</pubDate></item></channel></rss>"#;
        let jobs = parse_coveto(xml, "https://k60360.coveto.de/public/rss/");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "IT Admin");
        assert_eq!(
            jobs[0].apply_url,
            "https://k60360.coveto.de/job-id-1934.html"
        );
    }

    #[test]
    fn test_parse_efinancialcareers() {
        let body = r#"{"data":[{"jobId":"e1","detailsPageUrl":"/jobs-quant-dev/e1","title":"Quant Developer","companyName":"Alpha Fund","postedDate":"2026-04-01","description":"Low-latency C++","employmentType":"PERMANENT","workArrangementType":"REMOTE","minSalary":"150000","maxSalary":"220000","salaryCurrency":"USD","jobLocation":{"displayName":"New York, NY"}}]}"#;
        let jobs = parse_efinancialcareers(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Quant Developer");
        assert_eq!(jobs[0].salary_min, Some(150000));
        assert_eq!(jobs[0].salary_max, Some(220000));
        assert_eq!(jobs[0].currency.as_deref(), Some("USD"));
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_erecruiter_jsonp() {
        let body = r#"{"htm":"<table><tr><td><a href=\"Offer.aspx?oid=99&cfg=abc\">Java Developer</a></td></tr></table>"}"#;
        let jobs = parse_erecruiter(body, "https://skk.erecruiter.pl");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Java Developer");
        assert_eq!(
            jobs[0].apply_url,
            "https://skk.erecruiter.pl/Offer.aspx?oid=99&cfg=abc"
        );
    }
}

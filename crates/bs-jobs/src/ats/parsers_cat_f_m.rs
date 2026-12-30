#![forbid(unsafe_code)]
//! Dedicated pure-Rust ATS and job-board parsers for sources `f`–`m`.
//!
//! License: `AGPL-3.0-only` (Beast Search).
//! Field mappings and endpoint URL shapes adapted from public ATS specs (MIT License).
//! All parsers are zero-key, offline-pure functions over raw HTTP response bodies.

use serde_json::Value;

use crate::facets::enrich_job_facets;
use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{JobRecord, JobTier};

/// Supported parser names in this module (`f`–`m`).
pub const SUPPORTED_CAT_F_M: &[&str] = &[
    "flexprofessionals",
    "fourdayweek",
    "foxconn",
    "freework",
    "garena",
    "getmanfred",
    "getmatch",
    "getonbrd",
    "gupy",
    "hibob",
    "himalayas",
    "hirehive",
    "hiringroom",
    "homerun",
    "ibm",
    "jobicy",
    "join",
    "kalibrr",
    "keka",
    "kenjo",
    "landingjobs",
    "magnit",
    "manatal",
    "mindsight",
    "mycareersfuture",
];

/// Returns the static list of parser names handled by [`dispatch_cat_f_m`].
#[must_use]
pub fn supported_cat_f_m() -> &'static [&'static str] {
    SUPPORTED_CAT_F_M
}

/// Dispatches a raw response body to the matching `f`–`m` ATS parser.
#[must_use]
pub fn dispatch_cat_f_m(name: &str, body: &str, base: &str) -> Option<Vec<JobRecord>> {
    let key = name.trim().to_ascii_lowercase();
    let jobs = match key.as_str() {
        "fourdayweek" | "4dayweek" => parse_fourdayweek(body, base),
        "foxconn" => parse_foxconn(body, base),
        "flexprofessionals" => parse_flexprofessionals(body, base),
        "freework" => parse_freework(body, base),
        "garena" => parse_garena(body, base),
        "getonbrd" => parse_getonbrd(body, base),
        "getmatch" => parse_getmatch(body, base),
        "getmanfred" => parse_getmanfred(body, base),
        "gupy" => parse_gupy(body, base),
        "himalayas" => parse_himalayas(body, base),
        "hibob" => parse_hibob(body, base),
        "hirehive" => parse_hirehive(body, base),
        "hiringroom" => parse_hiringroom(body, base),
        "homerun" => parse_homerun(body, base),
        "ibm" => parse_ibm(body, base),
        "jobicy" => parse_jobicy(body, base),
        "join" => parse_join(body, base),
        "kalibrr" => parse_kalibrr(body, base),
        "keka" => parse_keka(body, base),
        "kenjo" => parse_kenjo(body, base),
        "landingjobs" => parse_landingjobs(body, base),
        "magnit" => parse_magnit(body, base),
        "manatal" => parse_manatal(body, base),
        "mindsight" => parse_mindsight(body, base),
        "mycareersfuture" => parse_mycareersfuture(body, base),
        _ => return None,
    };
    Some(jobs)
}

fn s_val<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn join_non_empty(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

#[allow(clippy::too_many_arguments)]
fn make_record(
    source: &str,
    title: String,
    company: String,
    location: String,
    apply_url: String,
    raw_desc: &str,
    posted: Option<String>,
    country_hint: &str,
    force_remote: Option<bool>,
    work_mode_hint: Option<&str>,
    employment_type_hint: Option<&str>,
    salary_override: Option<(Option<u64>, Option<u64>, String)>,
) -> JobRecord {
    let snippet = strip_html_snippet(raw_desc, 240);
    let parsed_sal = if salary_override.is_some() {
        None
    } else {
        parse_salary(raw_desc).or_else(|| parse_salary(&title))
    };
    let (salary_min, salary_max, currency) = match salary_override {
        Some((mn, mx, cur)) => (mn, mx, Some(cur)),
        None => (
            parsed_sal.as_ref().and_then(|s| s.min),
            parsed_sal.as_ref().and_then(|s| s.max),
            parsed_sal.map(|s| s.currency),
        ),
    };
    let remote =
        force_remote.unwrap_or_else(|| detect_remote(&location, &title, snippet.as_deref()));
    let country = infer_country(&location, country_hint);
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
        source: source.to_string(),
        country,
        snippet,
        tier: JobTier::Ats,
        score: 0.0,
        work_mode: work_mode_hint.map(ToOwned::to_owned),
        seniority: None,
        category: None,
        skills: Vec::new(),
        employment_type: employment_type_hint.map(ToOwned::to_owned),
    };
    enrich_job_facets(&mut record);
    record
}

/// Parses 4dayweek.io v2 JSON (`https://4dayweek.io/api/v2/jobs?page={page}&limit=100`).
#[must_use]
pub fn parse_fourdayweek(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = s_val(item, "title") else {
            continue;
        };
        let company = item
            .get("company")
            .and_then(|c| s_val(c, "name"))
            .unwrap_or("")
            .to_string();
        if company.is_empty() {
            continue;
        }
        let slug = s_val(item, "slug").unwrap_or("");
        let apply_url = s_val(item, "url")
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                if slug.is_empty() {
                    String::new()
                } else {
                    format!("https://4dayweek.io/job/{slug}")
                }
            });
        if apply_url.is_empty() {
            continue;
        }
        let location = item
            .get("locations")
            .and_then(Value::as_array)
            .and_then(|locs| {
                locs.iter()
                    .find(|l| {
                        l.get("is_primary")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                    })
                    .or_else(|| locs.first())
            })
            .map(|l| {
                join_non_empty(&[
                    s_val(l, "city").unwrap_or(""),
                    s_val(l, "country").unwrap_or(""),
                ])
            })
            .unwrap_or_default();
        let desc = s_val(item, "description").unwrap_or("");
        let posted = s_val(item, "posted_at").map(ToOwned::to_owned);
        let work_arr = s_val(item, "work_arrangement").map(|w| w.to_ascii_lowercase());
        let remote = work_arr.as_deref().map(|w| w.contains("remote"));
        let work_mode = match work_arr.as_deref() {
            Some(w) if w.contains("remote") => Some("remote"),
            Some(w) if w.contains("hybrid") => Some("hybrid"),
            Some(w) if w.contains("on-site") || w.contains("onsite") => Some("onsite"),
            _ => None,
        };
        out.push(make_record(
            "fourdayweek",
            title.to_string(),
            company,
            location,
            apply_url,
            desc,
            posted,
            "GLOBAL",
            remote,
            work_mode,
            None,
            None,
        ));
    }
    out
}

/// Parses Foxconn Taiwan portal JSON (`https://recruit.foxconn.com/hh_recruit_tw_api/portal_api/JobVacancies`).
#[must_use]
pub fn parse_foxconn(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(id) = s_val(item, "id") else {
            continue;
        };
        let Some(title) = s_val(item, "job_name") else {
            continue;
        };
        let place = s_val(item, "loc_name").unwrap_or("");
        let location = if place == "其他" {
            String::new()
        } else {
            place.to_string()
        };
        let desc = [
            "desc_4", "desc_1", "desc_2", "desc_3", "desc_5", "desc_6", "desc_7", "desc_8",
            "desc_9", "desc_10", "desc_11",
        ]
        .iter()
        .filter_map(|k| s_val(item, k))
        .collect::<Vec<_>>()
        .join("\n");
        let apply_url =
            format!("https://recruit.foxconn.com/isite-web-tw/main/jobsearch/detail?id={id}");
        out.push(make_record(
            "foxconn",
            title.to_string(),
            "Foxconn".to_string(),
            location,
            apply_url,
            &desc,
            None,
            "TW",
            None,
            None,
            None,
            None,
        ));
    }
    out
}

/// Parses FlexProfessionals WordPress Matador REST JSON
/// (`https://www.flexprofessionalsllc.com/wp-json/wp/v2/matador-job-listings?per_page=100`).
#[must_use]
pub fn parse_flexprofessionals(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let title = item
            .get("title")
            .and_then(|t| s_val(t, "rendered"))
            .unwrap_or("");
        let Some(link) = s_val(item, "link") else {
            continue;
        };
        if title.is_empty() {
            continue;
        }
        let desc = item
            .get("content")
            .and_then(|c| s_val(c, "rendered"))
            .unwrap_or("");
        let posted = s_val(item, "date_gmt").map(|d| format!("{d}Z"));
        out.push(make_record(
            "flexprofessionals",
            title.to_string(),
            "FlexProfessionals".to_string(),
            String::new(),
            link.to_string(),
            desc,
            posted,
            "US",
            None,
            None,
            None,
            None,
        ));
    }
    out
}

/// Parses Free-Work API Platform JSON (`https://api.free-work.com/job_postings?page={page}&itemsPerPage=100`).
#[must_use]
pub fn parse_freework(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val
        .as_array()
        .or_else(|| val.get("hydra:member").and_then(Value::as_array))
        .or_else(|| val.get("member").and_then(Value::as_array))
    else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = s_val(item, "title") else {
            continue;
        };
        let slug = s_val(item, "slug").unwrap_or("");
        let job_slug = item
            .get("job")
            .and_then(|j| s_val(j, "slug"))
            .unwrap_or(slug);
        if job_slug.is_empty() {
            continue;
        }
        let apply_url = format!("https://www.free-work.com/fr/tech-it/job-mission/{job_slug}");
        let company = item
            .get("company")
            .and_then(|c| s_val(c, "name"))
            .unwrap_or("")
            .to_string();
        let location = item
            .get("location")
            .map(|l| {
                join_non_empty(&[
                    s_val(l, "label").unwrap_or(""),
                    s_val(l, "countryCode").unwrap_or(""),
                ])
            })
            .unwrap_or_default();
        let country_hint = item
            .get("location")
            .and_then(|l| s_val(l, "countryCode"))
            .unwrap_or("FR");
        let desc = [s_val(item, "description"), s_val(item, "candidateProfile")]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n");
        let remote_mode = s_val(item, "remoteMode").map(|r| r.to_ascii_lowercase());
        let (remote, work_mode) = match remote_mode.as_deref() {
            Some(r) if r.contains("full") => (Some(true), Some("remote")),
            Some(r) if r.contains("partial") || r.contains("hybrid") => {
                (Some(false), Some("hybrid"))
            }
            Some(r) if r.contains("none") => (Some(false), Some("onsite")),
            _ => (None, None),
        };
        let min_ann = item.get("minAnnualSalary").and_then(Value::as_u64);
        let max_ann = item.get("maxAnnualSalary").and_then(Value::as_u64);
        let cur = s_val(item, "currency").unwrap_or("EUR").to_string();
        let sal = if min_ann.is_some() || max_ann.is_some() {
            Some((min_ann, max_ann, cur))
        } else {
            None
        };
        let posted = s_val(item, "publishedAt").map(ToOwned::to_owned);
        out.push(make_record(
            "freework",
            title.to_string(),
            company,
            location,
            apply_url,
            &desc,
            posted,
            country_hint,
            remote,
            work_mode,
            None,
            sal,
        ));
    }
    out
}

/// Parses Garena careers JSON (`https://careers.garena.com/api/job/list?office=global`).
#[must_use]
pub fn parse_garena(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(id) = s_val(item, "id") else {
            continue;
        };
        let Some(title) = s_val(item, "title") else {
            continue;
        };
        let location = item
            .get("tags")
            .and_then(|t| t.get("location"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let desc = [
            s_val(item, "description"),
            s_val(item, "job_description"),
            s_val(item, "job_requirements"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
        let apply_url = format!("https://careers.garena.com/global/careers/{id}");
        out.push(make_record(
            "garena",
            title.to_string(),
            "Garena".to_string(),
            location,
            apply_url,
            &desc,
            None,
            "SG",
            None,
            None,
            None,
            None,
        ));
    }
    out
}

/// Parses Get on Board JSON:API (`https://www.getonbrd.com/api/v0/categories/{cat}/jobs?per_page=50&page={page}`).
#[must_use]
pub fn parse_getonbrd(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(id) = s_val(item, "id") else {
            continue;
        };
        let Some(attrs) = item.get("attributes") else {
            continue;
        };
        let Some(title) = s_val(attrs, "title") else {
            continue;
        };
        let desc = [
            s_val(attrs, "description"),
            s_val(attrs, "functions"),
            s_val(attrs, "benefits"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
        let location = attrs
            .get("countries")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let modality = s_val(attrs, "remote_modality").map(|m| m.to_ascii_lowercase());
        let (remote, work_mode) = match modality.as_deref() {
            Some(m) if m.contains("fully_remote") || m == "remote" => (Some(true), Some("remote")),
            Some(m) if m.contains("hybrid") || m.contains("remote_local") => {
                (Some(false), Some("hybrid"))
            }
            Some(m) if m.contains("no_remote") => (Some(false), Some("onsite")),
            _ => (None, None),
        };
        let apply_url = format!("https://www.getonbrd.com/jobs/{id}");
        let posted = attrs
            .get("published_at")
            .and_then(Value::as_i64)
            .map(|ts| ts.to_string());
        out.push(make_record(
            "getonbrd",
            title.to_string(),
            String::new(),
            location,
            apply_url,
            &desc,
            posted,
            "GLOBAL",
            remote,
            work_mode,
            None,
            None,
        ));
    }
    out
}

/// Parses getmatch.ru offers JSON (`https://getmatch.ru/api/offers?offset={offset}&limit=100`).
#[must_use]
pub fn parse_getmatch(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(offers) = val.get("offers").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(offers.len());
    for o in offers {
        let Some(title) = s_val(o, "position") else {
            continue;
        };
        let company = o
            .get("company")
            .and_then(|c| s_val(c, "name"))
            .unwrap_or("")
            .to_string();
        let raw_url = s_val(o, "url").unwrap_or("");
        let apply_url = if raw_url.starts_with("http") {
            raw_url.to_string()
        } else if !raw_url.is_empty() {
            format!("https://getmatch.ru{raw_url}")
        } else {
            let Some(id) = o.get("id").and_then(Value::as_i64) else {
                continue;
            };
            format!("https://getmatch.ru/api/offers/{id}")
        };
        let mut labels = Vec::new();
        let mut is_remote = false;
        if let Some(items) = o.get("location_items").and_then(Value::as_array) {
            for li in items {
                if let Some(label) = s_val(li, "label") {
                    labels.push(label);
                }
                if s_val(li, "format") == Some("remote") {
                    is_remote = true;
                }
            }
        }
        let location = labels.join(", ");
        let desc = s_val(o, "description")
            .or_else(|| s_val(o, "offer_description"))
            .unwrap_or("");
        let posted = s_val(o, "published_at").map(ToOwned::to_owned);
        out.push(make_record(
            "getmatch",
            title.to_string(),
            company,
            location,
            apply_url,
            desc,
            posted,
            "RU",
            if is_remote { Some(true) } else { None },
            if is_remote { Some("remote") } else { None },
            None,
            None,
        ));
    }
    out
}

/// Parses Manfred public offers JSON (`https://www.getmanfred.com/api/v2/public/offers?lang=ES`).
#[must_use]
pub fn parse_getmanfred(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(offers) = val.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(offers.len());
    for o in offers {
        if let Some(status) = s_val(o, "status")
            && !status.eq_ignore_ascii_case("ACTIVE")
        {
            continue;
        }
        let Some(id) = o.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let Some(title) = s_val(o, "position") else {
            continue;
        };
        let slug = s_val(o, "slug").unwrap_or("");
        let apply_url = format!("https://www.getmanfred.com/ofertas-empleo/{id}/{slug}");
        let company = o
            .get("company")
            .and_then(|c| s_val(c, "name"))
            .unwrap_or("")
            .to_string();
        let location = o
            .get("locations")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        let pct = o
            .get("remotePercentage")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let (remote, work_mode) = match pct {
            100.. => (Some(true), Some("remote")),
            1..=99 => (Some(false), Some("hybrid")),
            _ => (Some(false), Some("onsite")),
        };
        let desc = [
            s_val(o, "introduction"),
            s_val(o, "whatWillYouDo"),
            s_val(o, "whatTheyAskFor"),
            s_val(o, "howWillYouDoIt"),
            s_val(o, "whatOffering"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
        let posted = s_val(o, "updatedAt").map(ToOwned::to_owned);
        out.push(make_record(
            "getmanfred",
            title.to_string(),
            company,
            location,
            apply_url,
            &desc,
            posted,
            "ES",
            remote,
            work_mode,
            None,
            None,
        ));
    }
    out
}

/// Parses Gupy public jobs JSON (`https://private-api.gupy.io/job-publication/public/jobs?subdomain={board}`).
#[must_use]
pub fn parse_gupy(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let board = base.trim().trim_end_matches('/');
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(id) = item.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let Some(title) = s_val(item, "name") else {
            continue;
        };
        let location = join_non_empty(&[
            s_val(item, "addressCity").unwrap_or(""),
            s_val(item, "addressStateShortName").unwrap_or(""),
            s_val(item, "addressCountry").unwrap_or(""),
        ]);
        let remote_working = item
            .get("remoteWorking")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let wp = s_val(item, "workplaceType").map(|w| w.to_ascii_lowercase());
        let work_mode = match wp.as_deref() {
            Some("remote") => Some("remote"),
            Some("hybrid") => Some("hybrid"),
            Some("on-site") | Some("onsite") => Some("onsite"),
            _ if remote_working => Some("remote"),
            _ => None,
        };
        let apply_url = if board.starts_with("http") {
            format!("{board}/jobs/{id}")
        } else if !board.is_empty() {
            format!("https://{board}.gupy.io/jobs/{id}")
        } else {
            format!("https://portal.gupy.io/jobs/{id}")
        };
        let desc = [
            s_val(item, "description"),
            s_val(item, "responsibilities"),
            s_val(item, "prerequisites"),
            s_val(item, "relevantExperiences"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
        let posted = s_val(item, "publishedAt").map(ToOwned::to_owned);
        out.push(make_record(
            "gupy",
            title.to_string(),
            board.to_string(),
            location,
            apply_url,
            &desc,
            posted,
            "BR",
            Some(remote_working || work_mode == Some("remote")),
            work_mode,
            None,
            None,
        ));
    }
    out
}

/// Parses Himalayas remote jobs JSON (`https://himalayas.app/jobs/api?limit=20&offset={offset}`).
#[must_use]
pub fn parse_himalayas(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = s_val(item, "title") else {
            continue;
        };
        let Some(apply_url) = s_val(item, "applicationLink").or_else(|| s_val(item, "guid")) else {
            continue;
        };
        let mut company = s_val(item, "companyName").unwrap_or("").to_string();
        if company.eq_ignore_ascii_case("name") || company.is_empty() {
            company = s_val(item, "companySlug").unwrap_or("").to_string();
        }
        if company.is_empty() {
            continue;
        }
        let location = item
            .get("locationRestrictions")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_else(|| "Remote".to_string());
        let desc = s_val(item, "description").unwrap_or("");
        let posted = item
            .get("pubDate")
            .and_then(Value::as_i64)
            .map(|ts| ts.to_string());
        out.push(make_record(
            "himalayas",
            title.to_string(),
            company,
            location,
            apply_url.to_string(),
            desc,
            posted,
            "GLOBAL",
            Some(true),
            Some("remote"),
            None,
            None,
        ));
    }
    out
}

/// Parses HiBob careers JSON (`https://{board}.careers.hibob.com/api/job-ad`).
#[must_use]
pub fn parse_hibob(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("jobAdDetails").and_then(Value::as_array) else {
        return Vec::new();
    };
    let board = base.trim().trim_end_matches('/');
    let mut out = Vec::with_capacity(items.len());
    for ad in items {
        let Some(id) = s_val(ad, "id") else {
            continue;
        };
        let Some(title) = s_val(ad, "title") else {
            continue;
        };
        let apply_url = if board.starts_with("http") {
            format!("{board}/jobs/{id}")
        } else {
            format!("https://{board}.careers.hibob.com/jobs/{id}")
        };
        let location = join_non_empty(&[
            s_val(ad, "site").unwrap_or(""),
            s_val(ad, "country").unwrap_or(""),
        ]);
        let desc = [
            s_val(ad, "description"),
            s_val(ad, "responsibilities"),
            s_val(ad, "requirements"),
            s_val(ad, "benefits"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
        let wp = s_val(ad, "workspaceType").map(|w| w.to_ascii_lowercase());
        let (remote, work_mode) = match wp.as_deref() {
            Some(w) if w.contains("remote") => (Some(true), Some("remote")),
            Some(w) if w.contains("hybrid") => (Some(false), Some("hybrid")),
            Some(w) if w.contains("on-site") || w.contains("onsite") => {
                (Some(false), Some("onsite"))
            }
            _ => (None, None),
        };
        let posted = s_val(ad, "publishedAt").map(ToOwned::to_owned);
        out.push(make_record(
            "hibob",
            title.to_string(),
            board.to_string(),
            location,
            apply_url,
            &desc,
            posted,
            "GLOBAL",
            remote,
            work_mode,
            None,
            None,
        ));
    }
    out
}

/// Parses HireHive v2 jobs JSON (`https://{board}.hirehive.com/api/v2/jobs?page={page}&page_size=100`).
#[must_use]
pub fn parse_hirehive(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    let board = base.trim().trim_end_matches('/');
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = s_val(item, "title") else {
            continue;
        };
        let Some(apply_url) = s_val(item, "hostedUrl").or_else(|| s_val(item, "hosted_url")) else {
            continue;
        };
        let location = s_val(item, "location").unwrap_or("").to_string();
        let desc = s_val(item, "description").unwrap_or("");
        let posted = s_val(item, "publishedAt")
            .or_else(|| s_val(item, "published_at"))
            .map(ToOwned::to_owned);
        out.push(make_record(
            "hirehive",
            title.to_string(),
            board.to_string(),
            location,
            apply_url.to_string(),
            desc,
            posted,
            "GLOBAL",
            None,
            None,
            None,
            None,
        ));
    }
    out
}

/// Parses HiringRoom pager JSON (`https://{board}.hiringroom.com/jobs/getVacanciesForPortal/{page}`).
#[must_use]
pub fn parse_hiringroom(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(html) = val.get("data").and_then(|d| s_val(d, "htmlContent")) else {
        return Vec::new();
    };
    let board = base.trim().trim_end_matches('/');
    let mut out = Vec::new();
    // Minimal extraction from vacancy anchor links in the HTML fragment.
    for chunk in html.split("href=\"").skip(1) {
        let Some(end_q) = chunk.find('"') else {
            continue;
        };
        let href = &chunk[..end_q];
        if !href.contains("/jobs/get_vacancy/") {
            continue;
        }
        let apply_url = if href.starts_with("http") {
            href.to_string()
        } else {
            format!("https://{board}.hiringroom.com{href}")
        };
        let rest = &chunk[end_q + 1..];
        let text_snippet = rest.split("</a>").next().unwrap_or("");
        let title = strip_html_snippet(text_snippet, 120).unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        out.push(make_record(
            "hiringroom",
            title,
            board.to_string(),
            String::new(),
            apply_url,
            "",
            None,
            "GLOBAL",
            None,
            None,
            None,
            None,
        ));
    }
    out
}

fn xml_tag_text<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let end = start + block[start..].find(&close)?;
    let inner = block[start..end].trim();
    let inner = inner
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(inner)
        .trim();
    if inner.is_empty() { None } else { Some(inner) }
}

/// Parses Homerun Atom XML feed (`https://feed.homerun.co/{board}`).
#[must_use]
pub fn parse_homerun(body: &str, base: &str) -> Vec<JobRecord> {
    let board = base.trim().trim_end_matches('/');
    let mut out = Vec::new();
    for entry in body.split("<entry>").skip(1) {
        let Some(end) = entry.find("</entry>") else {
            continue;
        };
        let block = &entry[..end];
        let Some(title) = xml_tag_text(block, "title") else {
            continue;
        };
        let apply_url = block
            .split("<link ")
            .skip(1)
            .find(|l| l.contains("rel=\"alternate\""))
            .and_then(|l| {
                let s = l.find("href=\"")? + 6;
                let e = s + l[s..].find('"')?;
                Some(l[s..e].trim().to_string())
            })
            .or_else(|| xml_tag_text(block, "id").map(ToOwned::to_owned))
            .unwrap_or_default();
        if apply_url.is_empty() {
            continue;
        }
        let location = block
            .split("<location>")
            .nth(1)
            .and_then(|l| xml_tag_text(l, "name"))
            .unwrap_or("")
            .to_string();
        let desc = xml_tag_text(block, "content")
            .or_else(|| xml_tag_text(block, "description"))
            .unwrap_or("");
        let posted = xml_tag_text(block, "updated").map(ToOwned::to_owned);
        out.push(make_record(
            "homerun",
            title.to_string(),
            board.to_string(),
            location,
            apply_url,
            desc,
            posted,
            "NL",
            None,
            None,
            None,
            None,
        ));
    }
    out
}

/// Parses IBM careers Elasticsearch API JSON (`https://www-api.ibm.com/search/api/v2`).
#[must_use]
pub fn parse_ibm(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(hits) = val
        .get("hits")
        .and_then(|h| h.get("hits"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(hits.len());
    for hit in hits {
        let Some(src) = hit.get("_source") else {
            continue;
        };
        let Some(job_id) = src.get("field_text_01").and_then(Value::as_i64) else {
            continue;
        };
        let Some(title) = s_val(src, "title") else {
            continue;
        };
        let apply_url = format!("https://careers.ibm.com/careers/JobDetail?jobId={job_id}");
        let location = join_non_empty(&[
            s_val(src, "field_keyword_19").unwrap_or(""),
            s_val(src, "field_keyword_05").unwrap_or(""),
        ]);
        let wm = s_val(src, "field_keyword_17").map(|w| w.to_ascii_lowercase());
        let (remote, work_mode) = match wm.as_deref() {
            Some("remote") => (Some(true), Some("remote")),
            Some("hybrid") => (Some(false), Some("hybrid")),
            _ => (None, None),
        };
        let desc = s_val(src, "body").unwrap_or("");
        let posted = s_val(src, "dcdate").map(ToOwned::to_owned);
        out.push(make_record(
            "ibm",
            title.to_string(),
            "IBM".to_string(),
            location,
            apply_url,
            desc,
            posted,
            "GLOBAL",
            remote,
            work_mode,
            None,
            None,
        ));
    }
    out
}

/// Parses Jobicy remote jobs JSON (`https://jobicy.com/api/v2/remote-jobs?count=50`).
#[must_use]
pub fn parse_jobicy(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = s_val(item, "jobTitle") else {
            continue;
        };
        let Some(company) = s_val(item, "companyName") else {
            continue;
        };
        let Some(apply_url) = s_val(item, "url") else {
            continue;
        };
        let location = s_val(item, "jobGeo").unwrap_or("Remote").to_string();
        let desc = s_val(item, "jobDescription").unwrap_or("");
        let posted = s_val(item, "pubDate").map(ToOwned::to_owned);
        out.push(make_record(
            "jobicy",
            title.to_string(),
            company.to_string(),
            location,
            apply_url.to_string(),
            desc,
            posted,
            "GLOBAL",
            Some(true),
            Some("remote"),
            None,
            None,
        ));
    }
    out
}

/// Parses Join.com GraphQL JSON response (`publicJobs.items`).
#[must_use]
pub fn parse_join(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val
        .get("data")
        .and_then(|d| d.get("publicJobs"))
        .or_else(|| val.get("publicJobs"))
        .and_then(|p| p.get("items"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let company = base.trim().trim_end_matches('/');
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(title) = s_val(item, "title") else {
            continue;
        };
        let Some(id_param) = s_val(item, "idParam") else {
            continue;
        };
        let apply_url = if company.is_empty() {
            format!("https://join.com/companies/job/{id_param}")
        } else {
            format!("https://join.com/companies/{company}/{id_param}")
        };
        let location = item
            .get("city")
            .map(|c| {
                join_non_empty(&[
                    s_val(c, "cityName").unwrap_or(""),
                    s_val(c, "countryName").unwrap_or(""),
                ])
            })
            .unwrap_or_default();
        let wp = s_val(item, "workplaceType").map(|w| w.to_ascii_lowercase());
        let (remote, work_mode) = match wp.as_deref() {
            Some("remote") => (Some(true), Some("remote")),
            Some("hybrid") => (Some(false), Some("hybrid")),
            Some("onsite") | Some("on_site") => (Some(false), Some("onsite")),
            _ => (None, None),
        };
        let posted = s_val(item, "createdAt").map(ToOwned::to_owned);
        out.push(make_record(
            "join",
            title.to_string(),
            company.to_string(),
            location,
            apply_url,
            "",
            posted,
            "DE",
            remote,
            work_mode,
            None,
            None,
        ));
    }
    out
}

/// Parses Kalibrr search JSON (`https://www.kalibrr.com/kjs/job_board/search`).
#[must_use]
pub fn parse_kalibrr(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(jobs.len());
    for j in jobs {
        let Some(id) = j.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let Some(title) = s_val(j, "name") else {
            continue;
        };
        let company = s_val(j, "company_name")
            .or_else(|| j.get("company").and_then(|c| s_val(c, "name")))
            .unwrap_or("")
            .to_string();
        let code = j
            .get("company")
            .and_then(|c| s_val(c, "code"))
            .unwrap_or("company");
        let slug = s_val(j, "slug").unwrap_or("job");
        let apply_url = format!("https://www.kalibrr.com/c/{code}/jobs/{id}/{slug}");
        let location = j
            .get("google_location")
            .and_then(|g| g.get("address_components"))
            .map(|a| {
                join_non_empty(&[
                    s_val(a, "city").unwrap_or(""),
                    s_val(a, "region").unwrap_or(""),
                    s_val(a, "country").unwrap_or(""),
                ])
            })
            .unwrap_or_default();
        let is_wfh = j
            .get("is_work_from_home")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let is_hybrid = j.get("is_hybrid").and_then(Value::as_bool).unwrap_or(false);
        let work_mode = if is_wfh {
            Some("remote")
        } else if is_hybrid {
            Some("hybrid")
        } else {
            None
        };
        let desc = [s_val(j, "description"), s_val(j, "qualifications")]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n");
        let posted = s_val(j, "activation_date").map(ToOwned::to_owned);
        out.push(make_record(
            "kalibrr",
            title.to_string(),
            company,
            location,
            apply_url,
            &desc,
            posted,
            "GLOBAL",
            if is_wfh { Some(true) } else { None },
            work_mode,
            None,
            None,
        ));
    }
    out
}

/// Parses Keka active jobs JSON (`https://{board}.keka.com/careers/api/jobs/default/active`).
#[must_use]
pub fn parse_keka(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    let board = base.trim().trim_end_matches('/');
    let mut out = Vec::with_capacity(items.len());
    for p in items {
        let Some(id) = p.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let Some(title) = s_val(p, "title") else {
            continue;
        };
        let apply_url = if board.starts_with("http") {
            format!("{board}/jobdetails/{id}")
        } else {
            format!("https://{board}.keka.com/careers/jobdetails/{id}")
        };
        let location = p
            .get("jobLocations")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .map(|l| {
                join_non_empty(&[
                    s_val(l, "city").unwrap_or(""),
                    s_val(l, "state").unwrap_or(""),
                    s_val(l, "countryName").unwrap_or(""),
                ])
            })
            .unwrap_or_default();
        let emp = if p.get("jobType").and_then(Value::as_i64) == Some(2) {
            Some("full_time")
        } else {
            Some("part_time")
        };
        let desc = s_val(p, "description").unwrap_or("");
        let posted = s_val(p, "publishedOn").map(ToOwned::to_owned);
        out.push(make_record(
            "keka",
            title.to_string(),
            board.to_string(),
            location,
            apply_url,
            desc,
            posted,
            "IN",
            None,
            None,
            emp,
            None,
        ));
    }
    out
}

/// Parses Kenjo career-site positions JSON
/// (`https://{board}.kenjo.io/api/controller/career-site/public/{board}/positions`).
#[must_use]
pub fn parse_kenjo(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("activePositions").and_then(Value::as_array) else {
        return Vec::new();
    };
    let site_company = s_val(&val, "companyName").unwrap_or(base).to_string();
    let board = base.trim().trim_end_matches('/');
    let mut out = Vec::with_capacity(items.len());
    for p in items {
        let Some(title) = s_val(p, "jobTitle") else {
            continue;
        };
        let Some(custom_url) = s_val(p, "customUrl") else {
            continue;
        };
        let company = s_val(p, "companyName").unwrap_or(&site_company).to_string();
        let apply_url = if board.starts_with("http") {
            format!("{board}/{custom_url}")
        } else {
            format!("https://{board}.kenjo.io/{custom_url}")
        };
        let location = p
            .get("officeAddress")
            .map(|a| {
                join_non_empty(&[
                    s_val(a, "city").unwrap_or(""),
                    s_val(a, "country").unwrap_or(""),
                ])
            })
            .filter(|s| !s.is_empty())
            .or_else(|| s_val(p, "officeName").map(ToOwned::to_owned))
            .unwrap_or_default();
        let desc = p
            .get("jobDescription")
            .and_then(|d| s_val(d, "html"))
            .unwrap_or("");
        let posted = s_val(p, "datePosted").map(ToOwned::to_owned);
        out.push(make_record(
            "kenjo",
            title.to_string(),
            company,
            location,
            apply_url,
            desc,
            posted,
            "DE",
            None,
            None,
            None,
            None,
        ));
    }
    out
}

/// Parses Landing.jobs API JSON (`https://landing.jobs/api/v1/jobs`).
#[must_use]
pub fn parse_landingjobs(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for p in items {
        let Some(title) = s_val(p, "title") else {
            continue;
        };
        let Some(apply_url) = s_val(p, "url") else {
            continue;
        };
        let Some(after_at) = apply_url.split("/at/").nth(1) else {
            continue;
        };
        let Some(company_slug) = after_at.split('/').next().filter(|s| !s.is_empty()) else {
            continue;
        };
        let company = company_slug.replace('-', " ");
        let location = p
            .get("locations")
            .and_then(Value::as_array)
            .map(|locs| {
                locs.iter()
                    .map(|l| {
                        join_non_empty(&[
                            s_val(l, "city").unwrap_or(""),
                            s_val(l, "country_code").unwrap_or(""),
                        ])
                    })
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        let remote = p.get("remote").and_then(Value::as_bool);
        let desc = [
            s_val(p, "role_description"),
            s_val(p, "main_requirements"),
            s_val(p, "nice_to_have"),
            s_val(p, "perks"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
        let posted = s_val(p, "published_at")
            .or_else(|| s_val(p, "created_at"))
            .map(ToOwned::to_owned);
        out.push(make_record(
            "landingjobs",
            title.to_string(),
            company,
            location,
            apply_url.to_string(),
            &desc,
            posted,
            "EU",
            remote,
            if remote == Some(true) {
                Some("remote")
            } else {
                None
            },
            None,
            None,
        ));
    }
    out
}

/// Parses Magnit Tech vacancies JSON (`https://magnit.tech/api/v1/vacancy?page={page}&per_page=50`).
#[must_use]
pub fn parse_magnit(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val
        .as_array()
        .or_else(|| val.get("data").and_then(Value::as_array))
        .or_else(|| val.get("items").and_then(Value::as_array))
    else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let Some(id) = it.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let Some(title) = s_val(it, "title") else {
            continue;
        };
        let location = s_val(it, "location")
            .map(ToOwned::to_owned)
            .or_else(|| {
                it.get("work_formats").and_then(Value::as_array).map(|wf| {
                    wf.iter()
                        .filter_map(|w| s_val(w, "name"))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
            })
            .unwrap_or_default();
        let desc = [
            s_val(it, "description"),
            s_val(it, "about_product"),
            s_val(it, "tasks"),
            s_val(it, "skills"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
        let emp = if it
            .get("is_internship")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            Some("internship")
        } else {
            None
        };
        let apply_url = format!("https://magnit.tech/vacancies/{id}");
        out.push(make_record(
            "magnit",
            title.to_string(),
            "Magnit Tech".to_string(),
            location,
            apply_url,
            &desc,
            None,
            "RU",
            None,
            None,
            emp,
            None,
        ));
    }
    out
}

/// Parses Manatal career-page API JSON
/// (`https://open.api.manatal.com/open/v3/career-page/{board}/jobs/`).
#[must_use]
pub fn parse_manatal(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(results) = val.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let board = base.trim().trim_end_matches('/');
    let mut out = Vec::with_capacity(results.len());
    for p in results {
        let Some(hash) = s_val(p, "hash") else {
            continue;
        };
        let Some(title) = s_val(p, "position_name") else {
            continue;
        };
        let apply_url = format!("https://www.careers-page.com/{board}/job/{hash}");
        let location = s_val(p, "location_display")
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                join_non_empty(&[
                    s_val(p, "city").unwrap_or(""),
                    s_val(p, "state").unwrap_or(""),
                    s_val(p, "country").unwrap_or(""),
                ])
            });
        let is_remote = p.get("is_remote").and_then(Value::as_bool).unwrap_or(false);
        let emp = match s_val(p, "contract_details") {
            Some("full_time") => Some("full_time"),
            Some("part_time") => Some("part_time"),
            Some("contract" | "temporary" | "freelance") => Some("contract"),
            Some("internship") => Some("internship"),
            _ => None,
        };
        let desc = s_val(p, "description").unwrap_or("");
        out.push(make_record(
            "manatal",
            title.to_string(),
            board.to_string(),
            location,
            apply_url,
            desc,
            None,
            "GLOBAL",
            if is_remote { Some(true) } else { None },
            if is_remote { Some("remote") } else { None },
            emp,
            None,
        ));
    }
    out
}

/// Parses Mindsight `__NEXT_DATA__` JSON (`https://oportunidades.mindsight.com.br/{board}`).
#[must_use]
pub fn parse_mindsight(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(posts) = val
        .get("props")
        .and_then(|p| p.get("pageProps"))
        .and_then(|pp| pp.get("publicJobPostings"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let board = base.trim().trim_end_matches('/');
    let mut out = Vec::with_capacity(posts.len());
    for p in posts {
        let status = s_val(p, "status").unwrap_or("IN_PROGRESS");
        if status != "IN_PROGRESS" {
            continue;
        }
        let Some(id) = p.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let Some(title) = s_val(p, "name") else {
            continue;
        };
        let apply_url = format!("https://oportunidades.mindsight.com.br/{board}/{id}");
        let location = join_non_empty(&[
            s_val(p, "city").unwrap_or(""),
            s_val(p, "state").unwrap_or(""),
            s_val(p, "country").unwrap_or(""),
        ]);
        let (remote, work_mode) = match s_val(p, "work_model") {
            Some("REMOTE") => (Some(true), Some("remote")),
            Some("HYBRID") => (Some(false), Some("hybrid")),
            Some("IN_PERSON") => (Some(false), Some("onsite")),
            _ => (None, None),
        };
        let posted = s_val(p, "external_publication_start_at")
            .or_else(|| s_val(p, "created_at"))
            .map(ToOwned::to_owned);
        out.push(make_record(
            "mindsight",
            title.to_string(),
            board.to_string(),
            location,
            apply_url,
            "",
            posted,
            "BR",
            remote,
            work_mode,
            None,
            None,
        ));
    }
    out
}

/// Parses MyCareersFuture v2 JSON (`https://api.mycareersfuture.gov.sg/v2/jobs?limit=100&page={page}`).
#[must_use]
pub fn parse_mycareersfuture(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(results) = val.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(results.len());
    for p in results {
        let Some(uuid) = s_val(p, "uuid") else {
            continue;
        };
        let Some(title) = s_val(p, "title") else {
            continue;
        };
        let Some(company) = p.get("postedCompany").and_then(|c| s_val(c, "name")) else {
            continue;
        };
        let apply_url = format!("https://www.mycareersfuture.gov.sg/job/{uuid}");
        let location = p
            .get("address")
            .and_then(|a| {
                if a.get("isOverseas")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    s_val(a, "overseasCountry").map(ToOwned::to_owned)
                } else {
                    Some("Singapore".to_string())
                }
            })
            .unwrap_or_else(|| "Singapore".to_string());
        let sal = p.get("salary").and_then(|s| {
            let period = s.get("type").and_then(|t| s_val(t, "salaryType"))?;
            let mult = match period {
                "Monthly" => 12.0,
                "Annually" | "Yearly" => 1.0,
                "Daily" => 260.0,
                "Hourly" => 2080.0,
                _ => return None,
            };
            let min = s
                .get("minimum")
                .and_then(Value::as_f64)
                .map(|v| (v * mult) as u64);
            let max = s
                .get("maximum")
                .and_then(Value::as_f64)
                .map(|v| (v * mult) as u64);
            if min.is_some() || max.is_some() {
                Some((min, max, "SGD".to_string()))
            } else {
                None
            }
        });
        let desc = s_val(p, "description").unwrap_or("");
        let posted = p
            .get("metadata")
            .and_then(|m| s_val(m, "newPostingDate"))
            .map(ToOwned::to_owned);
        out.push(make_record(
            "mycareersfuture",
            title.to_string(),
            company.to_string(),
            location,
            apply_url,
            desc,
            posted,
            "SG",
            None,
            None,
            None,
            sal,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_supported_and_dispatch_count() {
        assert_eq!(supported_cat_f_m().len(), 25);
        assert!(dispatch_cat_f_m("unknown_source_xyz", "{}", "").is_none());
    }

    #[test]
    fn test_parse_fourdayweek() {
        let body = r#"{
            "data": [{
                "id": "1",
                "slug": "rust-eng",
                "title": "Senior Rust Engineer",
                "company": { "name": "Acme" },
                "work_arrangement": "Remote",
                "posted_at": "2026-01-01",
                "description": "<p>Build distributed systems in Rust.</p>",
                "locations": [{ "city": "Berlin", "country": "Germany", "is_primary": true }]
            }],
            "has_more": false
        }"#;
        let jobs = parse_fourdayweek(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Acme");
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].apply_url, "https://4dayweek.io/job/rust-eng");
    }

    #[test]
    fn test_parse_foxconn() {
        let body = r#"[{
            "id": "0123456789abcdef0123456789abcdef",
            "job_name": "Backend Engineer",
            "loc_name": "Taipei",
            "desc_4": "Build internal APIs"
        }]"#;
        let jobs = parse_foxconn(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Foxconn");
        assert_eq!(jobs[0].location, "Taipei");
    }

    #[test]
    fn test_parse_garena() {
        let body = r#"{"jobs":[{"id":"42","title":"Platform Engineer","tags":{"location":["Singapore"]}}]}"#;
        let jobs = parse_garena(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].apply_url,
            "https://careers.garena.com/global/careers/42"
        );
    }

    #[test]
    fn test_parse_getmanfred() {
        let body = r#"[
            {"id":10,"slug":"sr-go","position":"Senior Go Developer","status":"ACTIVE","locations":["Madrid"],"remotePercentage":100,"updatedAt":"2026-01-02","company":{"name":"ManfredCo"},"introduction":"Great role"},
            {"id":11,"slug":"old","position":"Closed Role","status":"CLOSED","company":{"name":"X"}}
        ]"#;
        let jobs = parse_getmanfred(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "ManfredCo");
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_himalayas() {
        let body = r#"{"totalCount":1,"jobs":[{"title":"Rust Dev","companyName":"name","companySlug":"talentcross","applicationLink":"https://himalayas.app/jobs/1","guid":"1","locationRestrictions":["Worldwide"],"description":"Remote Rust job","pubDate":1700000000}]}"#;
        let jobs = parse_himalayas(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "talentcross");
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_hibob() {
        let body = r#"{"jobAdDetails":[{"id":"abc","title":"SRE","site":"London","country":"UK","description":"<p>Run k8s</p>","workspaceType":"Hybrid","publishedAt":"2026-02-01"}]}"#;
        let jobs = parse_hibob(body, "acme");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].apply_url, "https://acme.careers.hibob.com/jobs/abc");
        assert_eq!(jobs[0].work_mode.as_deref(), Some("hybrid"));
    }

    #[test]
    fn test_parse_homerun_atom() {
        let xml = r#"<feed><entry><id>123</id><title>Designer</title><link rel="alternate" href="https://acme.homerun.co/designer"/><location><name>Amsterdam</name></location><content>Design UI</content><updated>2026-03-01</updated></entry></feed>"#;
        let jobs = parse_homerun(xml, "acme");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Designer");
        assert_eq!(jobs[0].location, "Amsterdam");
    }

    #[test]
    fn test_parse_ibm() {
        let body = r#"{"hits":{"hits":[{"_source":{"field_text_01":999,"title":"Cloud Architect","body":"IBM Cloud","dcdate":"2026-01-10","field_keyword_05":"India","field_keyword_17":"Hybrid","field_keyword_19":"Bangalore, IN"}}]}}"#;
        let jobs = parse_ibm(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].apply_url,
            "https://careers.ibm.com/careers/JobDetail?jobId=999"
        );
        assert_eq!(jobs[0].work_mode.as_deref(), Some("hybrid"));
    }

    #[test]
    fn test_parse_jobicy() {
        let body = r#"{"jobs":[{"id":7,"url":"https://jobicy.com/jobs/7","jobTitle":"Rust Engineer","companyName":"RemoteCo","jobGeo":"USA","jobDescription":"<p>Rust</p>","pubDate":"2026-01-05"}]}"#;
        let jobs = parse_jobicy(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "RemoteCo");
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_manatal() {
        let body = r#"{"results":[{"hash":"h1","position_name":"Data Engineer","description":"SQL and Python","city":"Berlin","country":"Germany","is_remote":true,"contract_details":"full_time"}]}"#;
        let jobs = parse_manatal(body, "acme");
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].apply_url,
            "https://www.careers-page.com/acme/job/h1"
        );
        assert_eq!(jobs[0].employment_type.as_deref(), Some("full_time"));
    }

    #[test]
    fn test_parse_mycareersfuture() {
        let body = r#"{"results":[{"uuid":"u-1","title":"Software Engineer","description":"TypeScript APIs","postedCompany":{"name":"GovTech"},"address":{"isOverseas":false},"metadata":{"newPostingDate":"2026-01-01"},"salary":{"minimum":6000,"maximum":9000,"type":{"salaryType":"Monthly"}}}]}"#;
        let jobs = parse_mycareersfuture(body, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].salary_min, Some(72000));
        assert_eq!(jobs[0].salary_max, Some(108000));
        assert_eq!(jobs[0].currency.as_deref(), Some("SGD"));
    }
}

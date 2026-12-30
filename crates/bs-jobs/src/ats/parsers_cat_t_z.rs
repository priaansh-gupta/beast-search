#![forbid(unsafe_code)]
// SPDX-License-Identifier: AGPL-3.0-only
// Ported from public ATS endpoint specifications internal/ingest/sources/ (t–z adapters).
// Preserves each Go adapter's exact endpoint URL shape and JSON/XML/HTML field names/paths.

//! Dedicated pure-Rust parsers for `t`–`z` zero-key ATS/job-board adapters from public ATS specs.

use serde_json::Value;

use crate::facets::enrich_job_facets;
use crate::normalize::{detect_remote, infer_country, parse_salary, strip_html_snippet};
use crate::types::{JobRecord, JobTier};

/// Supported parser names in this module.
pub const SUPPORTED_CAT_T_Z: &[&str] = &[
    "taleez",
    "talentadore",
    "talenthr",
    "talentlyft",
    "talentstorm",
    "teamex",
    "techtree",
    "tecla",
    "telegramcareers",
    "tenml",
    "topco",
    "traffit",
    "trakstar",
    "trudvsem",
    "twogis",
    "unstop",
    "uzum",
    "vention",
    "werecruit",
    "workable",
    "workablemarketplace",
    "workingnomads",
    "wpyoast",
    "yandex",
    "yandexcrowd",
    "zoho",
];

/// Returns the list of `t`–`z` adapter names handled by this module.
#[must_use]
pub fn supported_cat_t_z() -> &'static [&'static str] {
    SUPPORTED_CAT_T_Z
}

/// Dispatches `body` to the dedicated parser for `name`, if present in `t`–`z`.
#[must_use]
pub fn dispatch_cat_t_z(name: &str, body: &str, base: &str) -> Option<Vec<JobRecord>> {
    match name.trim().to_ascii_lowercase().as_str() {
        "taleez" => Some(parse_taleez(body, base)),
        "talentadore" => Some(parse_talentadore(body, base)),
        "talenthr" => Some(parse_talenthr(body, base)),
        "talentlyft" => Some(parse_talentlyft(body, base)),
        "talentstorm" => Some(parse_talentstorm(body, base)),
        "teamex" => Some(parse_teamex(body, base)),
        "techtree" => Some(parse_techtree(body, base)),
        "tecla" => Some(parse_tecla(body, base)),
        "telegramcareers" => Some(parse_telegramcareers(body, base)),
        "tenml" => Some(parse_tenml(body, base)),
        "topco" => Some(parse_topco(body, base)),
        "traffit" => Some(parse_traffit(body, base)),
        "trakstar" => Some(parse_trakstar(body, base)),
        "trudvsem" => Some(parse_trudvsem(body, base)),
        "twogis" | "2gis" => Some(parse_twogis(body, base)),
        "unstop" => Some(parse_unstop(body, base)),
        "uzum" => Some(parse_uzum(body, base)),
        "vention" => Some(parse_vention(body, base)),
        "werecruit" => Some(parse_werecruit(body, base)),
        "workable" => Some(parse_workable(body, base)),
        "workablemarketplace" => Some(parse_workablemarketplace(body, base)),
        "workingnomads" => Some(parse_workingnomads(body, base)),
        "wpyoast" => Some(parse_wpyoast(body, base)),
        "yandex" => Some(parse_yandex(body, base)),
        "yandexcrowd" => Some(parse_yandexcrowd(body, base)),
        "zoho" | "zohorecruit" => Some(parse_zoho(body, base)),
        _ => None,
    }
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("").trim()
}

fn non_empty(items: &[&str], sep: &str) -> String {
    items
        .iter()
        .copied()
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(sep)
}

#[allow(clippy::too_many_arguments)]
fn make_record(
    source: &str,
    title: &str,
    company: &str,
    location: &str,
    apply_url: &str,
    raw_desc: &str,
    posted: Option<String>,
    remote: bool,
    work_mode: Option<&str>,
    employment_type: Option<&str>,
    salary_min: Option<f64>,
    salary_max: Option<f64>,
    currency: Option<String>,
    country_hint: &str,
) -> JobRecord {
    let snippet = strip_html_snippet(raw_desc, 240);
    let parsed_sal = if salary_min.is_none() && salary_max.is_none() {
        parse_salary(raw_desc).or_else(|| parse_salary(title))
    } else {
        None
    };
    let is_remote = remote || detect_remote(location, title, snippet.as_deref());
    let mut rec = JobRecord {
        title: title.trim().to_string(),
        company: company.trim().to_string(),
        location: location.trim().to_string(),
        salary_min: salary_min
            .filter(|v| *v >= 0.0)
            .map(|v| v.round() as u64)
            .or_else(|| parsed_sal.as_ref().and_then(|p| p.min)),
        salary_max: salary_max
            .filter(|v| *v >= 0.0)
            .map(|v| v.round() as u64)
            .or_else(|| parsed_sal.as_ref().and_then(|p| p.max)),
        currency: currency.or_else(|| parsed_sal.map(|p| p.currency)),
        remote: is_remote,
        posted,
        apply_url: apply_url.trim().to_string(),
        source: source.to_string(),
        country: infer_country(location, country_hint),
        snippet,
        tier: JobTier::Ats,
        score: 0.0,
        work_mode: work_mode.map(ToOwned::to_owned),
        seniority: None,
        category: None,
        skills: Vec::new(),
        employment_type: employment_type.map(ToOwned::to_owned),
    };
    enrich_job_facets(&mut rec);
    rec
}

fn map_employment_type(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "full-time" | "full time" | "fulltime" | "full_time" => Some("full_time"),
        "part-time" | "part time" | "parttime" | "part_time" => Some("part_time"),
        "contract" | "contractor" | "contractual" | "temporary" | "freelance" => Some("contract"),
        "internship" | "intern" | "trainee" => Some("internship"),
        _ => None,
    }
}

fn map_work_mode(raw: &str) -> Option<&'static str> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.contains("remote") || lower == "wfh" || lower.contains("telecommute") {
        Some("remote")
    } else if lower.contains("hybrid") {
        Some("hybrid")
    } else if lower.contains("onsite")
        || lower.contains("on-site")
        || lower.contains("on_site")
        || lower.contains("in_office")
        || lower.contains("office")
    {
        Some("onsite")
    } else {
        None
    }
}

fn extract_tag_text<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let start = block.find(&open)?;
    let after_open = &block[start + open.len()..];
    let gt = after_open.find('>')?;
    let inner = &after_open[gt + 1..];
    let close = format!("</{tag}>");
    let end = inner.find(&close)?;
    let mut text = inner[..end].trim();
    if let Some(stripped) = text
        .strip_prefix("<![CDATA[")
        .and_then(|t| t.strip_suffix("]]>"))
    {
        text = stripped.trim();
    }
    Some(text)
}

fn extract_json_ld_job_postings(body: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let trimmed = body.trim();
    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && let Ok(v) = serde_json::from_str::<Value>(trimmed)
    {
        collect_job_postings(&v, &mut out);
        if !out.is_empty() {
            return out;
        }
    }
    let mut rest = body;
    while let Some(idx) = rest.find("application/ld+json") {
        let after = &rest[idx..];
        let Some(gt) = after.find('>') else {
            break;
        };
        let content = &after[gt + 1..];
        let Some(end) = content.find("</script>") else {
            break;
        };
        let json_str = content[..end].trim();
        if let Ok(v) = serde_json::from_str::<Value>(json_str) {
            collect_job_postings(&v, &mut out);
        }
        rest = &content[end + 9..];
    }
    out
}

fn collect_job_postings(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::Array(arr) => {
            for item in arr {
                collect_job_postings(item, out);
            }
        }
        Value::Object(map) => {
            if let Some(t) = map.get("@type").and_then(Value::as_str)
                && t.eq_ignore_ascii_case("JobPosting")
            {
                out.push(v.clone());
                return;
            }
            if let Some(graph) = map.get("@graph") {
                collect_job_postings(graph, out);
            }
        }
        _ => {}
    }
}

fn parse_ld_job_posting_common(
    source: &str,
    body: &str,
    base: &str,
    country_hint: &str,
) -> Vec<JobRecord> {
    let postings = extract_json_ld_job_postings(body);
    let mut out = Vec::with_capacity(postings.len());
    for p in postings {
        let title = s(&p, "title");
        if title.is_empty() {
            continue;
        }
        let company = p
            .get("hiringOrganization")
            .and_then(|o| o.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let url = {
            let u = s(&p, "url");
            if u.is_empty() { base } else { u }
        };
        let desc = s(&p, "description");
        let posted = {
            let d = s(&p, "datePosted");
            if d.is_empty() {
                None
            } else {
                Some(d.to_string())
            }
        };
        let emp = map_employment_type(s(&p, "employmentType"));
        let loc_type = s(&p, "jobLocationType");
        let remote = loc_type.eq_ignore_ascii_case("TELECOMMUTE");
        let work_mode = if remote { Some("remote") } else { None };
        let location = ld_location(&p);
        let (sal_min, sal_max, curr) = ld_salary(&p);
        out.push(make_record(
            source,
            title,
            company,
            &location,
            url,
            desc,
            posted,
            remote,
            work_mode,
            emp,
            sal_min,
            sal_max,
            curr,
            country_hint,
        ));
    }
    out
}

fn ld_location(p: &Value) -> String {
    let Some(jl) = p.get("jobLocation") else {
        return String::new();
    };
    let place = if let Some(arr) = jl.as_array() {
        arr.first().unwrap_or(jl)
    } else {
        jl
    };
    let Some(addr) = place.get("address") else {
        return String::new();
    };
    if let Some(str_addr) = addr.as_str() {
        return str_addr.trim().to_string();
    }
    non_empty(
        &[
            s(addr, "addressLocality"),
            s(addr, "addressRegion"),
            s(addr, "addressCountry"),
        ],
        ", ",
    )
}

fn ld_salary(p: &Value) -> (Option<f64>, Option<f64>, Option<String>) {
    let Some(bs) = p.get("baseSalary") else {
        return (None, None, None);
    };
    let curr = {
        let c = s(bs, "currency");
        if c.len() == 3 {
            Some(c.to_ascii_uppercase())
        } else {
            None
        }
    };
    let val = bs.get("value");
    let min = val.and_then(|v| v.get("minValue")).and_then(Value::as_f64);
    let max = val.and_then(|v| v.get("maxValue")).and_then(Value::as_f64);
    (min, max, curr)
}

fn extract_balanced(input: &str, marker: &str, open: char, close: char) -> Option<String> {
    let at = input.find(marker)?;
    let rest = &input[at + marker.len()..];
    let start = rest.find(open)?;
    let slice = &rest[start..];
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (idx, ch) in slice.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        if ch == '"' {
            in_str = true;
        } else if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                return Some(slice[..=idx].to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 1. Taleez — https://taleez.com/sitemap-job.xml (schema.org JobPosting ld+json)
// ---------------------------------------------------------------------------
pub fn parse_taleez(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_posting_common("taleez", body, base, "FR")
}

// ---------------------------------------------------------------------------
// 2. TalentAdore — https://ats.talentadore.com/positions/{board}/json?v=2
// ---------------------------------------------------------------------------
pub fn parse_talentadore(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(jobs.len());
    for j in jobs {
        let token = s(j, "job_token");
        let title = s(j, "name");
        if token.is_empty() || title.is_empty() {
            continue;
        }
        let loc = non_empty(&[s(j, "city"), s(j, "county"), s(j, "country")], ", ");
        let desc = {
            let h = s(j, "description_html");
            if h.is_empty() {
                s(j, "description_text")
            } else {
                h
            }
        };
        let posted = {
            let sd = s(j, "start_date");
            let u = s(j, "updated");
            let chosen = if sd.is_empty() { u } else { sd };
            if chosen.is_empty() {
                None
            } else {
                Some(chosen.to_string())
            }
        };
        let url = {
            let l = s(j, "link");
            if l.is_empty() { base } else { l }
        };
        out.push(make_record(
            "talentadore",
            title,
            "",
            &loc,
            url,
            desc,
            posted,
            false,
            None,
            None,
            None,
            None,
            None,
            "",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 3. TalentHR — https://jobs.talenthr.io/{board} (__NEXT_DATA__ JSON)
// ---------------------------------------------------------------------------
pub fn parse_talenthr(body: &str, base: &str) -> Vec<JobRecord> {
    let raw = if body.trim_start().starts_with('{') {
        body.to_string()
    } else if let Some(json_str) = extract_balanced(body, "__NEXT_DATA__", '{', '}') {
        json_str
    } else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let Some(data) = val
        .get("props")
        .and_then(|p| p.get("pageProps"))
        .and_then(|pp| pp.get("data"))
    else {
        return Vec::new();
    };
    let title = s(data, "job_position_title");
    if title.is_empty() {
        return Vec::new();
    }
    let structured = non_empty(
        &[s(data, "city"), s(data, "region"), s(data, "country")],
        ", ",
    );
    let location = if !structured.is_empty() {
        structured
    } else {
        let addr = s(data, "location_address");
        if addr.is_empty() {
            s(data, "location_name").to_string()
        } else {
            addr.to_string()
        }
    };
    let is_remote = data
        .get("is_remote")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let work_mode =
        map_work_mode(s(data, "employment_type")).or(if is_remote { Some("remote") } else { None });
    let emp = map_employment_type(s(data, "employment_status_name"));
    let posted = {
        let pd = s(data, "publish_date");
        let ca = s(data, "created_at");
        let chosen = if pd.is_empty() { ca } else { pd };
        if chosen.is_empty() {
            None
        } else {
            Some(chosen.to_string())
        }
    };
    vec![make_record(
        "talenthr",
        title,
        "",
        &location,
        base,
        s(data, "job_description"),
        posted,
        work_mode == Some("remote"),
        work_mode,
        emp,
        None,
        None,
        None,
        "",
    )]
}

// ---------------------------------------------------------------------------
// 4. TalentLyft — https://{board}.talentlyft.com/sitemap.xml (ld+json JobPosting)
// ---------------------------------------------------------------------------
pub fn parse_talentlyft(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_posting_common("talentlyft", body, base, "")
}

// ---------------------------------------------------------------------------
// 5. Talentstorm — https://api.talentstorm.de/api/v1/joboffers/basic/{board}?pagination=false
// ---------------------------------------------------------------------------
pub fn parse_talentstorm(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(offers) = val.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(offers.len());
    for o in offers {
        if !o
            .get("isPublished")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            continue;
        }
        let jobtype = o.get("idJobtype").and_then(Value::as_i64).unwrap_or(0);
        if jobtype == 6 {
            continue; // TalentstormOpenApplication (Initiativbewerbung)
        }
        let slug = s(o, "slug");
        let id = o.get("id").and_then(Value::as_i64).unwrap_or(0);
        if id == 0 || slug.is_empty() {
            continue;
        }
        let mut places = Vec::new();
        if let Some(locs) = o.get("jobofferLocations").and_then(Value::as_array) {
            for l in locs {
                if let Some(inner) = l.get("location") {
                    let p = non_empty(&[s(inner, "city"), s(inner, "region")], ", ");
                    if !p.is_empty() && !places.contains(&p) {
                        places.push(p);
                    }
                }
            }
        }
        let emp_code = o
            .get("employment")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let emp = match jobtype {
            4 => Some("internship"),
            7 => Some("contract"),
            1 => match emp_code.trim().to_ascii_lowercase().as_str() {
                "ft" => Some("full_time"),
                "pt" => Some("part_time"),
                _ => None,
            },
            _ => None,
        };
        let (sal_min, sal_max, curr) = if let Some(pay) = o.get("transparencyOfPay") {
            if pay
                .get("noSalary")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                (None, None, None)
            } else {
                let lo = pay.get("wageMin").and_then(Value::as_f64);
                let hi = pay.get("wageMax").and_then(Value::as_f64);
                (lo, hi, Some("EUR".to_string()))
            }
        } else {
            (None, None, None)
        };
        let url = format!("{}/stellenangebote/{slug}", base.trim_end_matches('/'));
        let posted = {
            let cd = s(o, "creationDate");
            if cd.is_empty() {
                None
            } else {
                Some(cd.to_string())
            }
        };
        out.push(make_record(
            "talentstorm",
            s(o, "label"),
            "",
            &places.join("; "),
            &url,
            s(o, "description"),
            posted,
            false,
            None,
            emp,
            sal_min,
            sal_max,
            curr,
            "DE",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 6. TeamEx — https://api.teamex.io/api/jts/global/filter?pageSize=50&pageIndex={n}
// ---------------------------------------------------------------------------
pub fn parse_teamex(body: &str, _base: &str) -> Vec<JobRecord> {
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
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        if !it.get("isActive").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let seq_id = it.get("sequenceId").and_then(Value::as_i64).unwrap_or(0);
        let title = s(it, "title");
        if seq_id == 0 || title.is_empty() {
            continue;
        }
        let is_anon = it
            .get("isAnonymous")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let company = if is_anon {
            "TeamEx"
        } else {
            let c = it
                .get("company")
                .and_then(|c| c.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if c.is_empty() { "TeamEx" } else { c }
        };
        let location = it
            .get("countries")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| c.get("name").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let desc = it
            .get("descriptions")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|d| format!("{} {}", s(d, "title"), s(d, "content")))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        let posted = {
            let pd = s(it, "publishedDate");
            if pd.is_empty() {
                None
            } else {
                Some(pd.to_string())
            }
        };
        let url = format!("https://teamex.io/job/{seq_id}");
        out.push(make_record(
            "teamex", title, company, &location, &url, &desc, posted, false, None, None, None,
            None, None, "",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 7. TechTree — https://jobs.techtree.dev/sitemap.xml (ld+json JobPosting)
// ---------------------------------------------------------------------------
pub fn parse_techtree(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_posting_common("techtree", body, base, "")
}

// ---------------------------------------------------------------------------
// 8. Tecla — https://api.tecla.io/api/jobs/getPublicJobs/?page={n}
// ---------------------------------------------------------------------------
pub fn parse_tecla(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(jobs) = val
        .get("data")
        .and_then(|d| d.get("jobs"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(jobs.len());
    for p in jobs {
        let id = p.get("id").and_then(Value::as_i64).unwrap_or(0);
        let title = s(p, "name");
        if id == 0 || title.is_empty() {
            continue;
        }
        let company = p
            .get("company")
            .and_then(|c| c.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let posted = {
            let ca = s(p, "createdAt");
            if ca.is_empty() {
                None
            } else {
                Some(ca.to_string())
            }
        };
        let url = format!("https://app.tecla.io/job?id={id}");
        out.push(make_record(
            "tecla",
            title,
            company,
            "Remote",
            &url,
            s(p, "description"),
            posted,
            true,
            Some("remote"),
            None,
            None,
            None,
            None,
            "",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 9. Telegram Careers — https://telegram.org/jobs (<h3> inside #dev_page_content)
// ---------------------------------------------------------------------------
pub fn parse_telegramcareers(body: &str, base: &str) -> Vec<JobRecord> {
    let url = if base.is_empty() {
        "https://telegram.org/jobs"
    } else {
        base
    };
    let section = body
        .find("dev_page_content")
        .map(|i| &body[i..])
        .unwrap_or(body);
    let mut out = Vec::new();
    let mut rest = section;
    while let Some(h3_start) = rest.find("<h3") {
        let after_open = &rest[h3_start..];
        let Some(gt) = after_open.find('>') else {
            break;
        };
        let inner = &after_open[gt + 1..];
        let Some(h3_end) = inner.find("</h3>") else {
            break;
        };
        let title = strip_html_snippet(&inner[..h3_end], 160).unwrap_or_default();
        let after_h3 = &inner[h3_end + 5..];
        let next_h3 = after_h3.find("<h3").unwrap_or(after_h3.len());
        let desc = &after_h3[..next_h3];
        if !title.is_empty() {
            out.push(make_record(
                "telegramcareers",
                &title,
                "Telegram",
                "",
                url,
                desc,
                None,
                false,
                None,
                None,
                None,
                None,
                None,
                "",
            ));
        }
        rest = &after_h3[next_h3..];
    }
    out
}

// ---------------------------------------------------------------------------
// 10. 10ML — https://10ml.com/careers (ld+json JobPosting)
// ---------------------------------------------------------------------------
pub fn parse_tenml(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_posting_common("10ml", body, base, "DE")
}

// ---------------------------------------------------------------------------
// 11. Topco — https://top.co/careers (RSC "vacancies":[...] array)
// ---------------------------------------------------------------------------
pub fn parse_topco(body: &str, _base: &str) -> Vec<JobRecord> {
    let raw = if body.trim_start().starts_with('[') {
        body.to_string()
    } else if let Some(arr) = extract_balanced(body, "\"vacancies\":", '[', ']') {
        arr
    } else {
        return Vec::new();
    };
    let Ok(items) = serde_json::from_str::<Vec<Value>>(&raw) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for v in items {
        let id = s(&v, "id");
        let title = s(&v, "position");
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let company = v
            .get("company")
            .and_then(|c| c.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let url = format!("https://top.co/careers/{id}");
        out.push(make_record(
            "topco",
            title,
            company,
            "Remote",
            &url,
            "",
            None,
            true,
            Some("remote"),
            None,
            None,
            None,
            None,
            "",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 12. Traffit — https://{board}.traffit.com/public/an/list/?limit=100&offset={n}
// ---------------------------------------------------------------------------
pub fn parse_traffit(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let id = it
            .get("advertId")
            .and_then(Value::as_i64)
            .filter(|&x| x != 0)
            .or_else(|| it.get("advertPublishId").and_then(Value::as_i64))
            .unwrap_or(0);
        if id == 0 {
            continue;
        }
        let title = {
            let t = s(it, "title");
            if t.is_empty() { s(it, "name") } else { t }
        };
        if title.is_empty() {
            continue;
        }
        let location = {
            let geo_str = s(it, "geolocation");
            if let Ok(geo) = serde_json::from_str::<Value>(geo_str) {
                non_empty(
                    &[s(&geo, "locality"), s(&geo, "region1"), s(&geo, "country")],
                    ", ",
                )
            } else {
                String::new()
            }
        };
        let work_mode = it
            .get("job")
            .and_then(|j| j.get("remoteStatus"))
            .and_then(Value::as_array)
            .and_then(|arr| {
                if arr.len() == 1 {
                    arr[0].as_str().and_then(map_work_mode)
                } else {
                    None
                }
            });
        let posted = it
            .get("validStart")
            .and_then(Value::as_i64)
            .filter(|&ts| ts > 0)
            .map(|ts| ts.to_string());
        let url = {
            let u = s(it, "url");
            if u.is_empty() { base } else { u }
        };
        out.push(make_record(
            "traffit",
            title,
            "",
            &location,
            url,
            s(it, "description"),
            posted,
            work_mode == Some("remote"),
            work_mode,
            None,
            None,
            None,
            None,
            "",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 13. Trakstar — https://{board}.hire.trakstar.com/jobfeeds/{board} (RSS XML)
// ---------------------------------------------------------------------------
pub fn parse_trakstar(body: &str, base: &str) -> Vec<JobRecord> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("<item>") {
        let after = &rest[start + 6..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let block = &after[..end];
        rest = &after[end + 7..];
        let title = extract_tag_text(block, "title").unwrap_or("");
        if title.is_empty() {
            continue;
        }
        let link = extract_tag_text(block, "link").unwrap_or(base);
        let url = link.replacen("http://", "https://", 1);
        let desc = extract_tag_text(block, "description").unwrap_or("");
        let posted = extract_tag_text(block, "pubDate").map(ToOwned::to_owned);
        let city = extract_tag_text(block, "job:locationCity").unwrap_or("");
        let state = extract_tag_text(block, "job:locationState").unwrap_or("");
        let country = extract_tag_text(block, "job:locationCountry").unwrap_or("");
        let location = non_empty(&[city, state, country], ", ");
        out.push(make_record(
            "trakstar", title, "", &location, &url, desc, posted, false, None, None, None, None,
            None, country,
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 14. Trudvsem — https://opendata.trudvsem.ru/api/v1/vacancies/region/{board}
// ---------------------------------------------------------------------------
pub fn parse_trudvsem(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val
        .get("results")
        .and_then(|r| r.get("vacancies"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(v) = item.get("vacancy") else {
            continue;
        };
        let id = s(v, "id");
        let title = s(v, "job-name");
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let company = v
            .get("company")
            .and_then(|c| c.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let location = v
            .get("region")
            .and_then(|r| r.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let emp_raw = s(v, "employment");
        let (work_mode, emp) = match emp_raw {
            "Дистанционная (удаленная) работа" => {
                (Some("remote"), None)
            }
            "Полная занятость" => (None, Some("full_time")),
            "Частичная занятость" => (None, Some("part_time")),
            "Стажировка" => (None, Some("internship")),
            _ => (None, None),
        };
        let desc = non_empty(&[s(v, "duty"), s(v, "requirements")], "\n\n");
        let posted = {
            let cd = s(v, "creation-date");
            if cd.is_empty() {
                None
            } else {
                Some(cd.to_string())
            }
        };
        let sal_min = v
            .get("salary_min")
            .and_then(Value::as_f64)
            .filter(|&x| x > 0.0);
        let sal_max = v
            .get("salary_max")
            .and_then(Value::as_f64)
            .filter(|&x| x > 0.0);
        let curr = if sal_min.is_some() || sal_max.is_some() {
            Some("RUB".to_string())
        } else {
            None
        };
        out.push(make_record(
            "trudvsem",
            title,
            company,
            location,
            s(v, "vac_url"),
            &desc,
            posted,
            work_mode == Some("remote"),
            work_mode,
            emp,
            sal_min,
            sal_max,
            curr,
            "RU",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 15. 2GIS — https://job.2gis.ru/vacancies (schema.org JobPosting ld+json)
// ---------------------------------------------------------------------------
pub fn parse_twogis(body: &str, base: &str) -> Vec<JobRecord> {
    let mut jobs = parse_ld_job_posting_common("2gis", body, base, "RU");
    for j in &mut jobs {
        j.company = "2GIS".to_string();
    }
    jobs
}

// ---------------------------------------------------------------------------
// 16. Unstop — https://unstop.com/api/public/opportunity/search-result
// ---------------------------------------------------------------------------
pub fn parse_unstop(body: &str, _base: &str) -> Vec<JobRecord> {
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
    let mut out = Vec::with_capacity(items.len());
    for p in items {
        let status = s(p, "status");
        let visibility = s(p, "visibility");
        let regn_open = p.get("regn_open").and_then(Value::as_i64).unwrap_or(0);
        if status != "LIVE" || regn_open != 1 || (visibility != "public" && visibility != "both") {
            continue;
        }
        let title = s(p, "title");
        let company = p
            .get("organisation")
            .and_then(|o| o.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let url = s(p, "seo_url");
        if title.is_empty() || company.is_empty() || url.is_empty() {
            continue;
        }
        let location = p
            .get("locations")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|l| non_empty(&[s(l, "city"), s(l, "state"), s(l, "country")], ", "))
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        let mut work_mode = None;
        let mut emp = None;
        let mut sal_min = None;
        let mut sal_max = None;
        let mut curr = None;
        if let Some(d) = p.get("jobDetail") {
            work_mode = match s(d, "type") {
                "wfh" => Some("remote"),
                "in_office" => Some("onsite"),
                "hybrid" => Some("hybrid"),
                _ => None,
            };
            emp = map_employment_type(s(d, "timing"));
            let show = d.get("show_salary").and_then(Value::as_i64).unwrap_or(0) == 1;
            let not_disc = d
                .get("not_disclosed")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if show && !not_disc && s(d, "currency") == "fa-rupee" {
                sal_min = d
                    .get("min_salary")
                    .and_then(Value::as_f64)
                    .filter(|&x| x > 0.0);
                sal_max = d
                    .get("max_salary")
                    .and_then(Value::as_f64)
                    .filter(|&x| x > 0.0);
                if sal_min.is_some() || sal_max.is_some() {
                    curr = Some("INR".to_string());
                }
            }
        }
        if s(p, "subtype") == "internships" {
            emp = Some("internship");
        }
        let posted = {
            let ad = s(p, "approved_date");
            if ad.is_empty() {
                None
            } else {
                Some(ad.to_string())
            }
        };
        out.push(make_record(
            "unstop",
            title,
            company,
            &location,
            url,
            s(p, "details"),
            posted,
            work_mode == Some("remote"),
            work_mode,
            emp,
            sal_min,
            sal_max,
            curr,
            "IN",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 17. Uzum — https://people.uzum.com/sitemap.xml (RSC flight vacancy object)
// ---------------------------------------------------------------------------
pub fn parse_uzum(body: &str, base: &str) -> Vec<JobRecord> {
    let raw = if body.trim_start().starts_with('{') {
        body.to_string()
    } else if let Some(obj) = extract_balanced(body, "\"vacancy\":", '{', '}') {
        obj
    } else {
        return Vec::new();
    };
    let Ok(v) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    if v.get("disabled").and_then(Value::as_bool).unwrap_or(false) || s(&v, "status") != "Published"
    {
        return Vec::new();
    }
    let title = {
        let ru = s(&v, "title_ru");
        if ru.is_empty() { s(&v, "title_en") } else { ru }
    };
    if title.is_empty() {
        return Vec::new();
    }
    let company = v
        .get("business_unit")
        .and_then(|b| b.get("labels"))
        .and_then(|l| l.get("ru"))
        .and_then(Value::as_str)
        .unwrap_or("Uzum")
        .trim();
    let city = v
        .get("city")
        .and_then(|c| c.get("labels"))
        .and_then(|l| l.get("ru"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let location = non_empty(&[city, "Узбекистан"], ", ");
    let wm_key = v
        .get("work_mode")
        .and_then(|w| w.get("work_mode_key"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let work_mode = match wm_key {
        "office" => Some("onsite"),
        "hybrid" => Some("hybrid"),
        "remote" => Some("remote"),
        _ => None,
    };
    let emp = if v.get("trainee").and_then(Value::as_bool).unwrap_or(false) {
        Some("internship")
    } else {
        None
    };
    let posted = {
        let pd = s(&v, "publication_date");
        if pd.is_empty() {
            None
        } else {
            Some(pd.to_string())
        }
    };
    vec![make_record(
        "uzum",
        title,
        company,
        &location,
        base,
        s(&v, "body_ru"),
        posted,
        work_mode == Some("remote"),
        work_mode,
        emp,
        None,
        None,
        None,
        "UZ",
    )]
}

// ---------------------------------------------------------------------------
// 18. Vention — https://{board}/api/v2/pages/?type=join_vacancy.VacancyPage&fields=*
// ---------------------------------------------------------------------------
pub fn parse_vention(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let title = s(it, "title");
        if title.is_empty() {
            continue;
        }
        let city = it.get("city");
        let city_name = city
            .and_then(|c| c.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let country_name = city
            .and_then(|c| c.get("country"))
            .and_then(|c| c.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let location = non_empty(&[city_name, country_name], ", ");
        let work_format = s(it, "work_format");
        let work_mode = map_work_mode(work_format);
        let desc = non_empty(
            &[
                s(it, "responsibilities"),
                s(it, "required_skills"),
                s(it, "about"),
                s(it, "benefits"),
            ],
            "\n",
        );
        let meta = it.get("meta");
        let url = meta
            .and_then(|m| m.get("html_url"))
            .and_then(Value::as_str)
            .filter(|u| !u.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                let slug = meta
                    .and_then(|m| m.get("slug"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                format!("{}/job-openings/{slug}", base.trim_end_matches('/'))
            });
        let posted = meta
            .and_then(|m| m.get("first_published_at"))
            .and_then(Value::as_str)
            .filter(|d| !d.is_empty())
            .map(ToOwned::to_owned);
        out.push(make_record(
            "vention",
            title,
            "Vention",
            &location,
            &url,
            &desc,
            posted,
            work_mode == Some("remote"),
            work_mode,
            None,
            None,
            None,
            None,
            country_name,
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 19. WeRecruit — https://careers.werecruit.io/{locale}/{tenant} (window.allOffers)
// ---------------------------------------------------------------------------
pub fn parse_werecruit(body: &str, base: &str) -> Vec<JobRecord> {
    let raw = if body.trim_start().starts_with('[') {
        body.to_string()
    } else if let Some(arr) = extract_balanced(body, "window.allOffers", '[', ']') {
        arr
    } else {
        return Vec::new();
    };
    let Ok(offers) = serde_json::from_str::<Vec<Value>>(&raw) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(offers.len());
    for o in offers {
        let title = s(&o, "TitleTranslated");
        if title.is_empty() {
            continue;
        }
        let location = non_empty(&[s(&o, "Address_City"), s(&o, "Address_Region")], ", ");
        let country = s(&o, "Address_State"); // two-letter ISO country code in WeRecruit
        let url = {
            let u = s(&o, "Url");
            if u.is_empty() { base } else { u }
        };
        let posted = {
            let d = s(&o, "PublicationStartDate");
            if d.is_empty() {
                None
            } else {
                Some(d.to_string())
            }
        };
        let emp = map_employment_type(s(&o, "TimeTranslated"));
        out.push(make_record(
            "werecruit",
            title,
            "",
            &location,
            url,
            "",
            posted,
            false,
            None,
            emp,
            None,
            None,
            None,
            country,
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 20. Workable — https://apply.workable.com/api/v1/widget/accounts/{board}?details=true
// ---------------------------------------------------------------------------
pub fn parse_workable(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(jobs.len());
    let mut seen = Vec::new();
    for j in jobs {
        let shortcode = s(j, "shortcode");
        let title = s(j, "title");
        if shortcode.is_empty() || title.is_empty() || seen.contains(&shortcode) {
            continue;
        }
        seen.push(shortcode);
        let location = non_empty(&[s(j, "city"), s(j, "state"), s(j, "country")], ", ");
        let remote = j
            .get("telecommuting")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let work_mode = if remote { Some("remote") } else { None };
        let posted = {
            let d = s(j, "published_on");
            if d.is_empty() {
                None
            } else {
                Some(d.to_string())
            }
        };
        let url = {
            let u = s(j, "url");
            if u.is_empty() { base } else { u }
        };
        out.push(make_record(
            "workable",
            title,
            "",
            &location,
            url,
            s(j, "description"),
            posted,
            remote,
            work_mode,
            map_employment_type(s(j, "type")),
            None,
            None,
            None,
            s(j, "country"),
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 21. Workable Marketplace — https://jobs.workable.com/api/v1/companies/{board}
// ---------------------------------------------------------------------------
pub fn parse_workablemarketplace(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(jobs) = val.get("jobs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(jobs.len());
    for j in jobs {
        if s(j, "state") != "published" {
            continue;
        }
        let title = s(j, "title");
        if title.is_empty() {
            continue;
        }
        let loc_obj = j.get("location");
        let city = loc_obj
            .and_then(|l| l.get("city"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let country = loc_obj
            .and_then(|l| l.get("countryName"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let location = non_empty(&[city, country], ", ");
        let workplace = s(j, "workplace");
        let work_mode = map_work_mode(workplace);
        let posted = {
            let c = s(j, "created");
            if c.is_empty() {
                None
            } else {
                Some(c.to_string())
            }
        };
        let url = {
            let u = s(j, "url");
            if u.is_empty() { base } else { u }
        };
        out.push(make_record(
            "workablemarketplace",
            title,
            "",
            &location,
            url,
            s(j, "description"),
            posted,
            workplace == "remote",
            work_mode,
            map_employment_type(s(j, "employmentType")),
            None,
            None,
            None,
            country,
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 22. Working Nomads — https://www.workingnomads.com/api/exposed_jobs/
// ---------------------------------------------------------------------------
pub fn parse_workingnomads(body: &str, _base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(postings) = val.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(postings.len());
    for p in postings {
        let title = s(p, "title");
        let company = s(p, "company_name");
        let url = s(p, "url");
        if title.is_empty() || company.is_empty() || url.is_empty() {
            continue;
        }
        let posted = {
            let d = s(p, "pub_date");
            if d.is_empty() {
                None
            } else {
                Some(d.to_string())
            }
        };
        out.push(make_record(
            "workingnomads",
            title,
            company,
            s(p, "location"),
            url,
            s(p, "description"),
            posted,
            true,
            Some("remote"),
            None,
            None,
            None,
            None,
            "",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 23. WP/Yoast — https://{board}/sitemap.xml (schema.org JobPosting ld+json)
// ---------------------------------------------------------------------------
pub fn parse_wpyoast(body: &str, base: &str) -> Vec<JobRecord> {
    parse_ld_job_posting_common("wpyoast", body, base, "")
}

// ---------------------------------------------------------------------------
// 24. Yandex — https://yandex.{board}/jobs/api/publications
// ---------------------------------------------------------------------------
pub fn parse_yandex(body: &str, base: &str) -> Vec<JobRecord> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(results) = val.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(results.len());
    for it in results {
        let redirect_is_null = it.get("redirect_url").is_none_or(Value::is_null);
        let fast_track_is_null = it.get("fast_track").is_none_or(Value::is_null);
        if !redirect_is_null || !fast_track_is_null {
            continue;
        }
        let title = s(it, "title");
        if title.is_empty() {
            continue;
        }
        let vac = it.get("vacancy");
        let location = vac
            .and_then(|v| v.get("cities"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| c.get("name").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let remote = vac
            .and_then(|v| v.get("work_modes"))
            .and_then(Value::as_array)
            .is_some_and(|arr| {
                arr.iter().any(|m| {
                    s(m, "slug").to_ascii_lowercase().contains("remote")
                        || detect_remote(s(m, "name"), "", None)
                })
            });
        let slug = s(it, "publication_slug_url");
        let url = format!("{}/jobs/vacancies/{slug}", base.trim_end_matches('/'));
        let desc = non_empty(
            &[
                s(it, "short_summary"),
                s(it, "duties"),
                s(it, "key_qualifications"),
                s(it, "additional_requirements"),
                s(it, "conditions"),
            ],
            "\n",
        );
        out.push(make_record(
            "yandex",
            title,
            "Yandex",
            &location,
            &url,
            &desc,
            None,
            remote,
            if remote { Some("remote") } else { None },
            None,
            None,
            None,
            None,
            "RU",
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// 25. Yandex Crowd — https://crowd.yandex.ru/vacancies (<script id="data">)
// ---------------------------------------------------------------------------
pub fn parse_yandexcrowd(body: &str, base: &str) -> Vec<JobRecord> {
    let raw = if body.trim_start().starts_with('[') {
        body.to_string()
    } else if let Some(arr) = extract_balanced(
        body,
        r#"<script id="data" type="application/json">"#,
        '[',
        ']',
    ) {
        arr
    } else {
        return Vec::new();
    };
    let Ok(groups) = serde_json::from_str::<Vec<Value>>(&raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for g in groups {
        let Some(vacs) = g.get("vacancies").and_then(Value::as_array) else {
            continue;
        };
        for v in vacs {
            if !v.get("available").and_then(Value::as_bool).unwrap_or(false) {
                continue;
            }
            let title = s(v, "title");
            let url = s(v, "url");
            if title.is_empty() || url.is_empty() {
                continue;
            }
            let tags = v.get("tags");
            let remotely = tags
                .and_then(|t| t.get("remotely"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            let work_mode = if remotely.contains("удал") {
                Some("remote")
            } else if remotely.contains("локал") {
                Some("onsite")
            } else {
                None
            };
            let emp = tags
                .and_then(|t| t.get("employment"))
                .and_then(Value::as_array)
                .and_then(|arr| {
                    arr.iter().find_map(|e| {
                        let lower = e.as_str()?.to_ascii_lowercase();
                        if lower.contains("полн") {
                            Some("full_time")
                        } else if lower.contains("частичн") {
                            Some("part_time")
                        } else {
                            None
                        }
                    })
                });
            let apply_url = if url.is_empty() { base } else { url };
            out.push(make_record(
                "yandexcrowd",
                title,
                "Yandex Crowd",
                "",
                apply_url,
                s(v, "description"),
                None,
                work_mode == Some("remote"),
                work_mode,
                emp,
                None,
                None,
                None,
                "RU",
            ));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 26. Zoho Recruit — https://{board}/jobs/Careers (<input id="jobs" value="...">)
// ---------------------------------------------------------------------------
pub fn parse_zoho(body: &str, base: &str) -> Vec<JobRecord> {
    let raw = if body.trim_start().starts_with('[') {
        body.to_string()
    } else if let Some(val_attr) = extract_zoho_input_json(body) {
        val_attr
    } else {
        return Vec::new();
    };
    let Ok(openings) = serde_json::from_str::<Vec<Value>>(&raw) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(openings.len());
    for o in openings {
        if !o.get("Publish").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let id = s(&o, "id");
        let title = s(&o, "Posting_Title");
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let location = non_empty(&[s(&o, "City"), s(&o, "Country")], ", ");
        let remote = o
            .get("Remote_Job")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let work_mode = if remote { Some("remote") } else { None };
        let url = format!("{}/jobs/Careers/{id}", base.trim_end_matches('/'));
        out.push(make_record(
            "zohorecruit",
            title,
            "",
            &location,
            &url,
            "",
            None,
            remote,
            work_mode,
            None,
            None,
            None,
            None,
            s(&o, "Country"),
        ));
    }
    out
}

fn extract_zoho_input_json(body: &str) -> Option<String> {
    let id_pos = body.find(r#"id="jobs""#)?;
    let slice = &body[id_pos..];
    let val_pos = slice.find(r#"value=""#)?;
    let after = &slice[val_pos + 7..];
    let end = after.find('"')?;
    Some(after[..end].replace("&#34;", "\"").replace("&quot;", "\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_supported_and_dispatch() {
        assert!(supported_cat_t_z().len() >= 25);
        assert!(dispatch_cat_t_z("nonexistent_ats", "{}", "").is_none());
        assert!(dispatch_cat_t_z("talentadore", r#"{"jobs":[]}"#, "").is_some());
    }

    #[test]
    fn test_parse_talentadore() {
        let json = r#"{"jobs":[{
            "job_token":"9wmfASE",
            "name":"Senior Rust Engineer",
            "link":"https://ats.talentadore.com/apply/senior-rust/9wmfASE",
            "description_html":"<p>Build fast backend systems.</p>",
            "start_date":"2026-10-01T10:00:00Z",
            "city":"Helsinki",
            "country":"Finland"
        }]}"#;
        let jobs = parse_talentadore(json, "https://ats.talentadore.com");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Senior Rust Engineer");
        assert_eq!(jobs[0].location, "Helsinki, Finland");
    }

    #[test]
    fn test_parse_talentstorm() {
        let json = r#"[{
            "id":42,
            "label":"Backend Entwickler",
            "slug":"backend-entwickler-42",
            "isPublished":true,
            "idJobtype":1,
            "description":"<p>Rust und Go</p>",
            "creationDate":"2026-09-10T09:00:00Z",
            "employment":{"code":"ft"},
            "jobofferLocations":[{"location":{"city":"Berlin","region":"Berlin","country":{"abbreviation2":"DE"}}}],
            "transparencyOfPay":{"wageType":"annual_salary","wageMin":70000,"wageMax":90000,"noSalary":false}
        },{
            "id":99,
            "label":"Initiativbewerbung",
            "slug":"init",
            "isPublished":true,
            "idJobtype":6
        }]"#;
        let jobs = parse_talentstorm(json, "https://acme.talentstorm.de");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].employment_type.as_deref(), Some("full_time"));
        assert_eq!(jobs[0].salary_min, Some(70000));
    }

    #[test]
    fn test_parse_teamex() {
        let json = r#"{"data":{"paging":{"totalCount":1},"data":[{
            "sequenceId":123,
            "title":"Staff Engineer",
            "isActive":true,
            "isAnonymous":false,
            "publishedDate":"2026-10-01T00:00:00Z",
            "descriptions":[{"title":"About","content":"<p>Remote role</p>"}],
            "countries":[{"name":"Germany"}],
            "company":{"name":"Acme Corp"}
        }]}}"#;
        let jobs = parse_teamex(json, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Acme Corp");
        assert_eq!(jobs[0].apply_url, "https://teamex.io/job/123");
    }

    #[test]
    fn test_parse_tecla() {
        let json = r#"{"data":{"jobs":[{
            "id":777,
            "name":"Fullstack Developer",
            "company":{"name":"LatAm Tech"},
            "createdAt":"2026-05-25T17:02:00.864421",
            "description":"Remote engineering role"
        }],"pagination":{"countPages":1}}}"#;
        let jobs = parse_tecla(json, "");
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].work_mode.as_deref(), Some("remote"));
    }

    #[test]
    fn test_parse_traffit() {
        let json = r#"{"count":1,"items":[{
            "advertId":555,
            "title":"DevOps Engineer",
            "url":"https://acme.traffit.com/public/an/555",
            "description":"<p>Kubernetes</p>",
            "geolocation":"{\"locality\":\"Warsaw\",\"region1\":\"Mazowieckie\",\"country\":\"Poland\"}",
            "validStart":1760000000,
            "job":{"remoteStatus":["remote"]}
        }]}"#;
        let jobs = parse_traffit(json, "https://acme.traffit.com");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].location, "Warsaw, Mazowieckie, Poland");
        assert!(jobs[0].remote);
    }

    #[test]
    fn test_parse_trakstar() {
        let xml = r#"<rss><channel><item>
            <title>Platform Engineer</title>
            <link>http://acme.hire.trakstar.com/jobs/fk0zjzb</link>
            <pubDate>Mon, 01 Oct 2026 12:00:00 GMT</pubDate>
            <description><![CDATA[<p>Build infra</p>]]></description>
            <job:locationCity>Austin</job:locationCity>
            <job:locationState>TX</job:locationState>
            <job:locationCountry>US</job:locationCountry>
        </item></channel></rss>"#;
        let jobs = parse_trakstar(xml, "https://acme.hire.trakstar.com");
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].apply_url,
            "https://acme.hire.trakstar.com/jobs/fk0zjzb"
        );
        assert_eq!(jobs[0].location, "Austin, TX, US");
    }

    #[test]
    fn test_parse_trudvsem() {
        let json = r#"{"meta":{"total":1},"results":{"vacancies":[{"vacancy":{
            "id":"v1",
            "job-name":"Программист Rust",
            "vac_url":"https://trudvsem.ru/vacancy/card/1",
            "company":{"name":"Техно"},
            "region":{"name":"Москва"},
            "employment":"Дистанционная (удаленная) работа",
            "duty":"Разработка сервисов",
            "requirements":"Опыт Rust",
            "creation-date":"2026-10-01",
            "salary_min":200000,
            "salary_max":350000
        }}]}}"#;
        let jobs = parse_trudvsem(json, "");
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].currency.as_deref(), Some("RUB"));
    }

    #[test]
    fn test_parse_unstop() {
        let json = r#"{"data":{"last_page":1,"total":1,"data":[{
            "id":9001,
            "title":"SDE Intern",
            "details":"<p>Internship role</p>",
            "seo_url":"https://unstop.com/jobs/sde-intern-9001",
            "status":"LIVE",
            "visibility":"public",
            "regn_open":1,
            "subtype":"internships",
            "approved_date":"2026-10-01 10:00:00 GMT+0530",
            "organisation":{"name":"StartupX"},
            "locations":[{"city":"Bengaluru","state":"Karnataka","country":"India"}],
            "jobDetail":{"type":"wfh","timing":"full_time","currency":"fa-rupee","pay_in":"monthly","min_salary":50000,"max_salary":80000,"show_salary":1,"not_disclosed":false}
        }]}}"#;
        let jobs = parse_unstop(json, "");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].employment_type.as_deref(), Some("internship"));
        assert_eq!(jobs[0].currency.as_deref(), Some("INR"));
    }

    #[test]
    fn test_parse_vention() {
        let json = r#"{"meta":{"total_count":1},"items":[{
            "id":321,
            "title":"Senior Go Engineer",
            "meta":{"slug":"senior-go","html_url":"https://join.ventionteams.com/job-openings/senior-go","first_published_at":"2026-09-01T00:00:00Z"},
            "city":{"name":"Warsaw","country":{"name":"Poland"}},
            "work_format":"hybrid",
            "responsibilities":"<p>Build APIs</p>"
        }]}"#;
        let jobs = parse_vention(json, "https://join.ventionteams.com");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].work_mode.as_deref(), Some("hybrid"));
    }

    #[test]
    fn test_parse_workable() {
        let json = r#"{"jobs":[{
            "shortcode":"ABC123",
            "title":"Security Engineer",
            "url":"https://apply.workable.com/acme/j/ABC123/",
            "description":"<p>AppSec</p>",
            "published_on":"2026-10-02",
            "city":"London",
            "state":"",
            "country":"GB",
            "telecommuting":true,
            "type":"Full-time"
        }]}"#;
        let jobs = parse_workable(json, "https://apply.workable.com");
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].employment_type.as_deref(), Some("full_time"));
    }

    #[test]
    fn test_parse_workingnomads() {
        let json = r#"[{
            "url":"https://www.workingnomads.com/job/go/1663269/",
            "title":"Remote Rust Developer",
            "description":"<p>Async systems</p>",
            "company_name":"NomadCo",
            "location":"Anywhere",
            "pub_date":"2026-10-01T12:00:00Z"
        }]"#;
        let jobs = parse_workingnomads(json, "");
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].remote);
        assert_eq!(jobs[0].company, "NomadCo");
    }

    #[test]
    fn test_parse_yandex_and_yandexcrowd() {
        let yandex_json = r#"{"results":[{
            "id":1,
            "publication_slug_url":"rust-dev-1",
            "title":"Rust Developer",
            "redirect_url":null,
            "fast_track":null,
            "vacancy":{"cities":[{"name":"Moscow"}],"work_modes":[{"name":"Remote","slug":"remote"}]}
        }]}"#;
        let yjobs = parse_yandex(yandex_json, "https://yandex.ru");
        assert_eq!(yjobs.len(), 1);
        assert!(yjobs[0].remote);

        let crowd_html = r#"<script id="data" type="application/json">[{"vacancies":[{
            "title":"Support Specialist",
            "description":"Chat support",
            "url":"https://crowd.yandex.ru/support/chat",
            "available":true,
            "tags":{"remotely":"удалённо","employment":["полная"]}
        }]}]</script>"#;
        let cjobs = parse_yandexcrowd(crowd_html, "https://crowd.yandex.ru");
        assert_eq!(cjobs.len(), 1);
        assert!(cjobs[0].remote);
        assert_eq!(cjobs[0].employment_type.as_deref(), Some("full_time"));
    }

    #[test]
    fn test_parse_zoho() {
        let html = r#"<input id="jobs" value="[{&#34;id&#34;:&#34;12345&#34;,&#34;Posting_Title&#34;:&#34;QA Engineer&#34;,&#34;City&#34;:&#34;Singapore&#34;,&#34;Country&#34;:&#34;SG&#34;,&#34;Remote_Job&#34;:true,&#34;Publish&#34;:true}]">"#;
        let jobs = parse_zoho(html, "https://acme.zohorecruit.com");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "QA Engineer");
        assert!(jobs[0].remote);
    }
}

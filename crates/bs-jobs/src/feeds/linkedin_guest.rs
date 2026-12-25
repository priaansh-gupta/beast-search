#![forbid(unsafe_code)]
//! Tier 2 adapter for LinkedIn public guest job search HTML endpoint.

use std::sync::LazyLock;

use regex::Regex;

use crate::normalize::{
    canonicalize_url, detect_remote, infer_country, parse_salary, strip_html_snippet,
};
use crate::types::{JobRecord, JobResult, JobTier};

static RE_FULL_LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)class="[^"]*base-card__full-link[^"]*"[^>]*href="([^"]+)""#)
        .expect("linkedin full link regex compiles")
});

static RE_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)class="[^"]*base-search-card__title[^"]*"[^>]*>(.*?)</h3>"#)
        .expect("linkedin title regex compiles")
});

static RE_COMPANY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)class="[^"]*base-search-card__subtitle[^"]*"[^>]*>(.*?)</h4>"#)
        .expect("linkedin company regex compiles")
});

static RE_LOCATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)class="[^"]*job-search-card__location[^"]*"[^>]*>(.*?)</span>"#)
        .expect("linkedin location regex compiles")
});

static RE_TIME_DATETIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?is)<time[^>]*class="[^"]*job-search-card__listdate[^"]*"[^>]*datetime="([^"]+)""#,
    )
    .expect("linkedin datetime regex compiles")
});

static RE_TIME_TEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<time[^>]*class="[^"]*job-search-card__listdate[^"]*"[^>]*>(.*?)</time>"#)
        .expect("linkedin time text regex compiles")
});

/// Parses HTML job cards from LinkedIn's public guest search endpoint:
/// `https://www.linkedin.com/jobs-guest/jobs/api/seeMoreJobPostings/search`.
pub fn parse_linkedin_guest(html: &str) -> JobResult<Vec<JobRecord>> {
    let mut out = Vec::new();
    for chunk in html.split("<div class=\"base-card").skip(1) {
        let Some(raw_href) = RE_FULL_LINK
            .captures(chunk)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().replace("&amp;", "&"))
        else {
            continue;
        };
        let apply_url = canonicalize_url(&raw_href);
        if apply_url.is_empty() {
            continue;
        }

        let Some(title) = RE_TITLE
            .captures(chunk)
            .and_then(|c| c.get(1))
            .and_then(|m| strip_html_snippet(m.as_str(), 200))
        else {
            continue;
        };

        let company = RE_COMPANY
            .captures(chunk)
            .and_then(|c| c.get(1))
            .and_then(|m| strip_html_snippet(m.as_str(), 120))
            .unwrap_or_else(|| "Unknown".to_string());

        let location = RE_LOCATION
            .captures(chunk)
            .and_then(|c| c.get(1))
            .and_then(|m| strip_html_snippet(m.as_str(), 120))
            .unwrap_or_default();

        let posted = RE_TIME_DATETIME
            .captures(chunk)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                RE_TIME_TEXT
                    .captures(chunk)
                    .and_then(|c| c.get(1))
                    .and_then(|m| strip_html_snippet(m.as_str(), 40))
            });

        let salary = parse_salary(&title);
        let remote = detect_remote(&location, &title, None);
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
            source: "linkedin_guest".to_string(),
            country,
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
    Ok(out)
}

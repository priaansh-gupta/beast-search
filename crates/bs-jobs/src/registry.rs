#![forbid(unsafe_code)]
//! Embedded registries (`ats_companies.json`, `job_boards.json`) and ATS auto-detector.

use std::path::Path;
use std::sync::LazyLock;

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::types::{AtsCompany, AtsPlatform, JobBoardEntry, JobError, JobResult};

const ATS_COMPANIES_JSON: &str = include_str!("../data/ats_companies.json");
const JOB_BOARDS_JSON: &str = include_str!("../data/job_boards.json");

static ATS_COMPANIES: LazyLock<Vec<AtsCompany>> = LazyLock::new(|| {
    serde_json::from_str(ATS_COMPANIES_JSON).expect("embedded ats_companies.json is valid JSON")
});

static JOB_BOARDS: LazyLock<Vec<JobBoardEntry>> = LazyLock::new(|| {
    serde_json::from_str(JOB_BOARDS_JSON).expect("embedded job_boards.json is valid JSON")
});

/// Returns the embedded list of 100+ top global ATS company boards.
#[must_use]
pub fn ats_companies() -> &'static [AtsCompany] {
    ATS_COMPANIES.as_slice()
}

/// Returns the embedded declarative registry of 100+ country/regional job boards.
#[must_use]
pub fn job_boards() -> &'static [JobBoardEntry] {
    JOB_BOARDS.as_slice()
}

/// Overlay entry schema for user-defined `jobs.toml` / `jobs.json` (`[[sources]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSourceOverlayEntry {
    /// Stable unique identifier (used for override and `disable` tombstones).
    pub id: String,
    /// Display name of the job board or custom feed.
    pub name: String,
    /// Public feed or board URL.
    pub url: String,
    /// Uppercase ISO-2 country code or `"GLOBAL"`.
    #[serde(default = "default_global")]
    pub country: String,
    /// Region label (e.g. `"global"`, `"eu"`, `"na"`, `"apac"`).
    #[serde(default = "default_region")]
    pub region: String,
    /// Optional source kind (`"rss"`, `"json"`, `"board"`).
    #[serde(default)]
    pub kind: String,
}

fn default_global() -> String {
    "GLOBAL".to_string()
}

fn default_region() -> String {
    "global".to_string()
}

impl OverlayEntry for JobSourceOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        vec![self.url.as_str()]
    }
}

/// Loads `jobs.toml` / `jobs.json` from the active sources directory (fail-safe).
#[must_use]
pub fn load_jobs_overlay() -> LoadedOverlay<JobSourceOverlayEntry> {
    match resolve_sources_dir() {
        Some(dir) => load_jobs_overlay_from(&dir),
        None => LoadedOverlay {
            items: Vec::new(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        },
    }
}

/// Loads `jobs.toml` / `jobs.json` from an explicit directory (fail-safe).
#[must_use]
pub fn load_jobs_overlay_from(dir: &Path) -> LoadedOverlay<JobSourceOverlayEntry> {
    load_overlay_dir(dir, "jobs", "sources", Vec::new())
}

/// Returns the set of disabled built-in job feed IDs from `jobs.toml` / `jobs.json`.
#[must_use]
pub fn disabled_job_source_ids() -> Vec<String> {
    load_jobs_overlay().disabled_ids
}

/// Loads custom ATS companies from a JSON string (used for testing or user overrides).
pub fn parse_ats_companies(json: &str) -> JobResult<Vec<AtsCompany>> {
    serde_json::from_str(json).map_err(|e| JobError::Registry(e.to_string()))
}

/// Selects matching job boards for optional country/region filters.
#[must_use]
pub fn filter_job_boards(
    country: Option<&str>,
    region: Option<&str>,
) -> Vec<&'static JobBoardEntry> {
    let want_country = country.map(|c| c.trim().to_ascii_uppercase());
    let want_region = region.map(|r| r.trim().to_ascii_lowercase());

    let mut matched: Vec<&'static JobBoardEntry> = job_boards()
        .iter()
        .filter(|b| {
            let country_ok = match &want_country {
                None => true,
                Some(c) if c.is_empty() || c == "GLOBAL" => {
                    b.country.eq_ignore_ascii_case("GLOBAL")
                }
                Some(c) => {
                    b.country.eq_ignore_ascii_case(c) || b.country.eq_ignore_ascii_case("GLOBAL")
                }
            };
            let region_ok = match &want_region {
                None => true,
                Some(r) if r.is_empty() => true,
                Some(r) => {
                    b.region.eq_ignore_ascii_case(r) || b.region.eq_ignore_ascii_case("global")
                }
            };
            country_ok && region_ok
        })
        .collect();

    // Put country-specific boards before global ones so targeted searches hit local boards first.
    matched.sort_by_key(|b| {
        if b.country.eq_ignore_ascii_case("GLOBAL") {
            1
        } else {
            0
        }
    });
    matched
}

/// Resolves a company name or careers board URL into an [`AtsCompany`] target.
///
/// Checks embedded registry first, then parses well-known ATS URL patterns.
#[must_use]
pub fn detect_ats_target(input: &str) -> Option<AtsCompany> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Direct URL detection across all 10 supported ATS platforms.
    if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
        && let Some(detected) = detect_from_url(trimmed)
    {
        return Some(detected);
    }

    // Exact or normalized name/slug lookup in embedded company registry.
    let needle = trimmed.to_lowercase();
    if let Some(found) = ats_companies()
        .iter()
        .find(|c| c.name.to_lowercase() == needle || c.slug.eq_ignore_ascii_case(&needle))
    {
        return Some(found.clone());
    }

    // Substring match fallback in embedded registry.
    ats_companies()
        .iter()
        .find(|c| c.name.to_lowercase().contains(&needle))
        .cloned()
}

/// Detects ATS platform and slug directly from a careers URL.
#[must_use]
pub fn detect_from_url(raw_url: &str) -> Option<AtsCompany> {
    let parsed = Url::parse(raw_url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let segments: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|seg| !seg.is_empty()).collect())
        .unwrap_or_default();

    if host.contains("boards.greenhouse.io") || host.contains("job-boards.greenhouse.io") {
        let slug = segments.first()?.to_string();
        return Some(AtsCompany {
            name: slug.clone(),
            board_url: format!("https://boards.greenhouse.io/{slug}"),
            slug,
            ats: AtsPlatform::Greenhouse,
            country: "GLOBAL".to_string(),
        });
    }
    if host == "jobs.lever.co" || host == "jobs.eu.lever.co" {
        let slug = segments.first()?.to_string();
        return Some(AtsCompany {
            name: slug.clone(),
            board_url: format!("https://{host}/{slug}"),
            slug,
            ats: AtsPlatform::Lever,
            country: "GLOBAL".to_string(),
        });
    }
    if host == "jobs.ashbyhq.com" {
        let slug = segments.first()?.to_string();
        return Some(AtsCompany {
            name: slug.clone(),
            board_url: format!("https://jobs.ashbyhq.com/{slug}"),
            slug,
            ats: AtsPlatform::Ashby,
            country: "GLOBAL".to_string(),
        });
    }
    if host.ends_with(".myworkdayjobs.com") {
        let parts: Vec<&str> = host.split('.').collect();
        if parts.len() >= 4 {
            let tenant = parts[0];
            let shard = parts[1];
            let site = segments.first().copied().unwrap_or("External");
            let slug = format!("{tenant}/{shard}/{site}");
            return Some(AtsCompany {
                name: tenant.to_string(),
                board_url: format!("https://{host}/{site}"),
                slug,
                ats: AtsPlatform::Workday,
                country: "GLOBAL".to_string(),
            });
        }
    }
    if host == "jobs.smartrecruiters.com" {
        let slug = segments.first()?.to_string();
        return Some(AtsCompany {
            name: slug.clone(),
            board_url: format!("https://jobs.smartrecruiters.com/{slug}"),
            slug,
            ats: AtsPlatform::SmartRecruiters,
            country: "GLOBAL".to_string(),
        });
    }
    if host == "apply.workable.com" {
        let slug = segments.first()?.to_string();
        return Some(AtsCompany {
            name: slug.clone(),
            board_url: format!("https://apply.workable.com/{slug}"),
            slug,
            ats: AtsPlatform::Workable,
            country: "GLOBAL".to_string(),
        });
    }
    if let Some(slug) = host.strip_suffix(".recruitee.com")
        && !slug.is_empty()
        && slug != "www"
    {
        return Some(AtsCompany {
            name: slug.to_string(),
            board_url: format!("https://{host}"),
            slug: slug.to_string(),
            ats: AtsPlatform::Recruitee,
            country: "GLOBAL".to_string(),
        });
    }
    if let Some(slug) = host
        .strip_suffix(".jobs.personio.de")
        .or_else(|| host.strip_suffix(".jobs.personio.com"))
        && !slug.is_empty()
    {
        return Some(AtsCompany {
            name: slug.to_string(),
            board_url: format!("https://{host}"),
            slug: slug.to_string(),
            ats: AtsPlatform::Personio,
            country: "DE".to_string(),
        });
    }
    if let Some(slug) = host.strip_suffix(".teamtailor.com")
        && !slug.is_empty()
        && slug != "www"
    {
        return Some(AtsCompany {
            name: slug.to_string(),
            board_url: format!("https://{host}"),
            slug: slug.to_string(),
            ats: AtsPlatform::Teamtailor,
            country: "GLOBAL".to_string(),
        });
    }
    if let Some(slug) = host.strip_suffix(".breezy.hr")
        && !slug.is_empty()
        && slug != "www"
    {
        return Some(AtsCompany {
            name: slug.to_string(),
            board_url: format!("https://{host}"),
            slug: slug.to_string(),
            ats: AtsPlatform::Breezy,
            country: "GLOBAL".to_string(),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_overlay_loads_additive_and_tombstones_failsafe() {
        let dir = std::env::temp_dir().join(format!("bs_jobs_overlay_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let toml = r#"
disable = ["linkedin_guest"]

[[sources]]
id = "custom-board"
name = "Custom Job Feed"
url = "https://example.org/jobs.rss"
country = "GLOBAL"
kind = "rss"

[[sources]]
id = "ssrf-board"
name = "Bad"
url = "http://localhost:8080/jobs"
"#;
        std::fs::write(dir.join("jobs.toml"), toml).expect("write");

        let loaded = load_jobs_overlay_from(&dir);
        assert!(loaded.disabled_ids.iter().any(|id| id == "linkedin_guest"));
        assert!(loaded.items.iter().any(|s| s.id == "custom-board"));
        assert!(!loaded.items.iter().any(|s| s.id == "ssrf-board"));
        assert!(!loaded.diagnostics.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}

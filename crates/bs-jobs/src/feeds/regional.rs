#![forbid(unsafe_code)]
//! Curated zero-key regional & remote job board/feed descriptors and
//! `remoteintech` company list parser helper.
//!
//! All descriptors are public, unauthenticated endpoints referencing the
//! declarative registry convention in `sources/ats.toml`.

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Descriptor for a curated zero-key regional or remote job API / RSS feed / directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionalFeedDescriptor {
    /// Stable unique identifier.
    pub id: &'static str,
    /// Human-readable display name.
    pub name: &'static str,
    /// Broad geographic region bucket (`"europe"`, `"global"`, etc.).
    pub region: &'static str,
    /// Uppercase ISO-2 country code or `"GLOBAL"`.
    pub country: &'static str,
    /// Feed/source kind (`"json-api"`, `"rss"`, `"directory"`).
    pub kind: &'static str,
    /// Primary public URL.
    pub url: &'static str,
    /// Optional search URL template.
    pub query_url: Option<&'static str>,
    /// Auth requirement (`"none"` for all entries).
    pub auth: &'static str,
    /// Registry reference (`"sources/ats.toml"`).
    pub registry_ref: &'static str,
    /// Operational notes and attribution.
    pub notes: &'static str,
}

/// Curated zero-key regional and remote job feed descriptors.
pub const REGIONAL_ZERO_KEY_FEEDS: &[RegionalFeedDescriptor] = &[
    RegionalFeedDescriptor {
        id: "jobtech-dev",
        name: "JobTech Dev (Sweden Arbetsformedlingen)",
        region: "europe",
        country: "SE",
        kind: "json-api",
        url: "https://jobsearch.api.jobtechdev.se/search",
        query_url: Some("https://jobsearch.api.jobtechdev.se/search?q={query}&limit={limit}"),
        auth: "none",
        registry_ref: "sources/ats.toml",
        notes: "Public Swedish JobTech Dev JobSearch API; zero API key required.",
    },
    RegionalFeedDescriptor {
        id: "arbeitsagentur",
        name: "Bundesagentur fuer Arbeit (Arbeitsagentur)",
        region: "europe",
        country: "DE",
        kind: "json-api",
        url: "https://rest.arbeitsagentur.de/jobboerse/jobsuche-service/pc/v4/jobs",
        query_url: Some(
            "https://rest.arbeitsagentur.de/jobboerse/jobsuche-service/pc/v4/jobs?was={query}&size={limit}",
        ),
        auth: "none",
        registry_ref: "sources/ats.toml",
        notes: "Public German Federal Employment Agency job search metadata endpoint.",
    },
    RegionalFeedDescriptor {
        id: "4dayweek",
        name: "4DayWeek.io Remote RSS",
        region: "global",
        country: "GLOBAL",
        kind: "rss",
        url: "https://4dayweek.io/rss",
        query_url: None,
        auth: "none",
        registry_ref: "sources/ats.toml",
        notes: "Public zero-key RSS feed of 4-day-week and flexible remote roles.",
    },
    RegionalFeedDescriptor {
        id: "ai-dev-jobs",
        name: "AI Dev Jobs Remote RSS",
        region: "global",
        country: "GLOBAL",
        kind: "rss",
        url: "https://aidevjobs.com/rss",
        query_url: None,
        auth: "none",
        registry_ref: "sources/ats.toml",
        notes: "Public zero-key RSS descriptor for remote AI/ML engineering roles.",
    },
    RegionalFeedDescriptor {
        id: "remoteintech",
        name: "Remote In Tech Company Directory",
        region: "global",
        country: "GLOBAL",
        kind: "directory",
        url: "https://github.com/remoteintech/remote-jobs",
        query_url: None,
        auth: "none",
        registry_ref: "sources/ats.toml",
        notes: "Open-source directory of remote-friendly tech employers and careers URLs.",
    },
];

/// Returns all curated zero-key regional/remote feed descriptors.
#[must_use]
pub fn regional_feeds() -> &'static [RegionalFeedDescriptor] {
    REGIONAL_ZERO_KEY_FEEDS
}

/// Filters curated regional/remote feed descriptors by optional ISO country and/or region.
#[must_use]
pub fn filter_regional_feeds(
    country: Option<&str>,
    region: Option<&str>,
) -> Vec<&'static RegionalFeedDescriptor> {
    let want_country = country.map(|c| c.trim().to_ascii_uppercase());
    let want_region = region.map(|r| r.trim().to_ascii_lowercase());

    REGIONAL_ZERO_KEY_FEEDS
        .iter()
        .filter(|entry| {
            let country_ok = match &want_country {
                None => true,
                Some(c) if c.is_empty() || c == "GLOBAL" => true,
                Some(c) => {
                    entry.country.eq_ignore_ascii_case(c)
                        || entry.country.eq_ignore_ascii_case("GLOBAL")
                }
            };
            let region_ok = match &want_region {
                None => true,
                Some(r) if r.is_empty() || r == "global" => true,
                Some(r) => {
                    entry.region.eq_ignore_ascii_case(r)
                        || entry.region.eq_ignore_ascii_case("global")
                }
            };
            country_ok && region_ok
        })
        .collect()
}

/// Builds a JobTech Dev (Sweden) public search URL for `query` and `limit`.
#[must_use]
pub fn build_jobtech_search_url(query: &str, limit: usize) -> String {
    let q = utf8_percent_encode(query.trim(), NON_ALPHANUMERIC).to_string();
    let capped = limit.clamp(1, 100);
    format!("https://jobsearch.api.jobtechdev.se/search?q={q}&limit={capped}")
}

/// Builds an Arbeitsagentur (Germany) public job search metadata URL for `query` and `size`.
#[must_use]
pub fn build_arbeitsagentur_search_url(query: &str, size: usize) -> String {
    let q = utf8_percent_encode(query.trim(), NON_ALPHANUMERIC).to_string();
    let capped = size.clamp(1, 100);
    format!(
        "https://rest.arbeitsagentur.de/jobboerse/jobsuche-service/pc/v4/jobs?was={q}&size={capped}"
    )
}

/// Parsed company entry from a `remoteintech` JSON or Markdown list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteInTechCompany {
    /// Company display name.
    pub name: String,
    /// Public careers or company URL.
    pub url: String,
    /// Optional hiring region description (e.g. `"Worldwide"`, `"Europe"`).
    pub region: Option<String>,
    /// Optional tech/category tags.
    pub tags: Vec<String>,
}

/// Parses a `remoteintech` company list from either JSON (array/object) or Markdown bullets.
#[must_use]
pub fn parse_remoteintech_companies(raw: &str) -> Vec<RemoteInTechCompany> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        return parse_remoteintech_json(trimmed);
    }
    parse_remoteintech_markdown(trimmed)
}

fn parse_remoteintech_json(raw: &str) -> Vec<RemoteInTechCompany> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let items: &[Value] = if let Some(arr) = val.as_array() {
        arr.as_slice()
    } else if let Some(arr) = val.get("companies").and_then(Value::as_array) {
        arr.as_slice()
    } else {
        return Vec::new();
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(name) = item
            .get("title")
            .or_else(|| item.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(url) = item
            .get("url")
            .or_else(|| item.get("careers_url"))
            .or_else(|| item.get("website"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
        else {
            continue;
        };
        let region = item
            .get("region")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let tags = item
            .get("technologies")
            .or_else(|| item.get("tags"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        out.push(RemoteInTechCompany {
            name: name.to_string(),
            url: url.to_string(),
            region,
            tags,
        });
    }
    out
}

fn parse_remoteintech_markdown(raw: &str) -> Vec<RemoteInTechCompany> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) else {
            continue;
        };
        let Some(link_start) = rest.find('[') else {
            continue;
        };
        let Some(mid) = rest[link_start + 1..].find("](") else {
            continue;
        };
        let name_end = link_start + 1 + mid;
        let name = rest[link_start + 1..name_end].trim();
        let url_start = name_end + 2;
        let Some(url_rel_end) = rest[url_start..].find(')') else {
            continue;
        };
        let url = rest[url_start..url_start + url_rel_end].trim();
        if name.is_empty() || !(url.starts_with("http://") || url.starts_with("https://")) {
            continue;
        }
        let trailing = rest[url_start + url_rel_end + 1..]
            .trim()
            .trim_start_matches(['-', '—', ':', '|'])
            .trim();
        let region = if trailing.is_empty() {
            None
        } else {
            Some(trailing.to_string())
        };
        out.push(RemoteInTechCompany {
            name: name.to_string(),
            url: url.to_string(),
            region,
            tags: Vec::new(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regional_descriptors_cover_required_zero_key_sources() {
        let all = regional_feeds();
        for required_id in [
            "jobtech-dev",
            "arbeitsagentur",
            "4dayweek",
            "ai-dev-jobs",
            "remoteintech",
        ] {
            let found = all.iter().find(|d| d.id == required_id);
            assert!(found.is_some(), "missing descriptor {required_id}");
            let entry = found.expect("checked");
            assert_eq!(entry.auth, "none");
            assert_eq!(entry.registry_ref, "sources/ats.toml");
        }
    }

    #[test]
    fn filter_regional_feeds_matches_country_and_global() {
        let se = filter_regional_feeds(Some("SE"), None);
        assert!(se.iter().any(|e| e.id == "jobtech-dev"));
        assert!(se.iter().any(|e| e.id == "4dayweek"));
        assert!(!se.iter().any(|e| e.id == "arbeitsagentur"));
    }

    #[test]
    fn search_url_builders_encode_queries_and_clamp_limits() {
        assert_eq!(
            build_jobtech_search_url("rust backend", 500),
            "https://jobsearch.api.jobtechdev.se/search?q=rust%20backend&limit=100"
        );
        assert_eq!(
            build_arbeitsagentur_search_url("data engineer", 0),
            "https://rest.arbeitsagentur.de/jobboerse/jobsuche-service/pc/v4/jobs?was=data%20engineer&size=1"
        );
    }

    #[test]
    fn remoteintech_parses_json_and_markdown() {
        let json = r#"[
            { "title": "GitLab", "url": "https://about.gitlab.com/jobs/", "region": "Worldwide", "technologies": ["Ruby", "Go"] }
        ]"#;
        let from_json = parse_remoteintech_companies(json);
        assert_eq!(from_json.len(), 1);
        assert_eq!(from_json[0].name, "GitLab");
        assert_eq!(from_json[0].tags, vec!["ruby", "go"]);

        let md = "- [DuckDuckGo](https://duckduckgo.com/hiring) - Worldwide\n- Not a link\n";
        let from_md = parse_remoteintech_companies(md);
        assert_eq!(from_md.len(), 1);
        assert_eq!(from_md[0].name, "DuckDuckGo");
        assert_eq!(from_md[0].region.as_deref(), Some("Worldwide"));
    }
}

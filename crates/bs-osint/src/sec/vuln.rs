#![forbid(unsafe_code)]
//! Zero-key vulnerability feed parsers and passive clients.
//!
//! Supported upstream sources (all HTTP calls routed through `bs_core::Fetcher`):
//! - **NVD API 2.0** (`services.nvd.nist.gov`, optional `NVD_API_KEY` env var)
//! - **CISA KEV** (`cisa.gov` JSON catalog + `cisagov/kev-data` GitHub mirror)
//! - **FIRST EPSS** (`api.first.org/data/v1/epss?cve=...`)
//! - **OSV.dev** (`api.osv.dev/v1/vulns/{id}`)
//! - **GHSA** (`api.github.com/advisories`)

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bs_core::{FetchRequest, Fetcher};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use serde_sarif::sarif::{
    self, Location, LogicalLocation, Message, MultiformatMessageString, PropertyBag,
    ReportingConfiguration, ReportingConfigurationLevel, ReportingDescriptor, ResultLevel, Run,
    SCHEMA_URL, Sarif, ToolComponent, Version,
};

use super::{EpssScore, KevInfo, Severity, VulnReport, VulnSource, canonical_vuln_id};
use crate::error::{OsintError, Result};

/// NIST NVD API 2.0 CVE endpoint.
pub const NVD_API_BASE_URL: &str = "https://services.nvd.nist.gov/rest/json/cves/2.0";

/// Official CISA Known Exploited Vulnerabilities JSON catalog.
pub const CISA_KEV_URL: &str =
    "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json";

/// Raw GitHub mirror maintained by CISA (`cisagov/kev-data`).
pub const CISA_KEV_MIRROR_URL: &str = "https://raw.githubusercontent.com/cisagov/kev-data/develop/known_exploited_vulnerabilities.json";

/// FIRST EPSS public API endpoint.
pub const FIRST_EPSS_BASE_URL: &str = "https://api.first.org/data/v1/epss";

/// OSV.dev single-vulnerability endpoint prefix.
pub const OSV_VULN_BASE_URL: &str = "https://api.osv.dev/v1/vulns";

/// GitHub Security Advisories REST endpoint.
pub const GHSA_ADVISORIES_BASE_URL: &str = "https://api.github.com/advisories";

/// Shodan CVEDB public zero-key API base URL.
pub const SHODAN_CVEDB_BASE_URL: &str = "https://cvedb.shodan.io";

/// CIRCL public CVE lookup API base URL.
pub const CIRCL_CVE_BASE_URL: &str = "https://cve.circl.lu/api/cve";

/// ENISA European Vulnerability Database (EUVD) public API base URL.
pub const ENISA_EUVD_BASE_URL: &str = "https://euvdservices.enisa.europa.eu/api";

/// Google Open Source Insights (`deps.dev`) public v3alpha API base URL.
pub const DEPS_DEV_BASE_URL: &str = "https://api.deps.dev/v3alpha";

/// `endoflife.date` public JSON API base URL.
pub const ENDOFLIFE_DATE_BASE_URL: &str = "https://endoflife.date/api";

/// Builds the NVD API 2.0 lookup URL for a single CVE ID.
#[must_use]
pub fn nvd_cve_url(cve_id: &str) -> String {
    let canonical = canonical_vuln_id(cve_id);
    let encoded = utf8_percent_encode(&canonical, NON_ALPHANUMERIC);
    format!("{NVD_API_BASE_URL}?cveId={encoded}")
}

/// Builds the FIRST EPSS batch lookup URL for one or more CVE IDs.
#[must_use]
pub fn epss_batch_url(cve_ids: &[&str]) -> String {
    let joined = cve_ids
        .iter()
        .map(|id| canonical_vuln_id(id))
        .collect::<Vec<_>>()
        .join(",");
    let encoded = utf8_percent_encode(&joined, NON_ALPHANUMERIC);
    format!("{FIRST_EPSS_BASE_URL}?cve={encoded}")
}

/// Builds the OSV.dev vulnerability URL for an advisory or CVE ID.
#[must_use]
pub fn osv_vuln_url(id: &str) -> String {
    let encoded = utf8_percent_encode(id.trim(), NON_ALPHANUMERIC);
    format!("{OSV_VULN_BASE_URL}/{encoded}")
}

/// Builds the GHSA REST URL for a single advisory ID.
#[must_use]
pub fn ghsa_advisory_url(ghsa_id: &str) -> String {
    let encoded = utf8_percent_encode(ghsa_id.trim(), NON_ALPHANUMERIC);
    format!("{GHSA_ADVISORIES_BASE_URL}/{encoded}")
}

/// Builds the Shodan CVEDB lookup URL for a single CVE ID.
#[must_use]
pub fn shodan_cvedb_url(cve_id: &str) -> String {
    let canonical = canonical_vuln_id(cve_id);
    let encoded = utf8_percent_encode(&canonical, NON_ALPHANUMERIC);
    format!("{SHODAN_CVEDB_BASE_URL}/cve/{encoded}")
}

/// Builds the CIRCL CVE lookup URL for a single CVE ID.
#[must_use]
pub fn circl_cve_url(cve_id: &str) -> String {
    let canonical = canonical_vuln_id(cve_id);
    let encoded = utf8_percent_encode(&canonical, NON_ALPHANUMERIC);
    format!("{CIRCL_CVE_BASE_URL}/{encoded}")
}

/// Builds the ENISA EUVD lookup URL for an EUVD or CVE ID.
#[must_use]
pub fn enisa_euvd_url(id: &str) -> String {
    let canonical = canonical_vuln_id(id);
    let encoded = utf8_percent_encode(&canonical, NON_ALPHANUMERIC);
    format!("{ENISA_EUVD_BASE_URL}/enisaid?id={encoded}")
}

/// Builds the ENISA EUVD text search URL.
#[must_use]
pub fn enisa_euvd_search_url(query: &str) -> String {
    let encoded = utf8_percent_encode(query.trim(), NON_ALPHANUMERIC);
    format!("{ENISA_EUVD_BASE_URL}/search?text={encoded}")
}

/// Builds the `deps.dev` package version lookup URL (e.g. `cargo`, `npm`, `pypi`, `go`).
#[must_use]
pub fn deps_dev_version_url(system: &str, package: &str, version: &str) -> String {
    let sys = utf8_percent_encode(system.trim(), NON_ALPHANUMERIC);
    let pkg = utf8_percent_encode(package.trim(), NON_ALPHANUMERIC);
    let ver = utf8_percent_encode(version.trim(), NON_ALPHANUMERIC);
    format!("{DEPS_DEV_BASE_URL}/systems/{sys}/packages/{pkg}/versions/{ver}")
}

/// Builds the `endoflife.date` product lifecycle JSON URL.
#[must_use]
pub fn endoflife_product_url(product: &str) -> String {
    let normalized = product.trim().to_ascii_lowercase();
    let encoded = utf8_percent_encode(&normalized, NON_ALPHANUMERIC);
    format!("{ENDOFLIFE_DATE_BASE_URL}/{encoded}.json")
}

fn validate_non_empty_id(id: &str, kind: &str) -> Result<String> {
    let clean = id.trim();
    if clean.is_empty() {
        return Err(OsintError::InvalidInput(format!("{kind} cannot be empty")));
    }
    Ok(clean.to_string())
}

async fn fetch_json_text<F: Fetcher>(
    fetcher: &F,
    url: &str,
    service: &'static str,
    target: &str,
    extra_headers: Vec<(String, String)>,
) -> Result<String> {
    let mut req = FetchRequest::get(url);
    req.headers = extra_headers;
    req.solve_challenges = false;
    req.allow_fallbacks = false;
    req.timeout_ms = 15_000;
    let resp = fetcher.fetch(req).await?;
    if !(200..300).contains(&resp.status) {
        return Err(OsintError::UnexpectedStatus {
            service,
            status: resp.status,
            target: target.to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&resp.body).into_owned())
}

/// Fetches a single CVE from NVD API 2.0 (uses optional `NVD_API_KEY` env var if set).
pub async fn fetch_nvd_cve<F: Fetcher>(fetcher: &F, cve_id: &str) -> Result<Vec<VulnReport>> {
    let clean = validate_non_empty_id(cve_id, "CVE ID")?;
    let url = nvd_cve_url(&clean);
    let mut headers = Vec::new();
    if let Ok(api_key) = std::env::var("NVD_API_KEY") {
        let trimmed = api_key.trim();
        if !trimmed.is_empty() {
            headers.push(("apiKey".to_string(), trimmed.to_string()));
        }
    }
    let body = fetch_json_text(fetcher, &url, "nvd", &clean, headers).await?;
    parse_nvd_response(&body)
}

/// Parses an NVD API 2.0 JSON payload into unified [`VulnReport`] records.
pub fn parse_nvd_response(body: &str) -> Result<Vec<VulnReport>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(items) = root.get("vulnerabilities").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(cve) = item.get("cve") else {
            continue;
        };
        let Some(id) = cve.get("id").and_then(Value::as_str) else {
            continue;
        };
        let mut report = VulnReport::new(id, VulnSource::Nvd);
        report.published = cve
            .get("published")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        report.modified = cve
            .get("lastModified")
            .and_then(Value::as_str)
            .map(ToString::to_string);

        if let Some(descs) = cve.get("descriptions").and_then(Value::as_array) {
            let en = descs
                .iter()
                .find(|d| d.get("lang").and_then(Value::as_str) == Some("en"))
                .or_else(|| descs.first());
            report.summary = en
                .and_then(|d| d.get("value"))
                .and_then(Value::as_str)
                .map(ToString::to_string);
        }

        if let Some(metrics) = cve.get("metrics") {
            let metric_node = [
                "cvssMetricV40",
                "cvssMetricV31",
                "cvssMetricV30",
                "cvssMetricV2",
            ]
            .iter()
            .find_map(|key| {
                metrics
                    .get(*key)
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.first())
            });
            if let Some(data) = metric_node.and_then(|m| m.get("cvssData")) {
                if let Some(score) = data.get("baseScore").and_then(json_f64) {
                    let s = score as f32;
                    report.cvss_score = Some(s);
                    report.severity = Severity::from_cvss_score(s);
                }
                report.cvss_vector = data
                    .get("vectorString")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                if let Some(sev) = data
                    .get("baseSeverity")
                    .or_else(|| metric_node.and_then(|m| m.get("baseSeverity")))
                    .and_then(Value::as_str)
                {
                    let parsed = Severity::from_label(sev);
                    if parsed > report.severity {
                        report.severity = parsed;
                    }
                }
            }
        }

        if let Some(weaknesses) = cve.get("weaknesses").and_then(Value::as_array) {
            for w in weaknesses {
                if let Some(descs) = w.get("description").and_then(Value::as_array) {
                    for d in descs {
                        if let Some(val) = d.get("value").and_then(Value::as_str)
                            && val.starts_with("CWE-")
                            && !report.cwe_ids.contains(&val.to_string())
                        {
                            report.cwe_ids.push(val.to_string());
                        }
                    }
                }
            }
        }

        if let Some(refs) = cve.get("references").and_then(Value::as_array) {
            for r in refs {
                if let Some(url) = r.get("url").and_then(Value::as_str) {
                    report.references.push(url.to_string());
                }
            }
        }

        out.push(report);
    }

    Ok(out)
}

/// Fetches the CISA KEV catalog, falling back to the `cisagov/kev-data` mirror.
pub async fn fetch_cisa_kev<F: Fetcher>(fetcher: &F) -> Result<Vec<VulnReport>> {
    match fetch_json_text(fetcher, CISA_KEV_URL, "cisa_kev", "catalog", Vec::new()).await {
        Ok(body) => parse_cisa_kev(&body),
        Err(_) => {
            let body = fetch_json_text(
                fetcher,
                CISA_KEV_MIRROR_URL,
                "cisa_kev_mirror",
                "catalog",
                Vec::new(),
            )
            .await?;
            parse_cisa_kev(&body)
        }
    }
}

/// Parses a CISA KEV JSON catalog into unified [`VulnReport`] records.
pub fn parse_cisa_kev(body: &str) -> Result<Vec<VulnReport>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(items) = root.get("vulnerabilities").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(id) = item.get("cveID").and_then(Value::as_str) else {
            continue;
        };
        let mut report = VulnReport::new(id, VulnSource::CisaKev);
        report.title = item
            .get("vulnerabilityName")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        report.summary = item
            .get("shortDescription")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        report.severity = Severity::High;
        report.remediation = item
            .get("requiredAction")
            .and_then(Value::as_str)
            .map(ToString::to_string);

        if let Some(cwes) = item.get("cwes").and_then(Value::as_array) {
            for cwe in cwes {
                if let Some(s) = cwe.as_str()
                    && !s.trim().is_empty()
                {
                    report.cwe_ids.push(s.trim().to_string());
                }
            }
        }

        report.kev = Some(KevInfo {
            date_added: item
                .get("dateAdded")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            due_date: item
                .get("dueDate")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            known_ransomware_campaign_use: item
                .get("knownRansomwareCampaignUse")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            required_action: item
                .get("requiredAction")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            vendor_project: item
                .get("vendorProject")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            product: item
                .get("product")
                .and_then(Value::as_str)
                .map(ToString::to_string),
        });

        out.push(report);
    }

    Ok(out)
}

/// Finds a single CVE inside a parsed CISA KEV report slice.
#[must_use]
pub fn lookup_cisa_kev<'a>(reports: &'a [VulnReport], cve_id: &str) -> Option<&'a VulnReport> {
    let key = canonical_vuln_id(cve_id);
    reports.iter().find(|r| r.id == key)
}

/// Fetches batch EPSS scores from FIRST for the provided CVE IDs.
pub async fn fetch_epss_scores<F: Fetcher>(
    fetcher: &F,
    cve_ids: &[&str],
) -> Result<HashMap<String, EpssScore>> {
    if cve_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let url = epss_batch_url(cve_ids);
    let body = fetch_json_text(fetcher, &url, "first_epss", "batch", Vec::new()).await?;
    parse_epss_response(&body)
}

/// Parses a FIRST EPSS JSON response into a map from canonical CVE ID to [`EpssScore`].
pub fn parse_epss_response(body: &str) -> Result<HashMap<String, EpssScore>> {
    let root: Value = serde_json::from_str(body)?;
    let mut map = HashMap::new();
    let Some(items) = root.get("data").and_then(Value::as_array) else {
        return Ok(map);
    };

    for item in items {
        let Some(cve) = item.get("cve").and_then(Value::as_str) else {
            continue;
        };
        let score = item
            .get("epss")
            .and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            })
            .unwrap_or(0.0);
        let percentile = item
            .get("percentile")
            .and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            })
            .unwrap_or(0.0);
        let date = item
            .get("date")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        map.insert(
            canonical_vuln_id(cve),
            EpssScore {
                score,
                percentile,
                date,
            },
        );
    }

    Ok(map)
}

/// Fetches a single vulnerability record from OSV.dev (`/v1/vulns/{id}`).
pub async fn fetch_osv_vuln<F: Fetcher>(fetcher: &F, id: &str) -> Result<VulnReport> {
    let clean = validate_non_empty_id(id, "OSV ID")?;
    let url = osv_vuln_url(&clean);
    let body = fetch_json_text(fetcher, &url, "osv", &clean, Vec::new()).await?;
    parse_osv_vuln(&body)
}

/// Parses an OSV.dev `/v1/vulns/{id}` JSON payload into a [`VulnReport`].
pub fn parse_osv_vuln(body: &str) -> Result<VulnReport> {
    let v: Value = serde_json::from_str(body)?;
    let id = v
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| OsintError::InvalidInput("OSV payload missing `id` field".to_string()))?;
    let mut report = VulnReport::new(id, VulnSource::Osv);
    report.title = v
        .get("summary")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    report.summary = v
        .get("details")
        .or_else(|| v.get("summary"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    report.published = v
        .get("published")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    report.modified = v
        .get("modified")
        .and_then(Value::as_str)
        .map(ToString::to_string);

    if let Some(aliases) = v.get("aliases").and_then(Value::as_array) {
        for a in aliases {
            if let Some(s) = a.as_str() {
                report.aliases.push(canonical_vuln_id(s));
            }
        }
    }

    if let Some(sev_str) = v
        .get("database_specific")
        .and_then(|d| d.get("severity"))
        .and_then(Value::as_str)
    {
        report.severity = Severity::from_label(sev_str);
    }

    if let Some(cwes) = v
        .get("database_specific")
        .and_then(|d| d.get("cwe_ids"))
        .and_then(Value::as_array)
    {
        for cwe in cwes {
            if let Some(s) = cwe.as_str() {
                report.cwe_ids.push(s.to_string());
            }
        }
    }

    if let Some(refs) = v.get("references").and_then(Value::as_array) {
        for r in refs {
            if let Some(url) = r.get("url").and_then(Value::as_str) {
                report.references.push(url.to_string());
            }
        }
    }

    if let Some(affected) = v.get("affected").and_then(Value::as_array) {
        for item in affected {
            if let Some(pkg) = item.get("package") {
                let eco = pkg.get("ecosystem").and_then(Value::as_str).unwrap_or("");
                let name = pkg.get("name").and_then(Value::as_str).unwrap_or("");
                if !name.is_empty() {
                    let coord = if eco.is_empty() {
                        name.to_string()
                    } else {
                        format!("{eco}:{name}")
                    };
                    if !report.affected_packages.contains(&coord) {
                        report.affected_packages.push(coord);
                    }
                }
            }
        }
    }

    Ok(report)
}

/// Fetches a single GitHub Security Advisory (`/advisories/{ghsa_id}`).
pub async fn fetch_ghsa_advisory<F: Fetcher>(fetcher: &F, ghsa_id: &str) -> Result<VulnReport> {
    let clean = validate_non_empty_id(ghsa_id, "GHSA ID")?;
    let url = ghsa_advisory_url(&clean);
    let headers = vec![(
        "Accept".to_string(),
        "application/vnd.github+json".to_string(),
    )];
    let body = fetch_json_text(fetcher, &url, "ghsa", &clean, headers).await?;
    let mut reports = parse_ghsa_advisories(&body)?;
    reports.pop().ok_or_else(|| {
        OsintError::InvalidInput(format!("empty GHSA advisory response for `{clean}`"))
    })
}

/// Parses a GHSA advisory JSON payload (single object or array) into [`VulnReport`]s.
pub fn parse_ghsa_advisories(body: &str) -> Result<Vec<VulnReport>> {
    let root: Value = serde_json::from_str(body)?;
    let nodes: Vec<&Value> = if let Some(arr) = root.as_array() {
        arr.iter().collect()
    } else if root.is_object() {
        vec![&root]
    } else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        let Some(ghsa_id) = node.get("ghsa_id").and_then(Value::as_str) else {
            continue;
        };
        let mut report = VulnReport::new(ghsa_id, VulnSource::Ghsa);
        if let Some(cve) = node.get("cve_id").and_then(Value::as_str)
            && !cve.trim().is_empty()
        {
            report.aliases.push(canonical_vuln_id(cve));
        }
        report.title = node
            .get("summary")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        report.summary = node
            .get("description")
            .or_else(|| node.get("summary"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        if let Some(sev) = node.get("severity").and_then(Value::as_str) {
            report.severity = Severity::from_label(sev);
        }
        if let Some(cvss) = node.get("cvss") {
            if let Some(score) = cvss.get("score").and_then(json_f64) {
                let s = score as f32;
                report.cvss_score = Some(s);
                if report.severity == Severity::Unknown {
                    report.severity = Severity::from_cvss_score(s);
                }
            }
            report.cvss_vector = cvss
                .get("vector_string")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(ToString::to_string);
        }
        if (report.cvss_score.is_none() || report.cvss_vector.is_none())
            && let Some(severities) = node.get("cvss_severities")
        {
            for key in ["cvss_v4", "cvss_v3"] {
                let Some(entry) = severities.get(key) else {
                    continue;
                };
                if report.cvss_score.is_none()
                    && let Some(score) = entry.get("score").and_then(json_f64)
                {
                    let s = score as f32;
                    report.cvss_score = Some(s);
                    if report.severity == Severity::Unknown {
                        report.severity = Severity::from_cvss_score(s);
                    }
                }
                if report.cvss_vector.is_none() {
                    report.cvss_vector = entry
                        .get("vector_string")
                        .and_then(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .map(ToString::to_string);
                }
                if report.cvss_score.is_some() && report.cvss_vector.is_some() {
                    break;
                }
            }
        }
        if let Some(cwes) = node.get("cwes").and_then(Value::as_array) {
            for cwe in cwes {
                if let Some(id) = cwe.get("cwe_id").and_then(Value::as_str) {
                    report.cwe_ids.push(id.to_string());
                }
            }
        }
        report.published = node
            .get("published_at")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        report.modified = node
            .get("updated_at")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        if let Some(html_url) = node.get("html_url").and_then(Value::as_str) {
            report.references.push(html_url.to_string());
        }
        if let Some(vulns) = node.get("vulnerabilities").and_then(Value::as_array) {
            for item in vulns {
                if let Some(pkg) = item.get("package") {
                    let eco = pkg
                        .get("ecosystem")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    let name = pkg.get("name").and_then(Value::as_str).unwrap_or("").trim();
                    if !name.is_empty() {
                        let entry = if eco.is_empty() {
                            name.to_string()
                        } else {
                            format!("{eco}:{name}")
                        };
                        if !report.affected_packages.contains(&entry) {
                            report.affected_packages.push(entry);
                        }
                    }
                }
            }
        }
        out.push(report);
    }

    Ok(out)
}

fn json_f64(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
}

fn json_string_list(value: Option<&Value>) -> Vec<String> {
    let Some(val) = value else {
        return Vec::new();
    };
    if let Some(arr) = val.as_array() {
        arr.iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect()
    } else if let Some(text) = val.as_str() {
        text.lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect()
    } else {
        Vec::new()
    }
}

/// Parses a Shodan CVEDB `/cve/{id}` JSON response into a [`VulnReport`].
pub fn parse_shodan_cvedb_response(body: &str) -> Result<VulnReport> {
    let v: Value = serde_json::from_str(body)?;
    let id = v
        .get("cve_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            OsintError::InvalidInput("Shodan CVEDB payload missing `cve_id`".to_owned())
        })?;
    let mut report = VulnReport::new(id, VulnSource::Other("shodan_cvedb".to_owned()));
    report.summary = v
        .get("summary")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    report.published = v
        .get("published_time")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);

    if let Some(score) = v
        .get("cvss_v3")
        .and_then(json_f64)
        .or_else(|| v.get("cvss").and_then(json_f64))
    {
        let s = score as f32;
        report.cvss_score = Some(s);
        report.severity = Severity::from_cvss_score(s);
    }
    if let Some(epss) = v.get("epss").and_then(json_f64) {
        let percentile = v.get("ranking_epss").and_then(json_f64).unwrap_or(0.0);
        report.epss = Some(EpssScore {
            score: epss,
            percentile,
            date: None,
        });
    }
    if v.get("kev").and_then(Value::as_bool).unwrap_or(false) {
        let ransomware = v.get("ransomware_campaign").and_then(|r| {
            r.as_bool()
                .map(|b| if b { "Known" } else { "Unknown" }.to_owned())
                .or_else(|| r.as_str().map(ToOwned::to_owned))
        });
        report.kev = Some(KevInfo {
            date_added: None,
            due_date: None,
            known_ransomware_campaign_use: ransomware,
            required_action: None,
            vendor_project: None,
            product: None,
        });
    }
    report.references = json_string_list(v.get("references"));
    report.affected_packages = json_string_list(v.get("cpes"));
    Ok(report)
}

/// Parses a CIRCL CVE API response (supports both legacy and CVE 5.0 JSON formats).
pub fn parse_circl_cve_response(body: &str) -> Result<VulnReport> {
    let v: Value = serde_json::from_str(body)?;
    if let Some(meta) = v.get("cveMetadata") {
        let id = meta
            .get("cveId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                OsintError::InvalidInput("CIRCL CVE 5.0 payload missing `cveId`".to_owned())
            })?;
        let mut report = VulnReport::new(id, VulnSource::Other("circl".to_owned()));
        report.published = meta
            .get("datePublished")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        report.modified = meta
            .get("dateUpdated")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);

        if let Some(cna) = v.get("containers").and_then(|c| c.get("cna")) {
            report.title = cna
                .get("title")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            if let Some(descs) = cna.get("descriptions").and_then(Value::as_array) {
                report.summary = descs
                    .iter()
                    .find(|d| d.get("lang").and_then(Value::as_str) == Some("en"))
                    .or_else(|| descs.first())
                    .and_then(|d| d.get("value"))
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
            }
            if let Some(metrics) = cna.get("metrics").and_then(Value::as_array) {
                for metric in metrics {
                    let cvss_obj = metric
                        .get("cvssV4_0")
                        .or_else(|| metric.get("cvssV3_1"))
                        .or_else(|| metric.get("cvssV3_0"));
                    if let Some(cvss) = cvss_obj {
                        if let Some(score) = cvss.get("baseScore").and_then(json_f64) {
                            let s = score as f32;
                            report.cvss_score = Some(s);
                            report.severity = Severity::from_cvss_score(s);
                        }
                        report.cvss_vector = cvss
                            .get("vectorString")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned);
                        break;
                    }
                }
            }
            if let Some(pts) = cna.get("problemTypes").and_then(Value::as_array) {
                for pt in pts {
                    if let Some(descs) = pt.get("descriptions").and_then(Value::as_array) {
                        for d in descs {
                            if let Some(cwe) = d.get("cweId").and_then(Value::as_str)
                                && cwe.starts_with("CWE-")
                                && !report.cwe_ids.contains(&cwe.to_owned())
                            {
                                report.cwe_ids.push(cwe.to_owned());
                            }
                        }
                    }
                }
            }
            if let Some(refs) = cna.get("references").and_then(Value::as_array) {
                for r in refs {
                    if let Some(url) = r.get("url").and_then(Value::as_str) {
                        report.references.push(url.to_owned());
                    }
                }
            }
        }
        return Ok(report);
    }

    let id = v
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| OsintError::InvalidInput("CIRCL payload missing `id`".to_owned()))?;
    let mut report = VulnReport::new(id, VulnSource::Other("circl".to_owned()));
    report.summary = v
        .get("summary")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    report.published = v
        .get("Published")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    report.modified = v
        .get("Modified")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    if let Some(score) = v.get("cvss").and_then(json_f64) {
        let s = score as f32;
        report.cvss_score = Some(s);
        report.severity = Severity::from_cvss_score(s);
    }
    report.cvss_vector = v
        .get("cvss-vector")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    if let Some(cwe) = v.get("cwe").and_then(Value::as_str)
        && cwe.starts_with("CWE-")
    {
        report.cwe_ids.push(cwe.to_owned());
    }
    report.references = json_string_list(v.get("references"));
    Ok(report)
}

/// Parses an ENISA EUVD JSON payload (single entry, `{ items: [...] }`, or top-level array).
pub fn parse_enisa_euvd_response(body: &str) -> Result<Vec<VulnReport>> {
    let root: Value = serde_json::from_str(body)?;
    let nodes: Vec<&Value> = if let Some(arr) = root.as_array() {
        arr.iter().collect()
    } else if let Some(arr) = root.get("items").and_then(Value::as_array) {
        arr.iter().collect()
    } else if root.is_object() {
        vec![&root]
    } else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        let Some(id) = node
            .get("id")
            .or_else(|| node.get("enisaId"))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        else {
            continue;
        };
        let mut report = VulnReport::new(id, VulnSource::Other("enisa_euvd".to_owned()));
        report.summary = node
            .get("description")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        report.published = node
            .get("datePublished")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        report.modified = node
            .get("dateUpdated")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        report.cvss_vector = node
            .get("baseScoreVector")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        if let Some(score) = node.get("baseScore").and_then(json_f64) {
            let s = score as f32;
            report.cvss_score = Some(s);
            report.severity = Severity::from_cvss_score(s);
        }
        for alias in json_string_list(node.get("aliases")) {
            let canonical = canonical_vuln_id(&alias);
            if canonical != report.id && !report.aliases.contains(&canonical) {
                report.aliases.push(canonical);
            }
        }
        report.references = json_string_list(node.get("references"));
        if let Some(products) = node.get("enisaIdProduct").and_then(Value::as_array) {
            for item in products {
                if let Some(name) = item
                    .get("product")
                    .and_then(|p| p.get("name"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    && !report.affected_packages.contains(&name.to_owned())
                {
                    report.affected_packages.push(name.to_owned());
                }
            }
        }
        out.push(report);
    }
    Ok(out)
}

/// Package version metadata returned by `deps.dev` v3alpha.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepsDevVersionInfo {
    /// Package ecosystem/system (e.g. `CARGO`, `NPM`, `PYPI`).
    pub system: String,
    /// Package name.
    pub name: String,
    /// Package version string.
    pub version: String,
    /// Whether this version is the default/latest version reported by `deps.dev`.
    pub is_default: bool,
    /// Associated advisory IDs (e.g. `GHSA-...`, `RUSTSEC-...`).
    #[serde(default)]
    pub advisory_ids: Vec<String>,
    /// SPDX license identifiers reported for this version.
    #[serde(default)]
    pub licenses: Vec<String>,
}

/// Parses a `deps.dev` `/v3alpha/systems/{sys}/packages/{pkg}/versions/{ver}` JSON response.
pub fn parse_deps_dev_version(body: &str) -> Result<DepsDevVersionInfo> {
    let v: Value = serde_json::from_str(body)?;
    let key = v.get("versionKey").ok_or_else(|| {
        OsintError::InvalidInput("deps.dev payload missing `versionKey`".to_owned())
    })?;
    let system = key
        .get("system")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let name = key
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let version = key
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let is_default = v.get("isDefault").and_then(Value::as_bool).unwrap_or(false);
    let advisory_ids = v
        .get("advisoryKeys")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("id").and_then(Value::as_str))
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let licenses = json_string_list(v.get("licenses"));
    Ok(DepsDevVersionInfo {
        system,
        name,
        version,
        is_default,
        advisory_ids,
        licenses,
    })
}

/// Product release-cycle metadata returned by `endoflife.date`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndOfLifeCycle {
    /// Release cycle identifier (e.g. `"3.12"`, `"22"`).
    pub cycle: String,
    /// Initial release date (`YYYY-MM-DD`), if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_date: Option<String>,
    /// End-of-life date string or boolean serialized as string (`"true"`/`"false"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eol: Option<String>,
    /// Latest patch version in this cycle, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest: Option<String>,
    /// Whether this cycle is Long-Term Support (LTS), if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lts: Option<bool>,
    /// Active support end date or boolean serialized as string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support: Option<String>,
}

fn scalar_to_opt_string(v: Option<&Value>) -> Option<String> {
    let val = v?;
    match val {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Parses an `endoflife.date` `/api/{product}.json` array response.
pub fn parse_endoflife_response(body: &str) -> Result<Vec<EndOfLifeCycle>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(items) = root.as_array() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(cycle) = scalar_to_opt_string(item.get("cycle")) else {
            continue;
        };
        let lts = item.get("lts").and_then(|v| {
            v.as_bool()
                .or_else(|| v.as_str().map(|s| !s.is_empty() && s != "false"))
        });
        out.push(EndOfLifeCycle {
            cycle,
            release_date: scalar_to_opt_string(item.get("releaseDate")),
            eol: scalar_to_opt_string(item.get("eol")),
            latest: scalar_to_opt_string(item.get("latest")),
            lts,
            support: scalar_to_opt_string(item.get("support")),
        });
    }
    Ok(out)
}

/// Normalized software component extracted from a CycloneDX or SPDX JSON SBOM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SbomComponent {
    /// Component or package name.
    pub name: String,
    /// Component version string, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Package URL (`pkg:<ecosystem>/...`), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purl: Option<String>,
    /// Derived ecosystem identifier (e.g. `cargo`, `npm`, `pypi`), if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ecosystem: Option<String>,
    /// Detected SBOM format (`"cyclonedx"` or `"spdx"`).
    pub format: String,
}

fn extract_ecosystem_from_purl(purl: &str) -> Option<String> {
    let rest = purl.trim().strip_prefix("pkg:")?;
    let eco = rest.split('/').next()?.trim();
    (!eco.is_empty()).then(|| eco.to_ascii_lowercase())
}

fn collect_cyclonedx_components(
    items: &[Value],
    out: &mut Vec<SbomComponent>,
    seen: &mut BTreeSet<(String, Option<String>, Option<String>)>,
) {
    for item in items {
        if let Some(name) = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let version = item
                .get("version")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            let purl = item
                .get("purl")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
            let ecosystem = purl
                .as_deref()
                .and_then(extract_ecosystem_from_purl)
                .or_else(|| {
                    item.get("group")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_ascii_lowercase)
                });
            let key = (name.to_owned(), version.clone(), purl.clone());
            if seen.insert(key) {
                out.push(SbomComponent {
                    name: name.to_owned(),
                    version,
                    purl,
                    ecosystem,
                    format: "cyclonedx".to_owned(),
                });
            }
        }
        if let Some(nested) = item.get("components").and_then(Value::as_array) {
            collect_cyclonedx_components(nested, out, seen);
        }
    }
}

/// Pure-Rust component extractor for CycloneDX and SPDX JSON SBOM documents
/// (used by `--sbom-file` workflows).
pub fn extract_sbom_components(body: &str) -> Result<Vec<SbomComponent>> {
    let root: Value = serde_json::from_str(body)?;
    let is_cyclonedx = root
        .get("bomFormat")
        .and_then(Value::as_str)
        .is_some_and(|s| s.eq_ignore_ascii_case("cyclonedx"))
        || root.get("components").and_then(Value::as_array).is_some();
    let is_spdx = root.get("spdxVersion").is_some()
        || root.get("packages").and_then(Value::as_array).is_some();

    let mut out = Vec::new();
    let mut seen: BTreeSet<(String, Option<String>, Option<String>)> = BTreeSet::new();

    if is_cyclonedx {
        if let Some(items) = root.get("components").and_then(Value::as_array) {
            collect_cyclonedx_components(items, &mut out, &mut seen);
        }
        return Ok(out);
    }

    if is_spdx {
        if let Some(packages) = root.get("packages").and_then(Value::as_array) {
            for pkg in packages {
                let Some(name) = pkg
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let version = pkg
                    .get("versionInfo")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned);
                let purl = pkg
                    .get("externalRefs")
                    .and_then(Value::as_array)
                    .and_then(|refs| {
                        refs.iter().find_map(|r| {
                            let ref_type =
                                r.get("referenceType").and_then(Value::as_str).unwrap_or("");
                            if ref_type.eq_ignore_ascii_case("purl") {
                                r.get("referenceLocator")
                                    .and_then(Value::as_str)
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(ToOwned::to_owned)
                            } else {
                                None
                            }
                        })
                    });
                let ecosystem = purl.as_deref().and_then(extract_ecosystem_from_purl);
                let key = (name.to_owned(), version.clone(), purl.clone());
                if seen.insert(key) {
                    out.push(SbomComponent {
                        name: name.to_owned(),
                        version,
                        purl,
                        ecosystem,
                        format: "spdx".to_owned(),
                    });
                }
            }
        }
        return Ok(out);
    }

    Err(OsintError::InvalidInput(
        "unrecognized SBOM JSON format (expected CycloneDX or SPDX)".to_owned(),
    ))
}

const fn sarif_result_level(severity: Severity) -> ResultLevel {
    match severity {
        Severity::Critical | Severity::High => ResultLevel::Error,
        Severity::Medium => ResultLevel::Warning,
        Severity::Low | Severity::Info | Severity::Unknown => ResultLevel::Note,
    }
}

const fn sarif_config_level(severity: Severity) -> ReportingConfigurationLevel {
    match severity {
        Severity::Critical | Severity::High => ReportingConfigurationLevel::Error,
        Severity::Medium => ReportingConfigurationLevel::Warning,
        Severity::Low | Severity::Info | Severity::Unknown => ReportingConfigurationLevel::Note,
    }
}

/// Builds a strongly typed [`Sarif`] `2.1.0` document from unified [`VulnReport`] slices,
/// backed by `serde-sarif` `0.8`.
#[must_use]
pub fn vulns_to_sarif(reports: &[VulnReport], tool_name: &str, tool_version: &str) -> Sarif {
    let mut seen_rules = BTreeSet::new();
    let mut rules: Vec<ReportingDescriptor> = Vec::new();
    let mut results: Vec<sarif::Result> = Vec::with_capacity(reports.len());

    for report in reports {
        let short_text = report
            .title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&report.id);

        if seen_rules.insert(report.id.clone()) {
            let mut rule_props: BTreeMap<String, Value> = BTreeMap::new();
            rule_props.insert(
                "tags".to_owned(),
                json!(["security", "vulnerability", report.severity.as_str()]),
            );
            if !report.cwe_ids.is_empty() {
                rule_props.insert("cwe".to_owned(), json!(report.cwe_ids));
            }
            if let Some(score) = report.cvss_score
                && score.is_finite()
            {
                rule_props.insert("cvss".to_owned(), json!(f64::from(score)));
            }

            let mut rule = ReportingDescriptor::builder()
                .id(report.id.as_str())
                .name(report.id.as_str())
                .short_description(MultiformatMessageString::builder().text(short_text).build())
                .default_configuration(
                    ReportingConfiguration::builder()
                        .level(Value::String(
                            sarif_config_level(report.severity).to_string(),
                        ))
                        .build(),
                )
                .properties(
                    PropertyBag::builder()
                        .additional_properties(rule_props)
                        .build(),
                )
                .build();

            if let Some(summary) = report.summary.as_deref().filter(|s| !s.trim().is_empty()) {
                rule.full_description =
                    Some(MultiformatMessageString::builder().text(summary).build());
            }
            if let Some(remediation) = report
                .remediation
                .as_deref()
                .filter(|s| !s.trim().is_empty())
            {
                rule.help = Some(
                    MultiformatMessageString::builder()
                        .text(remediation)
                        .build(),
                );
            }
            if let Some(first_ref) = report.references.first() {
                rule.help_uri = Some(first_ref.clone());
            }
            rules.push(rule);
        }

        let message_text = report
            .summary
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(report.title.as_deref().filter(|s| !s.trim().is_empty()))
            .unwrap_or(&report.id);

        let mut res_props: BTreeMap<String, Value> = BTreeMap::new();
        res_props.insert("severity".to_owned(), json!(report.severity.as_str()));
        res_props.insert("in_cisa_kev".to_owned(), json!(report.kev.is_some()));
        if let Some(score) = report.cvss_score
            && score.is_finite()
        {
            res_props.insert("cvss_score".to_owned(), json!(f64::from(score)));
        }
        if let Some(epss) = &report.epss
            && epss.score.is_finite()
        {
            res_props.insert("epss_score".to_owned(), json!(epss.score));
        }
        if !report.affected_packages.is_empty() {
            res_props.insert(
                "affected_packages".to_owned(),
                json!(report.affected_packages),
            );
        }

        let mut res = sarif::Result::builder()
            .rule_id(report.id.as_str())
            .level(sarif_result_level(report.severity))
            .message(Message::builder().text(message_text).build())
            .properties(
                PropertyBag::builder()
                    .additional_properties(res_props)
                    .build(),
            )
            .build();

        if !report.affected_packages.is_empty() {
            let logical_locs: Vec<LogicalLocation> = report
                .affected_packages
                .iter()
                .map(|pkg| {
                    LogicalLocation::builder()
                        .name(pkg.as_str())
                        .kind("package")
                        .build()
                })
                .collect();
            res.locations = Some(vec![
                Location::builder().logical_locations(logical_locs).build(),
            ]);
        }
        results.push(res);
    }

    let driver = ToolComponent::builder()
        .name(tool_name)
        .version(tool_version)
        .information_uri("https://github.com/priaansh-gupta/beast-search")
        .rules(rules)
        .build();

    let run = Run::builder().tool(driver).results(results).build();

    Sarif::builder()
        .version(Value::String(Version::V2_1_0.to_string()))
        .schema(SCHEMA_URL)
        .runs(vec![run])
        .build()
}

/// Serializes unified [`VulnReport`] slices as a valid SARIF `2.1.0` JSON document
/// using `serde-sarif` `0.8`.
pub fn vulns_to_sarif_json(
    reports: &[VulnReport],
    tool_name: &str,
    tool_version: &str,
) -> Result<String> {
    let doc = vulns_to_sarif(reports, tool_name, tool_version);
    Ok(serde_json::to_string_pretty(&doc)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_builders_encode_inputs() {
        assert_eq!(
            nvd_cve_url("cve-2024-1234"),
            "https://services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE%2D2024%2D1234"
        );
        assert_eq!(
            epss_batch_url(&["cve-2024-1", "CVE-2024-2"]),
            "https://api.first.org/data/v1/epss?cve=CVE%2D2024%2D1%2CCVE%2D2024%2D2"
        );
        assert_eq!(
            osv_vuln_url("GHSA-1234"),
            "https://api.osv.dev/v1/vulns/GHSA%2D1234"
        );
        assert_eq!(
            ghsa_advisory_url("GHSA-1234"),
            "https://api.github.com/advisories/GHSA%2D1234"
        );
    }

    #[test]
    fn parse_nvd_fixture() {
        let fixture = r#"{
            "vulnerabilities": [{
                "cve": {
                    "id": "CVE-2024-9999",
                    "published": "2024-05-01T00:00:00.000",
                    "lastModified": "2024-05-02T00:00:00.000",
                    "descriptions": [{"lang": "en", "value": "Sample NVD flaw"}],
                    "metrics": {
                        "cvssMetricV31": [{
                            "cvssData": {
                                "baseScore": 9.8,
                                "baseSeverity": "CRITICAL",
                                "vectorString": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"
                            }
                        }]
                    },
                    "weaknesses": [{"description": [{"lang": "en", "value": "CWE-78"}]}],
                    "references": [{"url": "https://nvd.nist.gov/vuln/detail/CVE-2024-9999"}]
                }
            }]
        }"#;

        let out = parse_nvd_response(fixture).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "CVE-2024-9999");
        assert_eq!(out[0].severity, Severity::Critical);
        assert_eq!(out[0].cvss_score, Some(9.8));
        assert_eq!(out[0].cwe_ids, vec!["CWE-78"]);
    }

    #[test]
    fn parse_cisa_kev_fixture() {
        let fixture = r#"{
            "vulnerabilities": [{
                "cveID": "CVE-2023-44487",
                "vendorProject": "HTTP/2",
                "product": "Protocol",
                "vulnerabilityName": "HTTP/2 Rapid Reset",
                "dateAdded": "2023-10-10",
                "dueDate": "2023-10-31",
                "shortDescription": "DoS via stream resets",
                "requiredAction": "Apply vendor patches.",
                "knownRansomwareCampaignUse": "Unknown",
                "cwes": ["CWE-400"]
            }]
        }"#;

        let out = parse_cisa_kev(fixture).unwrap();
        assert_eq!(out.len(), 1);
        assert!(lookup_cisa_kev(&out, "cve-2023-44487").is_some());
        assert_eq!(
            out[0].kev.as_ref().unwrap().vendor_project.as_deref(),
            Some("HTTP/2")
        );
    }

    #[test]
    fn parse_epss_fixture() {
        let fixture = r#"{
            "data": [
                {"cve": "CVE-2024-9999", "epss": "0.84210", "percentile": "0.99123", "date": "2026-12-01"}
            ]
        }"#;

        let map = parse_epss_response(fixture).unwrap();
        let score = map.get("CVE-2024-9999").unwrap();
        assert!((score.score - 0.8421).abs() < 1e-6);
        assert!((score.percentile - 0.99123).abs() < 1e-6);
    }

    #[test]
    fn parse_osv_and_ghsa_fixtures() {
        let osv_fixture = r#"{
            "id": "RUSTSEC-2024-0001",
            "aliases": ["CVE-2024-1111"],
            "summary": "Buffer check issue",
            "details": "Detailed explanation",
            "database_specific": {"severity": "HIGH", "cwe_ids": ["CWE-120"]},
            "affected": [{"package": {"ecosystem": "crates.io", "name": "example"}}],
            "references": [{"url": "https://rustsec.org/advisories/RUSTSEC-2024-0001"}]
        }"#;
        let osv = parse_osv_vuln(osv_fixture).unwrap();
        assert_eq!(osv.id, "RUSTSEC-2024-0001");
        assert_eq!(osv.severity, Severity::High);
        assert_eq!(osv.affected_packages, vec!["crates.io:example"]);

        let ghsa_fixture = r#"{
            "ghsa_id": "GHSA-aaaa-bbbb-cccc",
            "cve_id": "CVE-2024-2222",
            "summary": "Prototype pollution",
            "severity": "moderate",
            "cvss": {"score": 6.1, "vector_string": "CVSS:3.1/AV:N/AC:L/PR:N/UI:R/S:C/C:L/I:L/A:N"},
            "cwes": [{"cwe_id": "CWE-1321"}],
            "html_url": "https://github.com/advisories/GHSA-aaaa-bbbb-cccc",
            "vulnerabilities": [{"package": {"ecosystem": "npm", "name": "demo"}}]
        }"#;
        let ghsa = parse_ghsa_advisories(ghsa_fixture).unwrap();
        assert_eq!(ghsa.len(), 1);
        assert_eq!(ghsa[0].severity, Severity::Medium);
        assert_eq!(ghsa[0].aliases, vec!["CVE-2024-2222"]);
        assert_eq!(ghsa[0].affected_packages, vec!["npm:demo"]);
    }

    #[test]
    fn parse_ghsa_dedups_packages_and_omits_empty_ecosystem_colon() {
        let ghsa_fixture = r#"{
            "ghsa_id": "GHSA-1111-2222-3333",
            "summary": "Dedup test",
            "vulnerabilities": [
                {"package": {"ecosystem": "npm", "name": "demo"}},
                {"package": {"ecosystem": "npm", "name": "demo"}},
                {"package": {"ecosystem": "", "name": "bare-pkg"}},
                {"package": {"name": "bare-pkg"}},
                {"package": {"ecosystem": "  ", "name": "  another  "}}
            ]
        }"#;
        let ghsa = parse_ghsa_advisories(ghsa_fixture).unwrap();
        assert_eq!(ghsa.len(), 1);
        assert_eq!(
            ghsa[0].affected_packages,
            vec!["npm:demo", "bare-pkg", "another"]
        );
    }

    #[test]
    fn parses_shodan_circl_enisa_deps_dev_and_endoflife_fixtures() {
        assert_eq!(
            shodan_cvedb_url("cve-2024-5555"),
            "https://cvedb.shodan.io/cve/CVE%2D2024%2D5555"
        );
        let shodan = parse_shodan_cvedb_response(
            r#"{
                "cve_id": "CVE-2024-5555",
                "summary": "Remote flaw",
                "cvss_v3": 9.1,
                "epss": 0.42,
                "ranking_epss": 0.95,
                "kev": true,
                "ransomware_campaign": true,
                "references": ["https://example.com/ref"],
                "cpes": ["cpe:2.3:a:vendor:product:1.0"]
            }"#,
        )
        .unwrap();
        assert_eq!(shodan.severity, Severity::Critical);
        assert!(shodan.kev.is_some());
        assert_eq!(shodan.epss.as_ref().map(|e| e.score), Some(0.42));

        assert_eq!(
            circl_cve_url("CVE-2024-6666"),
            "https://cve.circl.lu/api/cve/CVE%2D2024%2D6666"
        );
        let circl_v5 = parse_circl_cve_response(
            r#"{
                "cveMetadata": {"cveId": "CVE-2024-6666", "datePublished": "2024-06-01"},
                "containers": {
                    "cna": {
                        "title": "Sample v5 flaw",
                        "descriptions": [{"lang": "en", "value": "Desc"}],
                        "metrics": [{"cvssV3_1": {"baseScore": 7.8, "vectorString": "CVSS:3.1/AV:L"}}],
                        "problemTypes": [{"descriptions": [{"cweId": "CWE-20"}]}],
                        "references": [{"url": "https://cve.org/CVERecord?id=CVE-2024-6666"}]
                    }
                }
            }"#,
        )
        .unwrap();
        assert_eq!(circl_v5.id, "CVE-2024-6666");
        assert_eq!(circl_v5.severity, Severity::High);
        assert_eq!(circl_v5.cwe_ids, vec!["CWE-20"]);

        let circl_legacy = parse_circl_cve_response(
            r#"{"id":"CVE-2020-0001","summary":"Legacy","cvss":5.0,"cwe":"CWE-79","references":["https://example.com"]}"#,
        )
        .unwrap();
        assert_eq!(circl_legacy.severity, Severity::Medium);

        assert!(enisa_euvd_url("EUVD-2024-0001").contains("enisaid?id=EUVD%2D2024%2D0001"));
        assert!(enisa_euvd_search_url("openssl").contains("search?text=openssl"));
        let euvd = parse_enisa_euvd_response(
            r#"{"items":[{"id":"EUVD-2024-0001","aliases":"CVE-2024-7777\nGHSA-abcd-efgh-ijkl","description":"EU advisory","baseScore":8.2,"references":"https://euvd.example/1","enisaIdProduct":[{"product":{"name":"demo-lib"}}]}]}"#,
        )
        .unwrap();
        assert_eq!(euvd.len(), 1);
        assert_eq!(euvd[0].severity, Severity::High);
        assert_eq!(
            euvd[0].aliases,
            vec!["CVE-2024-7777", "GHSA-ABCD-EFGH-IJKL"]
        );
        assert_eq!(euvd[0].affected_packages, vec!["demo-lib"]);

        assert!(
            deps_dev_version_url("cargo", "serde", "1.0.200")
                .contains("/systems/cargo/packages/serde/versions/1%2E0%2E200")
        );
        let deps = parse_deps_dev_version(
            r#"{"versionKey":{"system":"CARGO","name":"serde","version":"1.0.200"},"isDefault":true,"advisoryKeys":[{"id":"RUSTSEC-2024-9999"}],"licenses":["MIT","Apache-2.0"]}"#,
        )
        .unwrap();
        assert!(deps.is_default);
        assert_eq!(deps.advisory_ids, vec!["RUSTSEC-2024-9999"]);

        assert_eq!(
            endoflife_product_url("Python"),
            "https://endoflife.date/api/python.json"
        );
        let eol = parse_endoflife_response(
            r#"[{"cycle":"3.12","releaseDate":"2023-10-02","eol":"2028-10-31","latest":"3.12.5","lts":false,"support":"2025-04-02"}]"#,
        )
        .unwrap();
        assert_eq!(eol.len(), 1);
        assert_eq!(eol[0].cycle, "3.12");
        assert_eq!(eol[0].lts, Some(false));
    }

    #[test]
    fn extracts_cyclonedx_and_spdx_sbom_components() {
        let cyclonedx = r#"{
            "bomFormat": "CycloneDX",
            "components": [
                {
                    "name": "serde",
                    "version": "1.0.200",
                    "purl": "pkg:cargo/serde@1.0.200",
                    "components": [
                        {"name": "serde_derive", "version": "1.0.200", "purl": "pkg:cargo/serde_derive@1.0.200"}
                    ]
                },
                {"name": "serde", "version": "1.0.200", "purl": "pkg:cargo/serde@1.0.200"}
            ]
        }"#;
        let cdx_comps = extract_sbom_components(cyclonedx).unwrap();
        assert_eq!(cdx_comps.len(), 2);
        assert_eq!(cdx_comps[0].ecosystem.as_deref(), Some("cargo"));
        assert_eq!(cdx_comps[0].format, "cyclonedx");

        let spdx = r#"{
            "spdxVersion": "SPDX-2.3",
            "packages": [
                {
                    "name": "lodash",
                    "versionInfo": "4.17.21",
                    "externalRefs": [
                        {"referenceType": "purl", "referenceLocator": "pkg:npm/lodash@4.17.21"}
                    ]
                }
            ]
        }"#;
        let spdx_comps = extract_sbom_components(spdx).unwrap();
        assert_eq!(spdx_comps.len(), 1);
        assert_eq!(spdx_comps[0].name, "lodash");
        assert_eq!(spdx_comps[0].ecosystem.as_deref(), Some("npm"));
        assert_eq!(spdx_comps[0].format, "spdx");

        assert!(extract_sbom_components(r#"{"foo":"bar"}"#).is_err());
    }

    #[test]
    fn serializes_vulns_to_valid_sarif_2_1_0() {
        let mut r = VulnReport::new("CVE-2024-8888", VulnSource::Nvd);
        r.title = Some("Sample vulnerability".to_owned());
        r.summary = Some("Test summary for SARIF serialization".to_owned());
        r.severity = Severity::High;
        r.cvss_score = Some(8.4);
        r.cwe_ids = vec!["CWE-79".to_owned()];
        r.references = vec!["https://nvd.nist.gov/vuln/detail/CVE-2024-8888".to_owned()];
        r.affected_packages = vec!["npm:demo".to_owned()];
        r.remediation = Some("Upgrade demo to >= 2.0.0".to_owned());

        let sarif_str = vulns_to_sarif_json(&[r.clone()], "bs-osint", "0.5.0").unwrap();
        let parsed: Value = serde_json::from_str(&sarif_str).unwrap();
        assert_eq!(parsed["version"], "2.1.0");
        assert_eq!(parsed["$schema"], SCHEMA_URL);
        assert_eq!(parsed["runs"][0]["tool"]["driver"]["name"], "bs-osint");
        assert_eq!(
            parsed["runs"][0]["tool"]["driver"]["rules"][0]["id"],
            "CVE-2024-8888"
        );
        assert_eq!(
            parsed["runs"][0]["tool"]["driver"]["rules"][0]["helpUri"],
            "https://nvd.nist.gov/vuln/detail/CVE-2024-8888"
        );
        assert_eq!(parsed["runs"][0]["results"][0]["ruleId"], "CVE-2024-8888");
        assert_eq!(parsed["runs"][0]["results"][0]["level"], "error");
        assert_eq!(
            parsed["runs"][0]["results"][0]["locations"][0]["logicalLocations"][0]["name"],
            "npm:demo"
        );

        // Strongly-typed serde_sarif::sarif::Sarif roundtrip deserialization.
        let decoded: Sarif = serde_json::from_str(&sarif_str)
            .expect("SARIF output must roundtrip into serde_sarif::sarif::Sarif");
        assert_eq!(decoded.version, Value::String("2.1.0".to_owned()));
        assert_eq!(decoded.schema.as_deref(), Some(SCHEMA_URL));
        assert_eq!(decoded.runs.len(), 1);
        assert_eq!(decoded.runs[0].results.as_ref().map(Vec::len), Some(1));

        // Duplicate CVE IDs deduplicate tool.driver.rules while emitting both results.
        let dup_sarif = vulns_to_sarif(&[r.clone(), r], "bs-osint", "0.5.0");
        assert_eq!(
            dup_sarif.runs[0].tool.driver.rules.as_ref().map(Vec::len),
            Some(1)
        );
        assert_eq!(dup_sarif.runs[0].results.as_ref().map(Vec::len), Some(2));
    }

    #[test]
    fn sarif_handles_empty_vuln_slice_roundtrip() {
        let sarif_str = vulns_to_sarif_json(&[], "bs-osint", "0.5.0").unwrap();
        let decoded: Sarif = serde_json::from_str(&sarif_str)
            .expect("empty SARIF output must deserialize as serde_sarif::sarif::Sarif");
        assert_eq!(decoded.version, Value::String("2.1.0".to_owned()));
        assert_eq!(decoded.schema.as_deref(), Some(SCHEMA_URL));
        assert_eq!(decoded.runs.len(), 1);
        assert_eq!(decoded.runs[0].results.as_ref().map(Vec::len), Some(0));
    }

    #[test]
    fn parse_nvd_prefers_cvss_v40_and_skips_empty_arrays() {
        let v40_fixture = r#"{
            "vulnerabilities": [{
                "cve": {
                    "id": "CVE-2026-4001",
                    "descriptions": [{"lang": "en", "value": "CVSS 4.0 test"}],
                    "metrics": {
                        "cvssMetricV40": [{
                            "cvssData": {
                                "version": "4.0",
                                "baseScore": 9.3,
                                "baseSeverity": "CRITICAL",
                                "vectorString": "CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:H/VI:H/VA:H/SC:N/SI:N/SA:N"
                            }
                        }],
                        "cvssMetricV31": [{
                            "cvssData": {
                                "baseScore": 7.5,
                                "baseSeverity": "HIGH",
                                "vectorString": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:N/A:N"
                            }
                        }]
                    }
                }
            }]
        }"#;
        let out = parse_nvd_response(v40_fixture).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].cvss_score, Some(9.3));
        assert_eq!(out[0].severity, Severity::Critical);
        assert!(
            out[0]
                .cvss_vector
                .as_deref()
                .is_some_and(|v| v.starts_with("CVSS:4.0/"))
        );

        let empty_v40_fixture = r#"{
            "vulnerabilities": [{
                "cve": {
                    "id": "CVE-2026-4002",
                    "descriptions": [{"lang": "en", "value": "Empty V40 array fallback"}],
                    "metrics": {
                        "cvssMetricV40": [],
                        "cvssMetricV31": [{
                            "cvssData": {
                                "baseScore": 8.1,
                                "baseSeverity": "HIGH",
                                "vectorString": "CVSS:3.1/AV:N/AC:H/PR:N/UI:N/S:U/C:H/I:H/A:H"
                            }
                        }]
                    }
                }
            }]
        }"#;
        let fallback = parse_nvd_response(empty_v40_fixture).unwrap();
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0].cvss_score, Some(8.1));
        assert_eq!(fallback[0].severity, Severity::High);
    }

    #[test]
    fn parse_nvd_reads_outer_base_severity_for_cvss_v2() {
        let v2_fixture = r#"{
            "vulnerabilities": [{
                "cve": {
                    "id": "CVE-2015-0001",
                    "descriptions": [{"lang": "en", "value": "Legacy V2 metric"}],
                    "metrics": {
                        "cvssMetricV2": [{
                            "baseSeverity": "HIGH",
                            "cvssData": {
                                "baseScore": 7.5,
                                "vectorString": "AV:N/AC:L/Au:N/C:P/I:P/A:P"
                            }
                        }]
                    }
                }
            }]
        }"#;
        let out = parse_nvd_response(v2_fixture).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].cvss_score, Some(7.5));
        assert_eq!(out[0].severity, Severity::High);
    }

    #[test]
    fn parse_ghsa_handles_cvss_severities_v4_fallback_and_null_legacy_cvss() {
        let fixture = r#"{
            "ghsa_id": "GHSA-4444-5555-6666",
            "summary": "CVSS v4 advisory",
            "cvss": {"score": null, "vector_string": null},
            "cvss_severities": {
                "cvss_v3": {"score": 7.2, "vector_string": "CVSS:3.1/AV:N/AC:L/PR:H/UI:N/S:U/C:H/I:H/A:H"},
                "cvss_v4": {"score": 9.1, "vector_string": "CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:H/VI:H/VA:H/SC:N/SI:N/SA:N"}
            }
        }"#;
        let out = parse_ghsa_advisories(fixture).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].cvss_score, Some(9.1));
        assert_eq!(out[0].severity, Severity::Critical);
        assert!(
            out[0]
                .cvss_vector
                .as_deref()
                .is_some_and(|v| v.starts_with("CVSS:4.0/"))
        );

        let legacy_string_score = r#"{
            "ghsa_id": "GHSA-7777-8888-9999",
            "summary": "String CVSS score",
            "cvss": {"score": "6.5", "vector_string": "CVSS:3.1/AV:N/AC:L/PR:L/UI:N/S:U/C:H/I:N/A:N"}
        }"#;
        let parsed = parse_ghsa_advisories(legacy_string_score).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].cvss_score, Some(6.5));
        assert_eq!(parsed[0].severity, Severity::Medium);
    }
}

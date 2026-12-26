#![forbid(unsafe_code)]
//! Zero-key vulnerability feed parsers and passive clients.
//!
//! Supported upstream sources (all HTTP calls routed through `bs_core::Fetcher`):
//! - **NVD API 2.0** (`services.nvd.nist.gov`, optional `NVD_API_KEY` env var)
//! - **CISA KEV** (`cisa.gov` JSON catalog + `cisagov/kev-data` GitHub mirror)
//! - **FIRST EPSS** (`api.first.org/data/v1/epss?cve=...`)
//! - **OSV.dev** (`api.osv.dev/v1/vulns/{id}`)
//! - **GHSA** (`api.github.com/advisories`)

use std::collections::HashMap;

use bs_core::{FetchRequest, Fetcher};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::Value;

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
            let metric_node = metrics
                .get("cvssMetricV31")
                .or_else(|| metrics.get("cvssMetricV30"))
                .or_else(|| metrics.get("cvssMetricV40"))
                .or_else(|| metrics.get("cvssMetricV2"))
                .and_then(Value::as_array)
                .and_then(|arr| arr.first());
            if let Some(data) = metric_node.and_then(|m| m.get("cvssData")) {
                if let Some(score) = data.get("baseScore").and_then(Value::as_f64) {
                    let s = score as f32;
                    report.cvss_score = Some(s);
                    report.severity = Severity::from_cvss_score(s);
                }
                report.cvss_vector = data
                    .get("vectorString")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                if let Some(sev) = data.get("baseSeverity").and_then(Value::as_str) {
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
            if let Some(score) = cvss.get("score").and_then(Value::as_f64) {
                report.cvss_score = Some(score as f32);
            }
            report.cvss_vector = cvss
                .get("vector_string")
                .and_then(Value::as_str)
                .map(ToString::to_string);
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
}

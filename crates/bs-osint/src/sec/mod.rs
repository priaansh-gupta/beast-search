#![forbid(unsafe_code)]
//! Passive, zero-key cybersecurity and vulnerability intelligence suite.
//!
//! Strictly defensive and read-only: no active scanning, no fuzzing, no exploit
//! generation or PoC execution. All outbound HTTP calls route through
//! `bs_core::Fetcher`.

pub mod mitre;
pub mod vuln;
// Wave C integrator enables these sibling modules:
// pub mod site_check;
// pub mod rules;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

/// Upstream vulnerability or advisory feed identifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VulnSource {
    /// NIST National Vulnerability Database (API 2.0).
    Nvd,
    /// CISA Known Exploited Vulnerabilities catalog.
    CisaKev,
    /// FIRST Exploit Prediction Scoring System.
    Epss,
    /// Open Source Vulnerabilities (`osv.dev`).
    Osv,
    /// GitHub Security Advisories (`/advisories`).
    Ghsa,
    /// MITRE ATT&CK / D3FEND / ATLAS reference.
    Mitre,
    /// Any other advisory source label.
    Other(String),
}

impl VulnSource {
    /// Canonical lowercase label for serialization and display.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Nvd => "nvd",
            Self::CisaKev => "cisa_kev",
            Self::Epss => "epss",
            Self::Osv => "osv",
            Self::Ghsa => "ghsa",
            Self::Mitre => "mitre",
            Self::Other(s) => s.as_str(),
        }
    }
}

impl fmt::Display for VulnSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Normalized severity level ordered from least to most severe.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Severity not yet assessed or unavailable.
    #[default]
    Unknown,
    /// Informational finding or advisory note.
    Info,
    /// Low severity (CVSS 0.1–3.9).
    Low,
    /// Medium severity (CVSS 4.0–6.9).
    Medium,
    /// High severity (CVSS 7.0–8.9).
    High,
    /// Critical severity (CVSS 9.0–10.0).
    Critical,
}

impl Severity {
    /// Converts a CVSS base score (0.0–10.0) into a normalized [`Severity`].
    #[must_use]
    pub fn from_cvss_score(score: f32) -> Self {
        if score >= 9.0 {
            Self::Critical
        } else if score >= 7.0 {
            Self::High
        } else if score >= 4.0 {
            Self::Medium
        } else if score > 0.0 {
            Self::Low
        } else {
            Self::Info
        }
    }

    /// Parses a free-form severity label from upstream feeds.
    #[must_use]
    pub fn from_label(label: &str) -> Self {
        match label.trim().to_ascii_lowercase().as_str() {
            "critical" | "crit" => Self::Critical,
            "high" => Self::High,
            "medium" | "moderate" | "med" => Self::Medium,
            "low" => Self::Low,
            "info" | "informational" | "none" => Self::Info,
            _ => Self::Unknown,
        }
    }

    /// Canonical lowercase label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Info => "info",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// FIRST EPSS probability and percentile snapshot for a CVE.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpssScore {
    /// Exploitation probability in `[0.0, 1.0]`.
    pub score: f64,
    /// Relative percentile rank in `[0.0, 1.0]`.
    pub percentile: f64,
    /// ISO date string reported by FIRST (e.g. `2026-12-01`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
}

/// CISA Known Exploited Vulnerabilities (KEV) metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KevInfo {
    /// Date added to the KEV catalog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_added: Option<String>,
    /// Remediation due date for federal agencies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
    /// Known ransomware campaign usage (`Known` / `Unknown`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub known_ransomware_campaign_use: Option<String>,
    /// Required defensive remediation action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_action: Option<String>,
    /// Affected vendor or project name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor_project: Option<String>,
    /// Affected product name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
}

/// Unified, deduplicated vulnerability record across NVD, CISA KEV, EPSS, OSV, and GHSA.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VulnReport {
    /// Canonical identifier (e.g. `CVE-2024-12345`, `GHSA-...`, `RUSTSEC-...`).
    pub id: String,
    /// Alternate identifiers pointing to the same vulnerability.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// Short advisory title, if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Concise technical summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Normalized severity level.
    #[serde(default)]
    pub severity: Severity,
    /// Highest reported CVSS base score (0.0–10.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cvss_score: Option<f32>,
    /// CVSS vector string associated with `cvss_score`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cvss_vector: Option<String>,
    /// Associated CWE identifiers (e.g. `CWE-79`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cwe_ids: Vec<String>,
    /// EPSS exploitation probability score, if fetched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epss: Option<EpssScore>,
    /// CISA KEV entry metadata, if present in the KEV catalog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kev: Option<KevInfo>,
    /// Initial publication timestamp (ISO-8601 string).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    /// Last modification timestamp (ISO-8601 string).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
    /// External advisory and patch reference URLs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
    /// Affected package coordinates (e.g. `npm:lodash` or `crates.io:serde`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affected_packages: Vec<String>,
    /// Contributing feeds merged into this record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<VulnSource>,
    /// Cross-referenced MITRE ATT&CK / D3FEND / ATLAS IDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mitre_techniques: Vec<String>,
    /// High-level defensive remediation guidance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

impl VulnReport {
    /// Creates a minimal report with normalized uppercase ID.
    #[must_use]
    pub fn new(id: impl Into<String>, source: VulnSource) -> Self {
        Self {
            id: canonical_vuln_id(&id.into()),
            aliases: Vec::new(),
            title: None,
            summary: None,
            severity: Severity::Unknown,
            cvss_score: None,
            cvss_vector: None,
            cwe_ids: Vec::new(),
            epss: None,
            kev: None,
            published: None,
            modified: None,
            references: Vec::new(),
            affected_packages: Vec::new(),
            sources: vec![source],
            mitre_techniques: Vec::new(),
            remediation: None,
        }
    }

    /// Merges another report for the same vulnerability into `self`.
    pub fn merge_from(&mut self, other: Self) {
        let mut alias_set: BTreeSet<String> = self.aliases.iter().cloned().collect();
        if !other.id.eq_ignore_ascii_case(&self.id) {
            alias_set.insert(canonical_vuln_id(&other.id));
        }
        for a in other.aliases {
            let ca = canonical_vuln_id(&a);
            if !ca.eq_ignore_ascii_case(&self.id) {
                alias_set.insert(ca);
            }
        }
        self.aliases = alias_set.into_iter().collect();

        if self.title.is_none() {
            self.title = other.title;
        }
        if self.summary.is_none()
            || self.summary.as_deref().unwrap_or("").len()
                < other.summary.as_deref().unwrap_or("").len()
        {
            if other.summary.is_some() {
                self.summary = other.summary;
            }
        }
        if other.severity > self.severity {
            self.severity = other.severity;
        }
        if let Some(score) = other.cvss_score
            && self.cvss_score.is_none_or(|cur| score > cur)
        {
            self.cvss_score = Some(score);
            if other.cvss_vector.is_some() {
                self.cvss_vector = other.cvss_vector;
            }
        } else if self.cvss_vector.is_none() {
            self.cvss_vector = other.cvss_vector;
        }

        merge_unique(&mut self.cwe_ids, other.cwe_ids);
        if self.epss.is_none() {
            self.epss = other.epss;
        }
        if self.kev.is_none() {
            self.kev = other.kev;
        }
        if self.published.is_none() {
            self.published = other.published;
        }
        if self.modified.is_none() {
            self.modified = other.modified;
        }
        merge_unique(&mut self.references, other.references);
        merge_unique(&mut self.affected_packages, other.affected_packages);
        merge_unique(&mut self.mitre_techniques, other.mitre_techniques);
        if self.remediation.is_none() {
            self.remediation = other.remediation;
        }

        let mut source_set: BTreeSet<VulnSource> = self.sources.iter().cloned().collect();
        source_set.extend(other.sources);
        self.sources = source_set.into_iter().collect();
    }
}

/// Normalizes a vulnerability identifier to trimmed uppercase.
#[must_use]
pub fn canonical_vuln_id(raw: &str) -> String {
    raw.trim().to_ascii_uppercase()
}

fn merge_unique(target: &mut Vec<String>, incoming: Vec<String>) {
    let mut set: BTreeSet<String> = target.iter().cloned().collect();
    for item in incoming {
        let trimmed = item.trim();
        if !trimmed.is_empty() {
            set.insert(trimmed.to_string());
        }
    }
    *target = set.into_iter().collect();
}

/// Deduplicates and merges vulnerability reports sharing a canonical ID or alias.
///
/// Prefers `CVE-*` identifiers as the canonical key when merging records.
#[must_use]
pub fn deduplicate_reports(reports: Vec<VulnReport>) -> Vec<VulnReport> {
    let mut merged: BTreeMap<String, VulnReport> = BTreeMap::new();
    let mut alias_to_key: BTreeMap<String, String> = BTreeMap::new();

    for report in reports {
        let id = canonical_vuln_id(&report.id);
        let candidate_key = if let Some(existing) = alias_to_key.get(&id) {
            existing.clone()
        } else if let Some(existing) = report
            .aliases
            .iter()
            .find_map(|a| alias_to_key.get(&canonical_vuln_id(a)))
        {
            existing.clone()
        } else {
            id.clone()
        };

        if let Some(entry) = merged.get_mut(&candidate_key) {
            entry.merge_from(report);
            alias_to_key.insert(id, candidate_key.clone());
            for a in entry.aliases.clone() {
                alias_to_key.insert(canonical_vuln_id(&a), candidate_key.clone());
            }
        } else {
            let mut key = id.clone();
            if !key.starts_with("CVE-")
                && let Some(cve_alias) = report
                    .aliases
                    .iter()
                    .map(|a| canonical_vuln_id(a))
                    .find(|a| a.starts_with("CVE-"))
            {
                key = cve_alias;
            }
            alias_to_key.insert(id, key.clone());
            for a in &report.aliases {
                alias_to_key.insert(canonical_vuln_id(a), key.clone());
            }
            let mut normalized = report;
            if normalized.id != key {
                normalized.aliases.push(normalized.id.clone());
                normalized.id = key.clone();
                normalized.aliases.retain(|a| canonical_vuln_id(a) != key);
            }
            merged.insert(key, normalized);
        }
    }

    let mut out: Vec<VulnReport> = merged.into_values().collect();
    out.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| {
                b.cvss_score
                    .unwrap_or(-1.0)
                    .total_cmp(&a.cvss_score.unwrap_or(-1.0))
            })
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_normalization_from_cvss_and_labels() {
        assert_eq!(Severity::from_cvss_score(9.8), Severity::Critical);
        assert_eq!(Severity::from_cvss_score(7.5), Severity::High);
        assert_eq!(Severity::from_cvss_score(5.3), Severity::Medium);
        assert_eq!(Severity::from_cvss_score(2.1), Severity::Low);
        assert_eq!(Severity::from_cvss_score(0.0), Severity::Info);

        assert_eq!(Severity::from_label("MODERATE"), Severity::Medium);
        assert_eq!(Severity::from_label("critical"), Severity::Critical);
        assert_eq!(Severity::from_label("unknown-label"), Severity::Unknown);
        assert!(Severity::Critical > Severity::High);
    }

    #[test]
    fn deduplicate_merges_by_cve_alias() {
        let mut nvd = VulnReport::new("CVE-2024-1234", VulnSource::Nvd);
        nvd.severity = Severity::High;
        nvd.cvss_score = Some(7.5);
        nvd.cwe_ids = vec!["CWE-79".to_string()];

        let mut ghsa = VulnReport::new("GHSA-abcd-efgh-ijkl", VulnSource::Ghsa);
        ghsa.aliases = vec!["CVE-2024-1234".to_string()];
        ghsa.severity = Severity::Critical;
        ghsa.cvss_score = Some(9.1);
        ghsa.references = vec!["https://example.com/advisory".to_string()];

        let out = deduplicate_reports(vec![nvd, ghsa]);
        assert_eq!(out.len(), 1);
        let r = &out[0];
        assert_eq!(r.id, "CVE-2024-1234");
        assert_eq!(r.severity, Severity::Critical);
        assert_eq!(r.cvss_score, Some(9.1));
        assert!(r.aliases.contains(&"GHSA-ABCD-EFGH-IJKL".to_string()));
        assert!(r.cwe_ids.contains(&"CWE-79".to_string()));
        assert!(r.sources.contains(&VulnSource::Nvd));
        assert!(r.sources.contains(&VulnSource::Ghsa));
    }
}

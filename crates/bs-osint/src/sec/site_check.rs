// SPDX-License-Identifier: AGPL-3.0-only
//! Passive site security posture checks (`bs hunter --site <domain>` style).
//!
//! Inspired by passive security posture:
//! - HTTP security header grading (`HSTS`, `CSP`, `X-Frame-Options`,
//!   `Referrer-Policy`, `Permissions-Policy`, `X-Content-Type-Options`)
//! - TLS certificate summary parsing and hygiene checks
//! - DNS posture structures and DoH response parsing (`DNSSEC`, `SPF`, `DMARC`, `MX`, `TXT`)
//! - Advisory grouping (`issues` / `warnings` / `info` / `passed`)
//! - URLHaus and PhishTank passive blocklist helpers
//!
//! Strictly passive, read-only, zero-exploitation, zero active port scanning.

use std::collections::BTreeMap;

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};

/// Public Cloudflare DoH JSON endpoint.
pub const CLOUDFLARE_DOH_URL: &str = "https://cloudflare-dns.com/dns-query";

/// Public URLHaus v1 API base URL.
pub const URLHAUS_API_BASE_URL: &str = "https://urlhaus-api.abuse.ch/v1";

/// Public PhishTank lookup endpoint.
pub const PHISHTANK_API_URL: &str = "https://checkurl.phishtank.com/checkurl/";

/// Severity bucket for grouped site-check advisories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvisoryLevel {
    /// Confirmed misconfiguration, expiration, or blocklist hit.
    Issues,
    /// Weak or incomplete hardening worth addressing.
    Warnings,
    /// Informational posture note.
    Info,
    /// Check passed with recommended configuration.
    Passed,
}

/// Single passive security advisory item enriched with CWE and ATT&CK metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdvisoryItem {
    /// Stable rule identifier (e.g. `header.hsts.missing`).
    pub id: String,
    /// Human-readable summary title.
    pub title: String,
    /// Advisory severity bucket.
    pub level: AdvisoryLevel,
    /// Detailed explanation of the observed posture.
    pub detail: String,
    /// Optional CWE reference (e.g. `CWE-319`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwe: Option<String>,
    /// Optional MITRE ATT&CK technique ID (e.g. `T1557`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_id: Option<String>,
    /// Concrete defensive remediation guidance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

/// Grouped advisories matching the passive posture layout.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdvisoryGroup {
    /// Confirmed issues requiring remediation.
    pub issues: Vec<AdvisoryItem>,
    /// Weak or partial configurations.
    pub warnings: Vec<AdvisoryItem>,
    /// Informational observations.
    pub info: Vec<AdvisoryItem>,
    /// Passed security controls.
    pub passed: Vec<AdvisoryItem>,
}

impl AdvisoryGroup {
    /// Pushes an item into its corresponding severity bucket.
    pub fn push(&mut self, item: AdvisoryItem) {
        match item.level {
            AdvisoryLevel::Issues => self.issues.push(item),
            AdvisoryLevel::Warnings => self.warnings.push(item),
            AdvisoryLevel::Info => self.info.push(item),
            AdvisoryLevel::Passed => self.passed.push(item),
        }
    }

    /// Groups an iterator of advisory items by level.
    #[must_use]
    pub fn from_items(items: impl IntoIterator<Item = AdvisoryItem>) -> Self {
        let mut group = Self::default();
        for item in items {
            group.push(item);
        }
        group
    }

    /// Returns the total number of advisories across all buckets.
    #[must_use]
    pub fn total_count(&self) -> usize {
        self.issues.len() + self.warnings.len() + self.info.len() + self.passed.len()
    }
}

/// Letter grade for HTTP security headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HeaderGrade {
    /// 90-100 points.
    A,
    /// 75-89 points.
    B,
    /// 60-74 points.
    C,
    /// 40-59 points.
    D,
    /// 0-39 points.
    F,
}

impl HeaderGrade {
    /// Computes the letter grade from a numeric score and maximum score.
    #[must_use]
    pub fn from_score(score: u32, max_score: u32) -> Self {
        if max_score == 0 {
            return Self::F;
        }
        let pct = (score.saturating_mul(100)) / max_score;
        match pct {
            90..=100 => Self::A,
            75..=89 => Self::B,
            60..=74 => Self::C,
            40..=59 => Self::D,
            _ => Self::F,
        }
    }
}

/// Individual HTTP security header evaluation result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderFinding {
    /// Canonical lowercase header name.
    pub header: String,
    /// Raw value if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Advisory classification for this header.
    pub level: AdvisoryLevel,
    /// Points awarded for this header.
    pub score: u32,
    /// Maximum possible points for this header.
    pub max_score: u32,
    /// Explanation of the header evaluation.
    pub detail: String,
    /// Optional CWE identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwe: Option<String>,
    /// Optional MITRE ATT&CK technique ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_id: Option<String>,
    /// Concrete defensive remediation guidance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

/// Aggregated HTTP security header grading report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityHeadersReport {
    /// Overall letter grade.
    pub grade: HeaderGrade,
    /// Total points earned.
    pub score: u32,
    /// Maximum possible points.
    pub max_score: u32,
    /// Per-header findings.
    pub findings: Vec<HeaderFinding>,
    /// Headers present in the response.
    pub present_headers: Vec<String>,
    /// Security headers missing from the response.
    pub missing_headers: Vec<String>,
}

impl SecurityHeadersReport {
    /// Converts header findings into [`AdvisoryItem`] entries.
    #[must_use]
    pub fn to_advisories(&self) -> Vec<AdvisoryItem> {
        self.findings
            .iter()
            .map(|f| AdvisoryItem {
                id: format!("header.{}", f.header.replace('-', "_")),
                title: format!("HTTP Header: {}", f.header),
                level: f.level,
                detail: f.detail.clone(),
                cwe: f.cwe.clone(),
                attack_id: f.attack_id.clone(),
                remediation: f.remediation.clone(),
            })
            .collect()
    }
}

/// Evaluates HTTP response headers (case-insensitive) for security posture.
#[must_use]
pub fn evaluate_security_headers(headers: &BTreeMap<String, String>) -> SecurityHeadersReport {
    let lower: BTreeMap<String, String> = headers
        .iter()
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();

    let findings = vec![
        eval_hsts(lower.get("strict-transport-security")),
        eval_csp(lower.get("content-security-policy")),
        eval_x_frame_options(lower.get("x-frame-options")),
        eval_referrer_policy(lower.get("referrer-policy")),
        eval_permissions_policy(lower.get("permissions-policy")),
        eval_x_content_type_options(lower.get("x-content-type-options")),
    ];

    let mut present_headers = Vec::new();
    let mut missing_headers = Vec::new();
    let mut score = 0u32;
    let mut max_score = 0u32;

    for f in &findings {
        score = score.saturating_add(f.score);
        max_score = max_score.saturating_add(f.max_score);
        if f.value.is_some() {
            present_headers.push(f.header.clone());
        } else {
            missing_headers.push(f.header.clone());
        }
    }

    SecurityHeadersReport {
        grade: HeaderGrade::from_score(score, max_score),
        score,
        max_score,
        findings,
        present_headers,
        missing_headers,
    }
}

fn eval_hsts(value: Option<&String>) -> HeaderFinding {
    const MAX: u32 = 25;
    let Some(val) = value else {
        return HeaderFinding {
            header: "strict-transport-security".into(),
            value: None,
            level: AdvisoryLevel::Issues,
            score: 0,
            max_score: MAX,
            detail: "Missing Strict-Transport-Security header.".into(),
            cwe: Some("CWE-319".into()),
            attack_id: Some("T1557".into()),
            remediation: Some(
                "Add `Strict-Transport-Security: max-age=31536000; includeSubDomains; preload`."
                    .into(),
            ),
        };
    };

    let lower = val.to_ascii_lowercase();
    let max_age = parse_hsts_max_age(&lower).unwrap_or(0);
    let has_subdomains = lower.contains("includesubdomains");

    if max_age >= 31_536_000 && has_subdomains {
        HeaderFinding {
            header: "strict-transport-security".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Passed,
            score: MAX,
            max_score: MAX,
            detail: format!("Strong HSTS configured (max-age={max_age}, includeSubDomains)."),
            cwe: None,
            attack_id: None,
            remediation: None,
        }
    } else {
        let score = if max_age >= 15_552_000 { 15 } else { 10 };
        HeaderFinding {
            header: "strict-transport-security".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Warnings,
            score,
            max_score: MAX,
            detail: format!(
                "Weak HSTS policy (max-age={max_age}, includeSubDomains={has_subdomains})."
            ),
            cwe: Some("CWE-319".into()),
            attack_id: Some("T1557".into()),
            remediation: Some(
                "Set `max-age=31536000` or higher and add `includeSubDomains`.".into(),
            ),
        }
    }
}

fn parse_hsts_max_age(lower_value: &str) -> Option<u64> {
    for part in lower_value.split(';') {
        let trimmed = part.trim();
        if let Some(rest) = trimmed.strip_prefix("max-age=") {
            return rest.trim().parse::<u64>().ok();
        }
    }
    None
}

fn eval_csp(value: Option<&String>) -> HeaderFinding {
    const MAX: u32 = 25;
    let Some(val) = value else {
        return HeaderFinding {
            header: "content-security-policy".into(),
            value: None,
            level: AdvisoryLevel::Issues,
            score: 0,
            max_score: MAX,
            detail: "Missing Content-Security-Policy header.".into(),
            cwe: Some("CWE-79".into()),
            attack_id: Some("T1189".into()),
            remediation: Some(
                "Define a strict Content-Security-Policy restricting script-src and default-src."
                    .into(),
            ),
        };
    };

    let lower = val.to_ascii_lowercase();
    let mut weaknesses = Vec::new();
    if lower.contains("'unsafe-inline'") {
        weaknesses.push("'unsafe-inline'");
    }
    if lower.contains("'unsafe-eval'") {
        weaknesses.push("'unsafe-eval'");
    }
    if lower.contains("default-src *") || lower.contains("script-src *") {
        weaknesses.push("wildcard source '*'");
    }

    if weaknesses.is_empty() {
        HeaderFinding {
            header: "content-security-policy".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Passed,
            score: MAX,
            max_score: MAX,
            detail: "Content-Security-Policy is present without unsafe directives.".into(),
            cwe: None,
            attack_id: None,
            remediation: None,
        }
    } else {
        HeaderFinding {
            header: "content-security-policy".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Warnings,
            score: 12,
            max_score: MAX,
            detail: format!("CSP contains weak directives: {}.", weaknesses.join(", ")),
            cwe: Some("CWE-79".into()),
            attack_id: Some("T1189".into()),
            remediation: Some(
                "Remove `'unsafe-inline'`, `'unsafe-eval'`, and wildcards; use nonces or hashes."
                    .into(),
            ),
        }
    }
}

fn eval_x_frame_options(value: Option<&String>) -> HeaderFinding {
    const MAX: u32 = 15;
    let Some(val) = value else {
        return HeaderFinding {
            header: "x-frame-options".into(),
            value: None,
            level: AdvisoryLevel::Warnings,
            score: 0,
            max_score: MAX,
            detail: "Missing X-Frame-Options header (clickjacking protection).".into(),
            cwe: Some("CWE-1021".into()),
            attack_id: Some("T1185".into()),
            remediation: Some(
                "Set `X-Frame-Options: DENY` or `SAMEORIGIN` (and CSP `frame-ancestors`).".into(),
            ),
        };
    };

    let upper = val.to_ascii_uppercase();
    if upper == "DENY" || upper == "SAMEORIGIN" {
        HeaderFinding {
            header: "x-frame-options".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Passed,
            score: MAX,
            max_score: MAX,
            detail: format!("X-Frame-Options set to {upper}."),
            cwe: None,
            attack_id: None,
            remediation: None,
        }
    } else {
        HeaderFinding {
            header: "x-frame-options".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Warnings,
            score: 5,
            max_score: MAX,
            detail: format!("Unexpected X-Frame-Options value: {val}."),
            cwe: Some("CWE-1021".into()),
            attack_id: Some("T1185".into()),
            remediation: Some("Use `DENY` or `SAMEORIGIN`.".into()),
        }
    }
}

fn eval_referrer_policy(value: Option<&String>) -> HeaderFinding {
    const MAX: u32 = 15;
    let Some(val) = value else {
        return HeaderFinding {
            header: "referrer-policy".into(),
            value: None,
            level: AdvisoryLevel::Warnings,
            score: 0,
            max_score: MAX,
            detail: "Missing Referrer-Policy header.".into(),
            cwe: Some("CWE-200".into()),
            attack_id: Some("T1592".into()),
            remediation: Some(
                "Set `Referrer-Policy: strict-origin-when-cross-origin` or `no-referrer`.".into(),
            ),
        };
    };

    let lower = val.to_ascii_lowercase();
    let strict = matches!(
        lower.as_str(),
        "no-referrer"
            | "same-origin"
            | "strict-origin"
            | "strict-origin-when-cross-origin"
            | "no-referrer-when-downgrade"
    );
    if strict {
        HeaderFinding {
            header: "referrer-policy".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Passed,
            score: MAX,
            max_score: MAX,
            detail: format!("Referrer-Policy set to {lower}."),
            cwe: None,
            attack_id: None,
            remediation: None,
        }
    } else {
        HeaderFinding {
            header: "referrer-policy".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Warnings,
            score: 5,
            max_score: MAX,
            detail: format!("Permissive Referrer-Policy value: {val}."),
            cwe: Some("CWE-200".into()),
            attack_id: Some("T1592".into()),
            remediation: Some("Use `strict-origin-when-cross-origin` or `no-referrer`.".into()),
        }
    }
}

fn eval_permissions_policy(value: Option<&String>) -> HeaderFinding {
    const MAX: u32 = 10;
    let Some(val) = value else {
        return HeaderFinding {
            header: "permissions-policy".into(),
            value: None,
            level: AdvisoryLevel::Info,
            score: 0,
            max_score: MAX,
            detail: "Missing Permissions-Policy header.".into(),
            cwe: None,
            attack_id: None,
            remediation: Some(
                "Set `Permissions-Policy` to disable unused browser features (camera, mic, geolocation)."
                    .into(),
            ),
        };
    };

    HeaderFinding {
        header: "permissions-policy".into(),
        value: Some(val.clone()),
        level: AdvisoryLevel::Passed,
        score: MAX,
        max_score: MAX,
        detail: "Permissions-Policy header is configured.".into(),
        cwe: None,
        attack_id: None,
        remediation: None,
    }
}

fn eval_x_content_type_options(value: Option<&String>) -> HeaderFinding {
    const MAX: u32 = 10;
    let Some(val) = value else {
        return HeaderFinding {
            header: "x-content-type-options".into(),
            value: None,
            level: AdvisoryLevel::Warnings,
            score: 0,
            max_score: MAX,
            detail: "Missing X-Content-Type-Options header.".into(),
            cwe: Some("CWE-16".into()),
            attack_id: Some("T1189".into()),
            remediation: Some("Set `X-Content-Type-Options: nosniff`.".into()),
        };
    };

    if val.eq_ignore_ascii_case("nosniff") {
        HeaderFinding {
            header: "x-content-type-options".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Passed,
            score: MAX,
            max_score: MAX,
            detail: "X-Content-Type-Options is set to nosniff.".into(),
            cwe: None,
            attack_id: None,
            remediation: None,
        }
    } else {
        HeaderFinding {
            header: "x-content-type-options".into(),
            value: Some(val.clone()),
            level: AdvisoryLevel::Warnings,
            score: 3,
            max_score: MAX,
            detail: format!("Unexpected X-Content-Type-Options value: {val}."),
            cwe: Some("CWE-16".into()),
            attack_id: Some("T1189".into()),
            remediation: Some("Set `X-Content-Type-Options: nosniff`.".into()),
        }
    }
}

/// Passive TLS certificate summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TlsCertSummary {
    /// Subject common name or DN.
    pub subject: String,
    /// Issuing CA common name or DN.
    pub issuer: String,
    /// Validity start timestamp (ISO-8601 / RFC 3339).
    pub valid_from: String,
    /// Validity end timestamp (ISO-8601 / RFC 3339).
    pub valid_until: String,
    /// Remaining days until expiration (negative if expired).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days_until_expiry: Option<i64>,
    /// Subject Alternative Names (SANs).
    #[serde(default)]
    pub sans: Vec<String>,
    /// Serial number string if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial_number: Option<String>,
    /// Signature algorithm name if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_algorithm: Option<String>,
    /// Whether the certificate is self-signed.
    #[serde(default)]
    pub is_self_signed: bool,
    /// Whether the certificate is already expired.
    #[serde(default)]
    pub is_expired: bool,
}

/// Parses a JSON-serialized [`TlsCertSummary`].
pub fn parse_tls_cert_json(raw: &str) -> Result<TlsCertSummary, serde_json::Error> {
    serde_json::from_str(raw)
}

/// Evaluates a [`TlsCertSummary`] into passive advisory items.
#[must_use]
pub fn evaluate_tls_cert(cert: &TlsCertSummary) -> Vec<AdvisoryItem> {
    let mut items = Vec::new();

    if cert.is_expired || cert.days_until_expiry.is_some_and(|d| d < 0) {
        items.push(AdvisoryItem {
            id: "tls.cert.expired".into(),
            title: "TLS certificate expired".into(),
            level: AdvisoryLevel::Issues,
            detail: format!(
                "Certificate for {} expired on {}.",
                cert.subject, cert.valid_until
            ),
            cwe: Some("CWE-295".into()),
            attack_id: Some("T1557".into()),
            remediation: Some("Renew and deploy a valid TLS certificate immediately.".into()),
        });
    } else if let Some(days) = cert.days_until_expiry {
        if days <= 14 {
            items.push(AdvisoryItem {
                id: "tls.cert.expiring_soon".into(),
                title: "TLS certificate expiring soon".into(),
                level: AdvisoryLevel::Warnings,
                detail: format!("Certificate expires in {days} days ({}).", cert.valid_until),
                cwe: Some("CWE-295".into()),
                attack_id: None,
                remediation: Some("Rotate the certificate and verify auto-renewal.".into()),
            });
        } else {
            items.push(AdvisoryItem {
                id: "tls.cert.valid".into(),
                title: "TLS certificate valid".into(),
                level: AdvisoryLevel::Passed,
                detail: format!("Issued by {}, expires in {days} days.", cert.issuer),
                cwe: None,
                attack_id: None,
                remediation: None,
            });
        }
    }

    if cert.is_self_signed {
        items.push(AdvisoryItem {
            id: "tls.cert.self_signed".into(),
            title: "Self-signed TLS certificate".into(),
            level: AdvisoryLevel::Warnings,
            detail: format!("Subject {} matches issuer {}.", cert.subject, cert.issuer),
            cwe: Some("CWE-295".into()),
            attack_id: Some("T1557".into()),
            remediation: Some("Replace with a certificate issued by a trusted CA.".into()),
        });
    }

    items
}

/// DNS-over-HTTPS answer record (RFC 8484 JSON format).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DohAnswer {
    /// Record name.
    pub name: String,
    /// Numeric DNS record type (e.g. 15 = MX, 16 = TXT).
    #[serde(rename = "type")]
    pub record_type: u16,
    /// TTL in seconds.
    #[serde(default, rename = "TTL")]
    pub ttl: u64,
    /// Record data payload.
    pub data: String,
}

/// DNS-over-HTTPS JSON response envelope.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DohResponse {
    /// DNS RCODE (`0` = NOERROR).
    #[serde(default, rename = "Status")]
    pub status: u32,
    /// Authenticated Data (DNSSEC validated) flag.
    #[serde(default, rename = "AD")]
    pub ad: bool,
    /// Answer records.
    #[serde(default, rename = "Answer")]
    pub answer: Vec<DohAnswer>,
}

/// Returns `true` if `host` is a valid public IP literal or domain name with a valid TLD.
///
/// Rejects bare hostnames without a dot/TLD (e.g. `localhost`, `intranet`), reserved local
/// TLDs (`.local`, `.internal`, `.localhost`, `.invalid`), and non-public IP literals.
#[must_use]
pub fn is_valid_site_host(host: &str) -> bool {
    let trimmed = host.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return false;
    }

    if let Some(ip) = bs_core::ssrf::parse_ip_str(trimmed) {
        return bs_core::ssrf::is_public_ip(ip);
    }

    if trimmed.contains(['/', '\\', '?', '#', '@', ':']) {
        return false;
    }

    let normalized = trimmed.trim_end_matches('.').to_ascii_lowercase();
    let labels: Vec<&str> = normalized.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return false;
        }
    }

    let Some(tld) = labels.last() else {
        return false;
    };
    if matches!(*tld, "local" | "localhost" | "internal" | "invalid") {
        return false;
    }
    tld.len() >= 2
        && (tld.bytes().all(|b| b.is_ascii_alphabetic())
            || (tld.starts_with("xn--") && tld.len() > 4))
}

/// Returns `true` only when a DoH response represents a successful (`NOERROR`)
/// DNSSEC-validated (`AD=true`) lookup with at least one answer record.
///
/// Prevents false-positive `dnssec_enabled: true` results on `NXDOMAIN`/`SERVFAIL`
/// responses where resolvers set `AD=true` for signed negative proofs.
#[must_use]
pub fn is_dnssec_validated(resp: &DohResponse) -> bool {
    resp.status == 0 && resp.ad && !resp.answer.is_empty()
}

/// Builds a passive Cloudflare DoH JSON query URL.
#[must_use]
pub fn build_doh_url(domain: &str, record_type: &str) -> String {
    let encoded_name = utf8_percent_encode(domain.trim(), NON_ALPHANUMERIC);
    let encoded_type = utf8_percent_encode(record_type.trim(), NON_ALPHANUMERIC);
    format!("{CLOUDFLARE_DOH_URL}?name={encoded_name}&type={encoded_type}")
}

/// Canonicalizes an audited `http`/`https` URL and removes common tracking
/// query parameters (`utm_*`, `fbclid`, `gclid`, etc.) via [`bs_core::url_norm`].
#[must_use]
pub fn clean_audited_url(raw: &str) -> Option<String> {
    bs_core::url_norm::normalize_url_strip_tracking(raw)
}

/// Cleans an audited `http`/`https` URL with length bounding and additional
/// caller-supplied tracking parameter rules (supports trailing `*` prefixes),
/// reusing [`bs_core::url_norm`].
#[must_use]
pub fn clean_audited_url_with_rules(raw: &str, extra_tracking_keys: &[&str]) -> Option<String> {
    let bounded = bs_core::url_norm::strip_tracking_params_bounded(raw, extra_tracking_keys);
    bs_core::url_norm::normalize_url_strip_tracking(&bounded)
}

/// Extracts exact literal/prefix tracking query parameter names from a runtime-fetched
/// `ClearURLs`-compatible JSON ruleset (`{"providers": {"<name>": {"rules": [...]}}}`).
///
/// Only simple alphanumeric/underscore/hyphen keys (optionally ending in `.*` or `*`)
/// are returned; complex regex patterns are skipped so the linear-time URL cleaner in
/// `bs_core::url_norm` never executes untrusted regular expressions. No `LGPL-3.0`
/// ruleset data is bundled in the binary.
pub fn extract_tracking_keys_from_clearurls_json(
    raw_json: &str,
) -> Result<Vec<String>, serde_json::Error> {
    let root: serde_json::Value = serde_json::from_str(raw_json)?;
    let mut keys = std::collections::BTreeSet::new();
    if let Some(providers) = root.get("providers").and_then(serde_json::Value::as_object) {
        for provider in providers.values() {
            if let Some(rules) = provider.get("rules").and_then(serde_json::Value::as_array) {
                for rule in rules {
                    let Some(raw) = rule.as_str() else {
                        continue;
                    };
                    let trimmed = raw.trim();
                    let normalized = if let Some(prefix) = trimmed.strip_suffix(".*") {
                        format!("{prefix}*")
                    } else {
                        trimmed.to_owned()
                    };
                    let body = normalized.strip_suffix('*').unwrap_or(&normalized);
                    if !body.is_empty()
                        && body
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                    {
                        keys.insert(normalized.to_ascii_lowercase());
                    }
                }
            }
        }
    }
    Ok(keys.into_iter().collect())
}

/// Parses a Cloudflare / Google DoH JSON response.
pub fn parse_doh_response(raw: &str) -> Result<DohResponse, serde_json::Error> {
    serde_json::from_str(raw)
}

/// Consolidated DNS email/security posture for a domain.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsPosture {
    /// Whether DNSSEC validation (`AD` flag) succeeded.
    pub dnssec_enabled: bool,
    /// Observed SPF TXT records.
    #[serde(default)]
    pub spf_records: Vec<String>,
    /// Observed DMARC TXT records (`_dmarc.<domain>`).
    #[serde(default)]
    pub dmarc_records: Vec<String>,
    /// Observed MX records.
    #[serde(default)]
    pub mx_records: Vec<String>,
    /// Observed raw TXT records.
    #[serde(default)]
    pub txt_records: Vec<String>,
    /// Whether at least one valid `v=spf1` record exists.
    pub has_valid_spf: bool,
    /// Whether at least one valid `v=DMARC1` record exists.
    pub has_valid_dmarc: bool,
    /// Parsed DMARC policy (`none`, `quarantine`, `reject`) if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dmarc_policy: Option<String>,
}

impl DnsPosture {
    /// Builds a [`DnsPosture`] summary from DoH responses.
    #[must_use]
    pub fn from_doh_records(
        dnssec_enabled: bool,
        mx_records: Vec<String>,
        txt_records: Vec<String>,
        dmarc_records: Vec<String>,
    ) -> Self {
        let has_any_records =
            !mx_records.is_empty() || !txt_records.is_empty() || !dmarc_records.is_empty();
        let spf_records: Vec<String> = txt_records
            .iter()
            .filter(|r| r.to_ascii_lowercase().contains("v=spf1"))
            .cloned()
            .collect();
        let valid_dmarc: Vec<String> = dmarc_records
            .into_iter()
            .filter(|r| r.to_ascii_lowercase().contains("v=dmarc1"))
            .collect();
        let dmarc_policy = valid_dmarc.first().and_then(|r| extract_dmarc_policy(r));

        Self {
            dnssec_enabled: dnssec_enabled && has_any_records,
            has_valid_spf: !spf_records.is_empty(),
            has_valid_dmarc: !valid_dmarc.is_empty(),
            spf_records,
            dmarc_records: valid_dmarc,
            mx_records,
            txt_records,
            dmarc_policy,
        }
    }
}

fn extract_dmarc_policy(record: &str) -> Option<String> {
    let cleaned = record.trim().trim_matches('"');
    for part in cleaned.split(';') {
        let trimmed = part.trim();
        if let Some(val) = trimmed
            .strip_prefix("p=")
            .or_else(|| trimmed.strip_prefix("P="))
        {
            return Some(val.trim().to_ascii_lowercase());
        }
    }
    None
}

/// Evaluates DNS posture into passive advisory items.
#[must_use]
pub fn evaluate_dns_posture(dns: &DnsPosture) -> Vec<AdvisoryItem> {
    let mut items = Vec::new();

    if dns.dnssec_enabled {
        items.push(AdvisoryItem {
            id: "dns.dnssec.enabled".into(),
            title: "DNSSEC enabled".into(),
            level: AdvisoryLevel::Passed,
            detail: "DNSSEC authenticated data (AD) bit is set.".into(),
            cwe: None,
            attack_id: None,
            remediation: None,
        });
    } else {
        items.push(AdvisoryItem {
            id: "dns.dnssec.disabled".into(),
            title: "DNSSEC not validated".into(),
            level: AdvisoryLevel::Warnings,
            detail: "DNS responses did not include DNSSEC validation (AD=false).".into(),
            cwe: Some("CWE-350".into()),
            attack_id: Some("T1557".into()),
            remediation: Some("Enable DNSSEC signing at your DNS provider and registrar.".into()),
        });
    }

    if dns.has_valid_spf {
        items.push(AdvisoryItem {
            id: "dns.spf.present".into(),
            title: "SPF record present".into(),
            level: AdvisoryLevel::Passed,
            detail: format!("Found {} SPF record(s).", dns.spf_records.len()),
            cwe: None,
            attack_id: None,
            remediation: None,
        });
    } else {
        items.push(AdvisoryItem {
            id: "dns.spf.missing".into(),
            title: "Missing SPF record".into(),
            level: AdvisoryLevel::Warnings,
            detail: "No `v=spf1` TXT record found.".into(),
            cwe: Some("CWE-290".into()),
            attack_id: Some("T1566.002".into()),
            remediation: Some(
                "Publish a TXT SPF record (e.g. `v=spf1 -all` if the domain sends no email)."
                    .into(),
            ),
        });
    }

    match (dns.has_valid_dmarc, dns.dmarc_policy.as_deref()) {
        (true, Some("reject" | "quarantine")) => items.push(AdvisoryItem {
            id: "dns.dmarc.enforced".into(),
            title: "DMARC enforced".into(),
            level: AdvisoryLevel::Passed,
            detail: format!(
                "DMARC policy is set to `{}`.",
                dns.dmarc_policy.as_deref().unwrap_or("")
            ),
            cwe: None,
            attack_id: None,
            remediation: None,
        }),
        (true, Some(policy)) => items.push(AdvisoryItem {
            id: "dns.dmarc.monitoring".into(),
            title: "DMARC not enforcing".into(),
            level: AdvisoryLevel::Warnings,
            detail: format!("DMARC policy is `{policy}` (monitor-only)."),
            cwe: Some("CWE-290".into()),
            attack_id: Some("T1566.002".into()),
            remediation: Some(
                "Upgrade `_dmarc` policy from `none` to `quarantine` or `reject`.".into(),
            ),
        }),
        _ => items.push(AdvisoryItem {
            id: "dns.dmarc.missing".into(),
            title: "Missing DMARC record".into(),
            level: AdvisoryLevel::Warnings,
            detail: "No valid `v=DMARC1` record found at `_dmarc`.".into(),
            cwe: Some("CWE-290".into()),
            attack_id: Some("T1566.002".into()),
            remediation: Some("Publish `_dmarc` TXT record `v=DMARC1; p=reject;`.".into()),
        }),
    }

    items
}

/// Passive blocklist lookup verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlocklistStatus {
    /// Target is not listed.
    Clean,
    /// Target appears on the blocklist.
    Listed,
    /// Lookup returned no definitive verdict.
    Unknown,
}

/// Single blocklist check result (URLHaus, PhishTank).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlocklistCheck {
    /// Feed name (e.g. `urlhaus`, `phishtank`).
    pub source: String,
    /// Queried domain or URL.
    pub target: String,
    /// Lookup status verdict.
    pub status: BlocklistStatus,
    /// Optional reference URL to the feed entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_url: Option<String>,
    /// Optional human-readable details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

/// Builds the passive URLHaus host lookup endpoint URL.
#[must_use]
pub fn urlhaus_lookup_url() -> String {
    format!("{URLHAUS_API_BASE_URL}/host/")
}

/// Builds the passive PhishTank lookup URL.
#[must_use]
pub fn phishtank_check_url() -> String {
    PHISHTANK_API_URL.to_string()
}

/// Parses a URLHaus `/v1/host/` JSON response into a [`BlocklistCheck`].
#[must_use]
pub fn parse_urlhaus_response(target: &str, raw: &str) -> BlocklistCheck {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(raw) else {
        return BlocklistCheck {
            source: "urlhaus".into(),
            target: target.to_string(),
            status: BlocklistStatus::Unknown,
            reference_url: None,
            details: Some("Invalid JSON response from URLHaus".into()),
        };
    };

    let query_status = json
        .get("query_status")
        .and_then(|v| v.as_str())
        .unwrap_or_default();

    match query_status {
        "ok" => {
            let count = json
                .get("url_count")
                .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
                .unwrap_or(0);
            let ref_url = json
                .get("urlhaus_reference")
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned);
            BlocklistCheck {
                source: "urlhaus".into(),
                target: target.to_string(),
                status: if count > 0 {
                    BlocklistStatus::Listed
                } else {
                    BlocklistStatus::Clean
                },
                reference_url: ref_url,
                details: Some(format!("url_count={count}")),
            }
        }
        "no_results" => BlocklistCheck {
            source: "urlhaus".into(),
            target: target.to_string(),
            status: BlocklistStatus::Clean,
            reference_url: None,
            details: Some("No matching host entries".into()),
        },
        other => BlocklistCheck {
            source: "urlhaus".into(),
            target: target.to_string(),
            status: BlocklistStatus::Unknown,
            reference_url: None,
            details: Some(format!("query_status={other}")),
        },
    }
}

/// Parses a PhishTank JSON response into a [`BlocklistCheck`].
#[must_use]
pub fn parse_phishtank_response(target: &str, raw: &str) -> BlocklistCheck {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(raw) else {
        return BlocklistCheck {
            source: "phishtank".into(),
            target: target.to_string(),
            status: BlocklistStatus::Unknown,
            reference_url: None,
            details: Some("Invalid JSON response from PhishTank".into()),
        };
    };

    let Some(results) = json.get("results") else {
        return BlocklistCheck {
            source: "phishtank".into(),
            target: target.to_string(),
            status: BlocklistStatus::Unknown,
            reference_url: None,
            details: Some("Missing results field".into()),
        };
    };

    let in_db = results
        .get("in_database")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let valid = results
        .get("valid")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let detail_page = results
        .get("phish_detail_page")
        .and_then(serde_json::Value::as_str)
        .map(ToOwned::to_owned);

    let status = if in_db && valid {
        BlocklistStatus::Listed
    } else {
        BlocklistStatus::Clean
    };

    BlocklistCheck {
        source: "phishtank".into(),
        target: target.to_string(),
        status,
        reference_url: detail_page,
        details: Some(format!("in_database={in_db}, valid={valid}")),
    }
}

/// Complete passive site-check report for a single domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteCheckReport {
    /// Target domain name.
    pub domain: String,
    /// Full URL inspected for headers.
    pub checked_url: String,
    /// HTTP security header evaluation.
    pub headers: SecurityHeadersReport,
    /// Optional TLS certificate summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<TlsCertSummary>,
    /// Optional DNS posture summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dns: Option<DnsPosture>,
    /// Passive blocklist check results.
    #[serde(default)]
    pub blocklists: Vec<BlocklistCheck>,
    /// Grouped advisories derived from all passive checks.
    pub advisories: AdvisoryGroup,
}

/// Combines header, TLS, DNS, and blocklist results into a single [`AdvisoryGroup`].
#[must_use]
pub fn build_site_check_advisories(
    headers: &SecurityHeadersReport,
    tls: Option<&TlsCertSummary>,
    dns: Option<&DnsPosture>,
    blocklists: &[BlocklistCheck],
) -> AdvisoryGroup {
    let mut group = AdvisoryGroup::from_items(headers.to_advisories());

    if let Some(cert) = tls {
        for item in evaluate_tls_cert(cert) {
            group.push(item);
        }
    }

    if let Some(posture) = dns {
        for item in evaluate_dns_posture(posture) {
            group.push(item);
        }
    }

    for check in blocklists {
        let item = match check.status {
            BlocklistStatus::Listed => AdvisoryItem {
                id: format!("blocklist.{}.listed", check.source),
                title: format!("Listed on {}", check.source),
                level: AdvisoryLevel::Issues,
                detail: check
                    .details
                    .clone()
                    .unwrap_or_else(|| format!("{} is flagged.", check.target)),
                cwe: None,
                attack_id: Some("T1583".into()),
                remediation: Some(
                    "Investigate compromise immediately and request delisting after remediation."
                        .into(),
                ),
            },
            BlocklistStatus::Clean => AdvisoryItem {
                id: format!("blocklist.{}.clean", check.source),
                title: format!("Clean on {}", check.source),
                level: AdvisoryLevel::Passed,
                detail: format!("{} is not listed on {}.", check.target, check.source),
                cwe: None,
                attack_id: None,
                remediation: None,
            },
            BlocklistStatus::Unknown => AdvisoryItem {
                id: format!("blocklist.{}.unknown", check.source),
                title: format!("{} lookup inconclusive", check.source),
                level: AdvisoryLevel::Info,
                detail: check
                    .details
                    .clone()
                    .unwrap_or_else(|| "No definitive verdict returned.".into()),
                cwe: None,
                attack_id: None,
                remediation: None,
            },
        };
        group.push(item);
    }

    group
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strong_headers() -> BTreeMap<String, String> {
        BTreeMap::from([
            (
                "Strict-Transport-Security".into(),
                "max-age=31536000; includeSubDomains; preload".into(),
            ),
            (
                "Content-Security-Policy".into(),
                "default-src 'self'; script-src 'self'".into(),
            ),
            ("X-Frame-Options".into(), "DENY".into()),
            (
                "Referrer-Policy".into(),
                "strict-origin-when-cross-origin".into(),
            ),
            ("Permissions-Policy".into(), "geolocation=()".into()),
            ("X-Content-Type-Options".into(), "nosniff".into()),
        ])
    }

    #[test]
    fn grades_strong_headers_as_a() {
        let report = evaluate_security_headers(&strong_headers());
        assert_eq!(report.grade, HeaderGrade::A);
        assert_eq!(report.score, 100);
        assert!(report.missing_headers.is_empty());
        assert_eq!(report.present_headers.len(), 6);
    }

    #[test]
    fn grades_empty_headers_as_f() {
        let report = evaluate_security_headers(&BTreeMap::new());
        assert_eq!(report.grade, HeaderGrade::F);
        assert_eq!(report.score, 0);
        assert_eq!(report.missing_headers.len(), 6);
    }

    #[test]
    fn warns_on_unsafe_csp_and_weak_hsts() {
        let headers = BTreeMap::from([
            ("strict-transport-security".into(), "max-age=300".into()),
            (
                "content-security-policy".into(),
                "default-src *; script-src 'unsafe-inline'".into(),
            ),
        ]);
        let report = evaluate_security_headers(&headers);
        assert_eq!(report.grade, HeaderGrade::F);
        let hsts = report
            .findings
            .iter()
            .find(|f| f.header == "strict-transport-security")
            .unwrap();
        assert_eq!(hsts.level, AdvisoryLevel::Warnings);
        let csp = report
            .findings
            .iter()
            .find(|f| f.header == "content-security-policy")
            .unwrap();
        assert_eq!(csp.level, AdvisoryLevel::Warnings);
    }

    #[test]
    fn evaluates_tls_cert_states() {
        let expired = TlsCertSummary {
            subject: "CN=example.com".into(),
            issuer: "CN=CA".into(),
            valid_from: "2024-01-01T00:00:00Z".into(),
            valid_until: "2025-01-01T00:00:00Z".into(),
            days_until_expiry: Some(-5),
            sans: vec!["example.com".into()],
            serial_number: None,
            signature_algorithm: Some("sha256WithRSAEncryption".into()),
            is_self_signed: true,
            is_expired: true,
        };
        let advisories = evaluate_tls_cert(&expired);
        assert!(advisories.iter().any(|a| a.id == "tls.cert.expired"));
        assert!(advisories.iter().any(|a| a.id == "tls.cert.self_signed"));
    }

    #[test]
    fn parses_doh_and_evaluates_dns_posture() {
        let raw = r#"{"Status":0,"AD":true,"Answer":[{"name":"example.com.","type":16,"TTL":300,"data":"\"v=spf1 -all\""}]}"#;
        let parsed = parse_doh_response(raw).unwrap();
        assert!(parsed.ad);
        assert_eq!(parsed.answer.len(), 1);

        let posture = DnsPosture::from_doh_records(
            parsed.ad,
            vec!["10 mail.example.com.".into()],
            vec![parsed.answer[0].data.clone()],
            vec!["\"v=DMARC1; p=reject; rua=mailto:d@example.com\"".into()],
        );
        assert!(posture.has_valid_spf);
        assert!(posture.has_valid_dmarc);
        assert_eq!(posture.dmarc_policy.as_deref(), Some("reject"));

        let adv = evaluate_dns_posture(&posture);
        assert!(adv.iter().all(|a| a.level == AdvisoryLevel::Passed));
    }

    #[test]
    fn parses_urlhaus_and_phishtank_responses() {
        let uh_listed = parse_urlhaus_response(
            "bad.example",
            r#"{"query_status":"ok","url_count":"3","urlhaus_reference":"https://urlhaus.abuse.ch/host/bad.example/"}"#,
        );
        assert_eq!(uh_listed.status, BlocklistStatus::Listed);

        let uh_clean = parse_urlhaus_response("good.example", r#"{"query_status":"no_results"}"#);
        assert_eq!(uh_clean.status, BlocklistStatus::Clean);

        let pt_listed = parse_phishtank_response(
            "https://phish.example",
            r#"{"results":{"in_database":true,"valid":true,"phish_detail_page":"https://phishtank.org/1"}}"#,
        );
        assert_eq!(pt_listed.status, BlocklistStatus::Listed);
    }

    #[test]
    fn builds_grouped_advisories() {
        let headers = evaluate_security_headers(&strong_headers());
        let blocklists = vec![BlocklistCheck {
            source: "urlhaus".into(),
            target: "example.com".into(),
            status: BlocklistStatus::Clean,
            reference_url: None,
            details: None,
        }];
        let group = build_site_check_advisories(&headers, None, None, &blocklists);
        assert!(group.issues.is_empty());
        assert_eq!(group.passed.len(), 7);
        assert_eq!(group.total_count(), 7);
    }

    #[test]
    fn validates_site_hosts_and_rejects_bare_or_non_public_hosts() {
        assert!(is_valid_site_host("example.com"));
        assert!(is_valid_site_host("sub.example.co.uk."));
        assert!(is_valid_site_host("93.184.215.14"));
        assert!(is_valid_site_host("[2606:4700:4700::1111]"));

        for bad in [
            "",
            "localhost",
            "intranet",
            "notadomain",
            "printer.local",
            "service.internal",
            "missing.invalid",
            "127.0.0.1",
            "169.254.169.254",
            "10.0.0.1",
            "::1",
            "example.123",
            "-bad.com",
            "bad-.com",
        ] {
            assert!(
                !is_valid_site_host(bad),
                "{bad} should be rejected by is_valid_site_host"
            );
        }
    }

    #[test]
    fn dnssec_validated_requires_noerror_ad_and_records() {
        let valid = DohResponse {
            status: 0,
            ad: true,
            answer: vec![DohAnswer {
                name: "example.com.".into(),
                record_type: 15,
                ttl: 300,
                data: "10 mail.example.com.".into(),
            }],
        };
        assert!(is_dnssec_validated(&valid));

        let nxdomain = DohResponse {
            status: 3,
            ad: true,
            answer: vec![],
        };
        assert!(!is_dnssec_validated(&nxdomain));

        let empty_noerror = DohResponse {
            status: 0,
            ad: true,
            answer: vec![],
        };
        assert!(!is_dnssec_validated(&empty_noerror));

        let posture = DnsPosture::from_doh_records(true, vec![], vec![], vec![]);
        assert!(!posture.dnssec_enabled);
    }

    #[test]
    fn cleans_audited_urls_via_url_norm() {
        assert_eq!(
            clean_audited_url("HTTPS://Example.COM:443/audit/?utm_source=x&fbclid=1&id=7#frag")
                .as_deref(),
            Some("https://example.com/audit?id=7")
        );
        assert_eq!(clean_audited_url("javascript:alert(1)"), None);

        assert_eq!(
            clean_audited_url_with_rules(
                "https://Example.com/page/?utm_medium=rss&pk_campaign=spring&ref=nav&b=2&a=1#sec",
                &["pk_*", "ref"],
            )
            .as_deref(),
            Some("https://example.com/page?a=1&b=2")
        );
        assert_eq!(clean_audited_url_with_rules("not a url", &["pk_*"]), None);
    }

    #[test]
    fn extracts_clearurls_runtime_keys_safely_and_cleans_url() {
        let rules_json = r#"{
            "providers": {
                "global": {
                    "rules": ["utm_.*", "fbclid", "pk_campaign", "(?:complex|regex)"]
                },
                "shop": {
                    "rules": ["aff_id", "  ", "ref*"]
                }
            }
        }"#;
        let keys = extract_tracking_keys_from_clearurls_json(rules_json).unwrap();
        assert_eq!(
            keys,
            vec!["aff_id", "fbclid", "pk_campaign", "ref*", "utm_*"]
        );
        let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
        assert_eq!(
            clean_audited_url_with_rules(
                "https://example.com/item?id=99&aff_id=42&ref_src=ad&utm_term=rust",
                &key_refs,
            )
            .as_deref(),
            Some("https://example.com/item?id=99")
        );
    }
}

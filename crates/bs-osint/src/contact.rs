#![forbid(unsafe_code)]
//! Public contact and passive reachability discovery.
//!
//! Guardrails enforced by design:
//! - No breached/leaked credential databases (keep `xposedornot` isolated in `recon.rs`).
//! - No active SMTP `RCPT TO` probing (passive DNS/MX classification only).
//! - No login/CAPTCHA bypasses or private residential scraping.
//! - Every record carries `source_url` and an explicit [`ContactConfidence`] label.

use std::collections::HashSet;
use std::sync::LazyLock;

use percent_encoding::percent_decode_str;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::rdap::normalize_domain;

static RE_EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,}\b").expect("valid email regex")
});
static RE_URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[^\s"'<>)\]]+"#).expect("valid url regex"));
static RE_MAILTO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)mailto:([^"'<>\s?#]+)"#).expect("valid mailto regex"));
static RE_TEL_HREF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)href\s*=\s*["']tel:([^"']+)["']"#).expect("valid tel regex")
});
static RE_ANCHOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)<a\b([^>]*)>"#).expect("valid anchor regex"));
static RE_HREF_ATTR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)\bhref\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#).expect("valid href regex")
});
static RE_REL_ATTR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)\brel\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#).expect("valid rel regex")
});
static RE_JSONLD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<script\b[^>]*type\s*=\s*["']application/ld\+json["'][^>]*>(.*?)</script>"#)
        .expect("valid json-ld regex")
});
static RE_EXTENSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:;\s*ext(?:ension)?\s*=|\s+(?:ext\.?|extension|x)\s*|#)\s*\d+.*$")
        .expect("valid phone extension regex")
});

/// Explicit provenance/confidence label attached to every discovered contact record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactConfidence {
    /// Observed directly on a public webpage, `security.txt`, or `humans.txt`.
    VerifiedPublicPage,
    /// Observed in an authoritative public registry response (e.g., RDAP).
    VerifiedRegistry,
    /// Supported passively by DNS MX records (no active SMTP probing).
    MxValid,
    /// Heuristic pattern candidate — NEVER marked verified.
    PatternGuess,
}

/// Normalized public contact or reachability record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactRecord {
    /// Record category (`email`, `phone`, `profile_url`, `social_handle`, `address`, `security_policy`, `encryption_key`, `contact_url`, `contact`).
    pub kind: String,
    /// Normalized contact value.
    pub value: String,
    /// Optional contact role (e.g., `security`, `registrant`, `organization`, `person`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Public source URL where this record originated.
    pub source_url: String,
    /// Explicit provenance/confidence label.
    pub confidence: ContactConfidence,
    /// Whether this record was directly verified from a public source or registry.
    pub verified: bool,
    /// Optional explanatory note (e.g., raw phone format or unverified pattern notice).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Passive mail-provider classification derived solely from DNS MX hostnames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MxProviderHint {
    /// Google Workspace / Google Mail.
    GoogleWorkspace,
    /// Microsoft 365 / Exchange Online Protection.
    Microsoft365,
    /// Proton Mail.
    Proton,
    /// Fastmail.
    Fastmail,
    /// Zoho Mail.
    Zoho,
    /// Cloudflare Email Routing.
    CloudflareEmailRouting,
    /// RFC 7505 Null-MX (`"."`), explicitly signaling the domain does not accept email.
    NullMx,
    /// Unrecognized / self-hosted mail provider with representative MX host.
    Custom(String),
    /// No MX records provided.
    None,
}

impl MxProviderHint {
    /// Returns a stable human-readable provider label.
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::GoogleWorkspace => "Google Workspace",
            Self::Microsoft365 => "Microsoft 365",
            Self::Proton => "Proton",
            Self::Fastmail => "Fastmail",
            Self::Zoho => "Zoho",
            Self::CloudflareEmailRouting => "Cloudflare Email Routing",
            Self::NullMx => "Null-MX (RFC 7505)",
            Self::Custom(_) => "Custom",
            Self::None => "None",
        }
    }

    /// Returns `true` if this domain explicitly advertises RFC 7505 Null-MX.
    #[must_use]
    pub fn is_null_mx(&self) -> bool {
        matches!(self, Self::NullMx)
    }
}

/// Aggregated public contact and passive reachability report for a domain.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainContactReport {
    /// Canonical lowercase domain name.
    pub domain: String,
    /// Collected contact records with provenance labels.
    #[serde(default)]
    pub contacts: Vec<ContactRecord>,
    /// Observed DNS MX hostnames (passive lookup only).
    #[serde(default)]
    pub mx_hosts: Vec<String>,
    /// Passive mail provider classification derived from `mx_hosts`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mx_provider: Option<MxProviderHint>,
    /// Non-fatal warnings encountered during collection.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Normalizes a phone number into ITU-T E.164 format (`+<digits>`).
///
/// Handles `tel:` prefixes, `+`, spaces, dashes, dots, parentheses, and trailing
/// extensions (`ext`, `ext.`, `x`, `;ext=`, `#`). When `raw` has no leading `+`,
/// `default_country_code` (e.g. `"1"` or `"+44"`) is prepended. Returns `None`
/// if the result does not contain a plausible E.164 digit sequence (7..=15 digits,
/// non-zero leading digit).
#[must_use]
pub fn normalize_e164(raw: &str, default_country_code: Option<&str>) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_scheme = trimmed
        .strip_prefix("tel:")
        .or_else(|| trimmed.strip_prefix("TEL:"))
        .unwrap_or(trimmed)
        .trim();

    let without_ext = RE_EXTENSION.replace(without_scheme, "");
    let base = without_ext.trim();
    if base.is_empty() {
        return None;
    }

    let has_plus = base.starts_with('+');
    let mut digits: String = base.chars().filter(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }

    if !has_plus {
        if let Some(idd_rest) = digits.strip_prefix("00")
            && idd_rest.len() >= 7
            && !idd_rest.starts_with('0')
        {
            digits = idd_rest.to_owned();
        } else if let Some(cc_raw) = default_country_code {
            let cc: String = cc_raw.chars().filter(char::is_ascii_digit).collect();
            if cc.is_empty() || cc.starts_with('0') {
                return None;
            }
            if !digits.starts_with(&cc) || digits.len() <= 10 {
                // Strip a single trunk prefix `0` (e.g. UK `020 7946 0958` with cc `44`).
                if let Some(stripped) = digits.strip_prefix('0')
                    && stripped.len() >= 6
                {
                    digits = format!("{cc}{stripped}");
                } else {
                    digits = format!("{cc}{digits}");
                }
            }
        }
    }

    if !(7..=15).contains(&digits.len()) || digits.starts_with('0') {
        return None;
    }

    Some(format!("+{digits}"))
}

/// Parses an RFC 9116 `security.txt` document into verified public contact records.
///
/// Extracts `Contact:`, `Policy:`, and `Encryption:` directives while ignoring
/// blank lines and `#` comments.
#[must_use]
pub fn parse_security_txt(text: &str, source_url: &str) -> Vec<ContactRecord> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((raw_field, raw_val)) = trimmed.split_once(':') else {
            continue;
        };
        let field = raw_field.trim().to_ascii_lowercase();
        let value = raw_val.trim();
        if value.is_empty() {
            continue;
        }

        let record = match field.as_str() {
            "contact" => {
                if let Some(email) = value
                    .strip_prefix("mailto:")
                    .or_else(|| value.strip_prefix("MAILTO:"))
                {
                    let clean = email.split('?').next().unwrap_or(email).trim();
                    if clean.contains('@') {
                        Some(ContactRecord {
                            kind: "email".to_owned(),
                            value: clean.to_ascii_lowercase(),
                            role: Some("security".to_owned()),
                            source_url: source_url.to_owned(),
                            confidence: ContactConfidence::VerifiedPublicPage,
                            verified: true,
                            notes: Some("RFC 9116 security.txt Contact".to_owned()),
                        })
                    } else {
                        None
                    }
                } else if value.starts_with("tel:") || value.starts_with("TEL:") {
                    let normalized = normalize_e164(value, None).unwrap_or_else(|| {
                        value
                            .trim_start_matches(['t', 'e', 'l', 'T', 'E', 'L', ':'])
                            .trim()
                            .to_owned()
                    });
                    Some(ContactRecord {
                        kind: "phone".to_owned(),
                        value: normalized,
                        role: Some("security".to_owned()),
                        source_url: source_url.to_owned(),
                        confidence: ContactConfidence::VerifiedPublicPage,
                        verified: true,
                        notes: Some("RFC 9116 security.txt Contact".to_owned()),
                    })
                } else if value.starts_with("https://") || value.starts_with("http://") {
                    Some(ContactRecord {
                        kind: "contact_url".to_owned(),
                        value: value.to_owned(),
                        role: Some("security".to_owned()),
                        source_url: source_url.to_owned(),
                        confidence: ContactConfidence::VerifiedPublicPage,
                        verified: true,
                        notes: Some("RFC 9116 security.txt Contact".to_owned()),
                    })
                } else {
                    Some(ContactRecord {
                        kind: "contact".to_owned(),
                        value: value.to_owned(),
                        role: Some("security".to_owned()),
                        source_url: source_url.to_owned(),
                        confidence: ContactConfidence::VerifiedPublicPage,
                        verified: true,
                        notes: Some("RFC 9116 security.txt Contact".to_owned()),
                    })
                }
            }
            "policy" => Some(ContactRecord {
                kind: "security_policy".to_owned(),
                value: value.to_owned(),
                role: Some("security".to_owned()),
                source_url: source_url.to_owned(),
                confidence: ContactConfidence::VerifiedPublicPage,
                verified: true,
                notes: Some("RFC 9116 security.txt Policy".to_owned()),
            }),
            "encryption" => Some(ContactRecord {
                kind: "encryption_key".to_owned(),
                value: value.to_owned(),
                role: Some("security".to_owned()),
                source_url: source_url.to_owned(),
                confidence: ContactConfidence::VerifiedPublicPage,
                verified: true,
                notes: Some("RFC 9116 security.txt Encryption".to_owned()),
            }),
            _ => None,
        };

        if let Some(rec) = record
            && seen.insert((rec.kind.clone(), rec.value.to_ascii_lowercase()))
        {
            out.push(rec);
        }
    }

    out
}

/// Parses a public `humans.txt` document for emails, URLs, and `@handle` social mentions.
#[must_use]
pub fn parse_humans_txt(text: &str, source_url: &str) -> Vec<ContactRecord> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for m in RE_EMAIL.find_iter(text) {
        let email = m.as_str().to_ascii_lowercase();
        if seen.insert(("email".to_owned(), email.clone())) {
            out.push(ContactRecord {
                kind: "email".to_owned(),
                value: email,
                role: None,
                source_url: source_url.to_owned(),
                confidence: ContactConfidence::VerifiedPublicPage,
                verified: true,
                notes: Some("humans.txt".to_owned()),
            });
        }
    }

    for m in RE_URL.find_iter(text) {
        let url = m
            .as_str()
            .trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
        if seen.insert(("profile_url".to_owned(), url.to_ascii_lowercase())) {
            out.push(ContactRecord {
                kind: "profile_url".to_owned(),
                value: url.to_owned(),
                role: None,
                source_url: source_url.to_owned(),
                confidence: ContactConfidence::VerifiedPublicPage,
                verified: true,
                notes: Some("humans.txt".to_owned()),
            });
        }
    }

    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let preceded_by_word = i > 0
                && (bytes[i - 1].is_ascii_alphanumeric()
                    || matches!(bytes[i - 1], b'.' | b'_' | b'-'));
            if !preceded_by_word {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric()
                        || matches!(bytes[end], b'_' | b'-' | b'.'))
                {
                    end += 1;
                }
                while end > start && bytes[end - 1] == b'.' {
                    end -= 1;
                }
                if end > start + 1 {
                    let handle = format!("@{}", text[start..end].to_ascii_lowercase());
                    if seen.insert(("social_handle".to_owned(), handle.clone())) {
                        out.push(ContactRecord {
                            kind: "social_handle".to_owned(),
                            value: handle,
                            role: None,
                            source_url: source_url.to_owned(),
                            confidence: ContactConfidence::VerifiedPublicPage,
                            verified: true,
                            notes: Some("humans.txt".to_owned()),
                        });
                    }
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }

    out
}

/// Classifies a domain's email provider passively from DNS MX hostnames.
///
/// Handles RFC 7505 Null-MX (`"."`), Google Workspace, Microsoft 365, Proton,
/// Fastmail, Zoho, Cloudflare Email Routing, and arbitrary custom hosts.
#[must_use]
pub fn classify_mx_provider(mx_hosts: &[String]) -> MxProviderHint {
    let normalized: Vec<String> = mx_hosts
        .iter()
        .filter_map(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return None;
            }
            // Support both bare hostnames ("aspmx.l.google.com.") and priority-prefixed ("10 aspmx.l.google.com.").
            let host = trimmed.split_whitespace().last()?;
            if host == "." {
                return Some(".".to_owned());
            }
            let clean = host.trim_end_matches('.').to_ascii_lowercase();
            (!clean.is_empty()).then_some(clean)
        })
        .collect();

    if normalized.is_empty() {
        return MxProviderHint::None;
    }

    if normalized.len() == 1 && normalized[0] == "." {
        return MxProviderHint::NullMx;
    }

    for host in &normalized {
        if host == "aspmx.l.google.com"
            || host == "smtp.google.com"
            || host.ends_with(".google.com")
            || host.ends_with(".googlemail.com")
            || host.ends_with(".l.google.com")
        {
            return MxProviderHint::GoogleWorkspace;
        }
        if host.ends_with(".mail.protection.outlook.com") || host.ends_with(".outlook.com") {
            return MxProviderHint::Microsoft365;
        }
        if host == "mail.protonmail.ch"
            || host == "mailsec.protonmail.ch"
            || host.ends_with(".protonmail.ch")
            || host.ends_with(".proton.me")
        {
            return MxProviderHint::Proton;
        }
        if host.ends_with(".messagingengine.com") || host.ends_with(".fastmail.com") {
            return MxProviderHint::Fastmail;
        }
        if host.ends_with(".zoho.com")
            || host.ends_with(".zoho.eu")
            || host.ends_with(".zoho.in")
            || host.ends_with(".zoho.com.au")
            || host.ends_with(".zohomail.com")
        {
            return MxProviderHint::Zoho;
        }
        if host.ends_with(".mx.cloudflare.net") || host == "mx.cloudflare.net" {
            return MxProviderHint::CloudflareEmailRouting;
        }
    }

    let first_non_null = normalized
        .into_iter()
        .find(|h| h != ".")
        .unwrap_or_default();
    if first_non_null.is_empty() {
        MxProviderHint::NullMx
    } else {
        MxProviderHint::Custom(first_non_null)
    }
}

/// Generates common corporate email pattern guesses for a person and domain.
///
/// Safety invariant: every returned record ALWAYS has
/// `confidence == ContactConfidence::PatternGuess` and `verified == false`.
#[must_use]
pub fn generate_email_pattern_hints(first: &str, last: &str, domain: &str) -> Vec<ContactRecord> {
    let f: String = first
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let l: String = last
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let Some(clean_domain) = normalize_domain(domain) else {
        return Vec::new();
    };
    if f.is_empty() && l.is_empty() {
        return Vec::new();
    }

    let mut candidates = Vec::new();
    if !f.is_empty() && !l.is_empty() {
        let f_init = &f[..1];
        let l_init = &l[..1];
        candidates.push(format!("{f}.{l}@{clean_domain}"));
        candidates.push(format!("{f}@{clean_domain}"));
        candidates.push(format!("{f_init}{l}@{clean_domain}"));
        candidates.push(format!("{f}{l_init}@{clean_domain}"));
        candidates.push(format!("{f}_{l}@{clean_domain}"));
        candidates.push(format!("{f_init}.{l}@{clean_domain}"));
        candidates.push(format!("{l}@{clean_domain}"));
    } else if !f.is_empty() {
        candidates.push(format!("{f}@{clean_domain}"));
    } else {
        candidates.push(format!("{l}@{clean_domain}"));
    }

    let source_url = format!("https://{clean_domain}/");
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for addr in candidates {
        if seen.insert(addr.clone()) {
            out.push(ContactRecord {
                kind: "email".to_owned(),
                value: addr,
                role: None,
                source_url: source_url.clone(),
                confidence: ContactConfidence::PatternGuess,
                verified: false,
                notes: Some("Unverified email pattern guess; no SMTP probing performed".to_owned()),
            });
        }
    }
    out
}

/// Extracts public contact and identity records from an HTML page.
///
/// Extracts:
/// - `mailto:` links
/// - `tel:` links (normalized to E.164 when possible)
/// - `rel="me"` anchor profile URLs
/// - `schema.org` JSON-LD (`Organization`, `Person`, `LocalBusiness`, `Corporation`, `NGO`)
///   fields (`email`, `telephone`, `sameAs`, `address` / `PostalAddress`).
#[must_use]
pub fn extract_public_contacts_from_html(html: &str, page_url: &str) -> Vec<ContactRecord> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    // 1. mailto: links
    for caps in RE_MAILTO.captures_iter(html) {
        let raw = caps.get(1).map_or("", |m| m.as_str());
        let decoded = percent_decode_str(raw).decode_utf8_lossy();
        let clean = decoded.trim().to_ascii_lowercase();
        if clean.contains('@') && clean.contains('.') {
            push_unique(
                &mut out,
                &mut seen,
                ContactRecord {
                    kind: "email".to_owned(),
                    value: clean,
                    role: None,
                    source_url: page_url.to_owned(),
                    confidence: ContactConfidence::VerifiedPublicPage,
                    verified: true,
                    notes: Some("mailto link".to_owned()),
                },
            );
        }
    }

    // 2. tel: links
    for caps in RE_TEL_HREF.captures_iter(html) {
        let raw = caps.get(1).map_or("", |m| m.as_str()).trim();
        let decoded = percent_decode_str(raw).decode_utf8_lossy();
        let value = normalize_e164(&decoded, None).unwrap_or_else(|| decoded.trim().to_owned());
        if !value.is_empty() {
            push_unique(
                &mut out,
                &mut seen,
                ContactRecord {
                    kind: "phone".to_owned(),
                    value,
                    role: None,
                    source_url: page_url.to_owned(),
                    confidence: ContactConfidence::VerifiedPublicPage,
                    verified: true,
                    notes: Some("tel link".to_owned()),
                },
            );
        }
    }

    // 3. rel="me" anchor links
    for caps in RE_ANCHOR.captures_iter(html) {
        let attrs = caps.get(1).map_or("", |m| m.as_str());
        let Some(rel_val) = capture_attr(&RE_REL_ATTR, attrs) else {
            continue;
        };
        let is_rel_me = rel_val
            .split_whitespace()
            .any(|tok| tok.eq_ignore_ascii_case("me"));
        if !is_rel_me {
            continue;
        }
        let Some(href) = capture_attr(&RE_HREF_ATTR, attrs) else {
            continue;
        };
        let trimmed = href.trim();
        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            push_unique(
                &mut out,
                &mut seen,
                ContactRecord {
                    kind: "profile_url".to_owned(),
                    value: trimmed.to_owned(),
                    role: Some("identity_rel_me".to_owned()),
                    source_url: page_url.to_owned(),
                    confidence: ContactConfidence::VerifiedPublicPage,
                    verified: true,
                    notes: Some("rel=me link".to_owned()),
                },
            );
        }
    }

    // 4. schema.org JSON-LD blocks
    for caps in RE_JSONLD.captures_iter(html) {
        let raw_json = caps.get(1).map_or("", |m| m.as_str()).trim();
        if raw_json.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(raw_json) else {
            continue;
        };
        extract_jsonld_node(&value, page_url, &mut out, &mut seen);
    }

    out
}

fn push_unique(
    out: &mut Vec<ContactRecord>,
    seen: &mut HashSet<(String, String)>,
    record: ContactRecord,
) {
    if seen.insert((record.kind.clone(), record.value.to_ascii_lowercase())) {
        out.push(record);
    }
}

fn capture_attr<'a>(re: &Regex, attrs: &'a str) -> Option<&'a str> {
    let caps = re.captures(attrs)?;
    caps.get(1)
        .or_else(|| caps.get(2))
        .or_else(|| caps.get(3))
        .map(|m| m.as_str())
}

fn extract_jsonld_node(
    value: &Value,
    page_url: &str,
    out: &mut Vec<ContactRecord>,
    seen: &mut HashSet<(String, String)>,
) {
    match value {
        Value::Array(items) => {
            for item in items {
                extract_jsonld_node(item, page_url, out, seen);
            }
        }
        Value::Object(map) => {
            if let Some(graph) = map.get("@graph") {
                extract_jsonld_node(graph, page_url, out, seen);
            }
            let type_role = match_schema_type(map.get("@type"));
            if let Some(role) = type_role {
                if let Some(email) = map.get("email") {
                    for e in value_strings(email) {
                        let clean = e
                            .strip_prefix("mailto:")
                            .or_else(|| e.strip_prefix("MAILTO:"))
                            .unwrap_or(&e)
                            .trim()
                            .to_ascii_lowercase();
                        if clean.contains('@') {
                            push_unique(
                                out,
                                seen,
                                ContactRecord {
                                    kind: "email".to_owned(),
                                    value: clean,
                                    role: Some(role.to_owned()),
                                    source_url: page_url.to_owned(),
                                    confidence: ContactConfidence::VerifiedPublicPage,
                                    verified: true,
                                    notes: Some("schema.org JSON-LD".to_owned()),
                                },
                            );
                        }
                    }
                }
                if let Some(tel) = map.get("telephone") {
                    for t in value_strings(tel) {
                        let norm = normalize_e164(&t, None).unwrap_or_else(|| t.trim().to_owned());
                        if !norm.is_empty() {
                            push_unique(
                                out,
                                seen,
                                ContactRecord {
                                    kind: "phone".to_owned(),
                                    value: norm,
                                    role: Some(role.to_owned()),
                                    source_url: page_url.to_owned(),
                                    confidence: ContactConfidence::VerifiedPublicPage,
                                    verified: true,
                                    notes: Some("schema.org JSON-LD".to_owned()),
                                },
                            );
                        }
                    }
                }
                if let Some(same_as) = map.get("sameAs") {
                    for u in value_strings(same_as) {
                        let trimmed = u.trim();
                        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
                            push_unique(
                                out,
                                seen,
                                ContactRecord {
                                    kind: "profile_url".to_owned(),
                                    value: trimmed.to_owned(),
                                    role: Some(role.to_owned()),
                                    source_url: page_url.to_owned(),
                                    confidence: ContactConfidence::VerifiedPublicPage,
                                    verified: true,
                                    notes: Some("schema.org sameAs".to_owned()),
                                },
                            );
                        }
                    }
                }
                if let Some(addr) = map.get("address")
                    && let Some(formatted) = format_postal_address(addr)
                {
                    push_unique(
                        out,
                        seen,
                        ContactRecord {
                            kind: "address".to_owned(),
                            value: formatted,
                            role: Some(role.to_owned()),
                            source_url: page_url.to_owned(),
                            confidence: ContactConfidence::VerifiedPublicPage,
                            verified: true,
                            notes: Some("schema.org PostalAddress".to_owned()),
                        },
                    );
                }
            }
            // Recurse into nested objects such as `contactPoint` or `founder`.
            for key in ["contactPoint", "founder", "employee", "parentOrganization"] {
                if let Some(nested) = map.get(key) {
                    extract_jsonld_node(nested, page_url, out, seen);
                }
            }
        }
        _ => {}
    }
}

fn match_schema_type(ty: Option<&Value>) -> Option<&'static str> {
    let candidates = value_strings(ty?);
    for c in candidates {
        match c.to_ascii_lowercase().as_str() {
            "organization" | "corporation" | "localbusiness" | "ngo" | "contactpoint" => {
                return Some("organization");
            }
            "person" => return Some("person"),
            _ => {}
        }
    }
    None
}

fn value_strings(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(arr) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

fn format_postal_address(addr: &Value) -> Option<String> {
    match addr {
        Value::String(s) => {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_owned())
        }
        Value::Object(map) => {
            let keys = [
                "streetAddress",
                "addressLocality",
                "addressRegion",
                "postalCode",
                "addressCountry",
            ];
            let mut parts = Vec::new();
            for key in keys {
                if let Some(val) = map.get(key).and_then(Value::as_str) {
                    let t = val.trim();
                    if !t.is_empty() {
                        parts.push(t);
                    }
                }
            }
            (!parts.is_empty()).then(|| parts.join(", "))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_e164_handles_formatting_extensions_and_country_code() {
        assert_eq!(
            normalize_e164("+1 (415) 555-2671", None),
            Some("+14155552671".to_owned())
        );
        assert_eq!(
            normalize_e164("tel:+44 20 7946 0958 ext. 123", None),
            Some("+442079460958".to_owned())
        );
        assert_eq!(
            normalize_e164("+1-800-555-0199 x42", None),
            Some("+18005550199".to_owned())
        );
        assert_eq!(
            normalize_e164("(415) 555-2671", Some("1")),
            Some("+14155552671".to_owned())
        );
        assert_eq!(
            normalize_e164("020 7946 0958", Some("+44")),
            Some("+442079460958".to_owned())
        );
        assert_eq!(
            normalize_e164("00 49 30 901820", None),
            Some("+4930901820".to_owned())
        );
        assert_eq!(normalize_e164("12345", None), None);
        assert_eq!(normalize_e164("not a phone", None), None);
        assert_eq!(normalize_e164("+1234567890123456", None), None); // 16 digits > E.164 max 15
    }

    #[test]
    fn parse_security_txt_extracts_rfc_9116_directives() {
        let doc = r#"
# Example security.txt
Contact: mailto:security@example.com
Contact: https://example.com/security-report
Contact: tel:+1-415-555-0100
Policy: https://example.com/security-policy
Encryption: https://example.com/pgp-key.txt
Expires: 2027-12-31T23:59:59Z
"#;
        let url = "https://example.com/.well-known/security.txt";
        let records = parse_security_txt(doc, url);
        assert_eq!(records.len(), 5);
        assert!(records.iter().all(|r| r.source_url == url));
        assert!(
            records
                .iter()
                .all(|r| r.confidence == ContactConfidence::VerifiedPublicPage && r.verified)
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "email" && r.value == "security@example.com")
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "phone" && r.value == "+14155550100")
        );
        assert!(records.iter().any(
            |r| r.kind == "security_policy" && r.value == "https://example.com/security-policy"
        ));
        assert!(
            records
                .iter()
                .any(|r| r.kind == "encryption_key"
                    && r.value == "https://example.com/pgp-key.txt")
        );
    }

    #[test]
    fn parse_humans_txt_extracts_email_url_and_handles() {
        let doc = r#"
/* TEAM */
Lead: Jane Doe
Contact: jane@example.com
Twitter: @janedoe
Site: https://example.com/jane
"#;
        let url = "https://example.com/humans.txt";
        let records = parse_humans_txt(doc, url);
        assert!(
            records
                .iter()
                .any(|r| r.kind == "email" && r.value == "jane@example.com")
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "social_handle" && r.value == "@janedoe")
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "profile_url" && r.value == "https://example.com/jane")
        );
        // Ensure email domain isn't misparsed as a handle.
        assert!(!records.iter().any(|r| r.value == "@example.com"));
    }

    #[test]
    fn classify_mx_provider_identifies_all_major_providers_and_null_mx() {
        assert_eq!(
            classify_mx_provider(&["10 aspmx.l.google.com.".to_owned()]),
            MxProviderHint::GoogleWorkspace
        );
        assert_eq!(
            classify_mx_provider(&["example-com.mail.protection.outlook.com.".to_owned()]),
            MxProviderHint::Microsoft365
        );
        assert_eq!(
            classify_mx_provider(&["mail.protonmail.ch".to_owned()]),
            MxProviderHint::Proton
        );
        assert_eq!(
            classify_mx_provider(&["in1-smtp.messagingengine.com".to_owned()]),
            MxProviderHint::Fastmail
        );
        assert_eq!(
            classify_mx_provider(&["mx.zoho.com".to_owned()]),
            MxProviderHint::Zoho
        );
        assert_eq!(
            classify_mx_provider(&["route1.mx.cloudflare.net.".to_owned()]),
            MxProviderHint::CloudflareEmailRouting
        );
        assert_eq!(
            classify_mx_provider(&["0 .".to_owned()]),
            MxProviderHint::NullMx
        );
        assert_eq!(
            classify_mx_provider(&[".".to_owned()]),
            MxProviderHint::NullMx
        );
        assert_eq!(
            classify_mx_provider(&["mail.selfhosted.org.".to_owned()]),
            MxProviderHint::Custom("mail.selfhosted.org".to_owned())
        );
        assert_eq!(classify_mx_provider(&[]), MxProviderHint::None);
    }

    #[test]
    fn pattern_guesses_are_always_unverified_pattern_guess() {
        let hints = generate_email_pattern_hints("Jane", "Doe", "EXAMPLE.COM");
        assert!(!hints.is_empty());
        for h in &hints {
            assert_eq!(h.confidence, ContactConfidence::PatternGuess);
            assert!(!h.verified);
            assert_eq!(h.source_url, "https://example.com/");
            assert_eq!(h.kind, "email");
        }
        assert!(hints.iter().any(|h| h.value == "jane.doe@example.com"));
        assert!(hints.iter().any(|h| h.value == "jdoe@example.com"));
        assert!(generate_email_pattern_hints("", "", "example.com").is_empty());
        assert!(generate_email_pattern_hints("Jane", "Doe", "not-a-domain").is_empty());
    }

    #[test]
    fn extract_public_contacts_from_html_parses_mailto_tel_rel_me_and_jsonld() {
        let html = r#"
<html>
<head>
<script type="application/ld+json">
{
  "@context": "https://schema.org",
  "@type": "Organization",
  "name": "Example Corp",
  "email": "info@example.com",
  "telephone": "+1 (415) 555-0199",
  "sameAs": ["https://github.com/example", "https://mastodon.social/@example"],
  "address": {
    "@type": "PostalAddress",
    "streetAddress": "123 Market St",
    "addressLocality": "San Francisco",
    "addressRegion": "CA",
    "postalCode": "94105",
    "addressCountry": "US"
  }
}
</script>
</head>
<body>
  <a href="mailto:hello%40example.com?subject=Hi">Email</a>
  <a href="tel:+1-512-555-0123">Call</a>
  <a rel="noopener me" href="https://social.example/@corp">Verify</a>
</body>
</html>
"#;
        let url = "https://example.com/contact";
        let records = extract_public_contacts_from_html(html, url);
        assert!(records.iter().all(|r| r.source_url == url));
        assert!(
            records
                .iter()
                .all(|r| r.confidence == ContactConfidence::VerifiedPublicPage && r.verified)
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "email" && r.value == "hello@example.com")
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "email" && r.value == "info@example.com")
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "phone" && r.value == "+15125550123")
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "phone" && r.value == "+14155550199")
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "profile_url" && r.value == "https://social.example/@corp")
        );
        assert!(
            records
                .iter()
                .any(|r| r.kind == "profile_url" && r.value == "https://github.com/example")
        );
        assert!(records.iter().any(|r| {
            r.kind == "address" && r.value == "123 Market St, San Francisco, CA, 94105, US"
        }));
    }
}

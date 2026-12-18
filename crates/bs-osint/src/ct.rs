#![forbid(unsafe_code)]
//! Passive certificate transparency subdomain discovery via `crt.sh`.

use std::collections::BTreeMap;

use bs_core::{FetchRequest, Fetcher};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};

use crate::error::{OsintError, Result};
use crate::rdap::normalize_domain;

/// Base endpoint for `crt.sh` JSON queries.
pub const CRT_SH_BASE_URL: &str = "https://crt.sh/";

/// Raw entry returned by `crt.sh/?q=%.<domain>&output=json`.
#[derive(Debug, Clone, Deserialize)]
struct CrtShRow {
    #[serde(default)]
    name_value: String,
    #[serde(default)]
    common_name: Option<String>,
    #[serde(default)]
    not_before: Option<String>,
    #[serde(default)]
    not_after: Option<String>,
    #[serde(default)]
    issuer_name: Option<String>,
}

/// Deduplicated subdomain discovered from certificate transparency logs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CtSubdomain {
    /// Normalized lowercase hostname with leading wildcard (`*.`) stripped.
    pub hostname: String,
    /// Number of certificate entries referencing this hostname.
    pub cert_count: usize,
    /// Earliest `not_before` timestamp seen (lexicographic ISO string).
    pub first_seen: Option<String>,
    /// Latest `not_after` timestamp seen (lexicographic ISO string).
    pub last_expires: Option<String>,
    /// Most recent issuer name seen, if available.
    pub issuer: Option<String>,
}

/// Result of a passive CT subdomain lookup for a target domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CtReport {
    /// Target apex/root domain queried.
    pub domain: String,
    /// Source query URL.
    pub source_url: String,
    /// Total raw rows returned by `crt.sh`.
    pub raw_rows: usize,
    /// Deduplicated, sorted hostnames (wildcard-stripped).
    pub subdomains: Vec<String>,
    /// Rich per-hostname certificate metadata.
    pub entries: Vec<CtSubdomain>,
}

/// Builds the `crt.sh` JSON query URL for `domain`.
pub fn crt_sh_url(domain: &str) -> Result<String> {
    let clean = normalize_domain(domain)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;
    let query = format!("%.{clean}");
    let encoded = utf8_percent_encode(&query, NON_ALPHANUMERIC);
    Ok(format!("{CRT_SH_BASE_URL}?q={encoded}&output=json"))
}

/// Cleans a single SAN/CN hostname candidate against the target `root_domain`.
fn clean_candidate(raw: &str, root_domain: &str) -> Option<String> {
    let mut s = raw.trim().to_ascii_lowercase();
    while let Some(stripped) = s.strip_prefix("*.") {
        s = stripped.to_owned();
    }
    let s = s.trim_end_matches('.').to_owned();
    if s.is_empty() || s.contains('*') || s.contains(char::is_whitespace) {
        return None;
    }
    if s == root_domain || s.ends_with(&format!(".{root_domain}")) {
        Some(s)
    } else {
        None
    }
}

/// Parses a `crt.sh` JSON response, stripping wildcards and deduplicating subdomains.
pub fn parse_crt_sh_response(domain: &str, source_url: &str, json: &str) -> Result<CtReport> {
    let root = normalize_domain(domain)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;
    let rows: Vec<CrtShRow> = serde_json::from_str(json)?;
    let raw_rows = rows.len();

    let mut map: BTreeMap<String, CtSubdomain> = BTreeMap::new();
    for row in rows {
        let mut names: Vec<&str> = row.name_value.split('\n').collect();
        if let Some(cn) = row.common_name.as_deref() {
            names.push(cn);
        }

        // Deduplicate identical hostnames within a single certificate row so
        // `cert_count` reflects distinct certificate rows referencing the host.
        let mut row_seen = Vec::new();
        for raw_name in names {
            if let Some(host) = clean_candidate(raw_name, &root)
                && !row_seen.contains(&host)
            {
                row_seen.push(host);
            }
        }

        for host in row_seen {
            let entry = map.entry(host.clone()).or_insert_with(|| CtSubdomain {
                hostname: host,
                cert_count: 0,
                first_seen: None,
                last_expires: None,
                issuer: None,
            });
            entry.cert_count += 1;
            if let Some(nb) = &row.not_before
                && !nb.is_empty()
                && entry.first_seen.as_ref().is_none_or(|cur| nb < cur)
            {
                entry.first_seen = Some(nb.clone());
            }
            if let Some(na) = &row.not_after
                && !na.is_empty()
                && entry.last_expires.as_ref().is_none_or(|cur| na > cur)
            {
                entry.last_expires = Some(na.clone());
                entry.issuer = row.issuer_name.clone();
            }
        }
    }

    let entries: Vec<CtSubdomain> = map.into_values().collect();
    let subdomains: Vec<String> = entries.iter().map(|e| e.hostname.clone()).collect();

    Ok(CtReport {
        domain: root,
        source_url: source_url.to_owned(),
        raw_rows,
        subdomains,
        entries,
    })
}

/// Fetches passive certificate transparency subdomains for `domain` from `crt.sh`.
pub async fn lookup_subdomains<F: Fetcher>(fetcher: &F, domain: &str) -> Result<CtReport> {
    let clean = normalize_domain(domain)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;
    let url = crt_sh_url(&clean)?;
    let mut req = FetchRequest::get(url.clone());
    req.headers
        .push(("Accept".to_owned(), "application/json".to_owned()));
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.max_bytes = 8 * 1024 * 1024;
    let resp = fetcher.fetch(req).await?;
    if resp.status != 200 {
        return Err(OsintError::UnexpectedStatus {
            service: "crt.sh",
            status: resp.status,
            target: clean,
        });
    }
    let body = String::from_utf8_lossy(&resp.body);
    parse_crt_sh_response(&clean, &url, &body)
}

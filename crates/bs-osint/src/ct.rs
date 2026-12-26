#![forbid(unsafe_code)]
//! Passive certificate transparency and subdomain discovery via `crt.sh`,
//! with automatic fallback to CertSpotter and HackerTarget.

use std::collections::BTreeMap;

use bs_core::{FetchRequest, Fetcher};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};

use crate::error::{OsintError, Result};
use crate::rdap::normalize_domain;

/// Base endpoint for `crt.sh` JSON queries.
pub const CRT_SH_BASE_URL: &str = "https://crt.sh/";

/// Base endpoint for CertSpotter CT issuances JSON API.
pub const CERTSPOTTER_BASE_URL: &str = "https://api.certspotter.com/v1/issuances";

/// Base endpoint for HackerTarget passive DNS hostsearch CSV API.
pub const HACKERTARGET_BASE_URL: &str = "https://api.hackertarget.com/hostsearch/";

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

/// Raw entry returned by CertSpotter `/v1/issuances`.
#[derive(Debug, Clone, Deserialize)]
struct CertSpotterRow {
    #[serde(default)]
    dns_names: Vec<String>,
    #[serde(default)]
    not_before: Option<String>,
    #[serde(default)]
    not_after: Option<String>,
    #[serde(default)]
    issuer: Option<CertSpotterIssuer>,
}

#[derive(Debug, Clone, Deserialize)]
struct CertSpotterIssuer {
    #[serde(default)]
    friendly_name: Option<String>,
}

/// Deduplicated subdomain discovered from certificate transparency or passive DNS logs.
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

/// Result of a passive subdomain lookup for a target domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CtReport {
    /// Target apex/root domain queried.
    pub domain: String,
    /// Source query URL.
    pub source_url: String,
    /// Total raw rows returned by the responding source.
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

/// Builds the CertSpotter issuances JSON query URL for `domain`.
pub fn certspotter_url(domain: &str) -> Result<String> {
    let clean = normalize_domain(domain)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;
    let encoded = utf8_percent_encode(&clean, NON_ALPHANUMERIC);
    Ok(format!(
        "{CERTSPOTTER_BASE_URL}?domain={encoded}&include_subdomains=true&expand=dns_names"
    ))
}

/// Builds the HackerTarget hostsearch CSV query URL for `domain`.
pub fn hackertarget_url(domain: &str) -> Result<String> {
    let clean = normalize_domain(domain)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;
    let encoded = utf8_percent_encode(&clean, NON_ALPHANUMERIC);
    Ok(format!("{HACKERTARGET_BASE_URL}?q={encoded}"))
}

/// Cleans a single SAN/CN/DNS hostname candidate against the target `root_domain`.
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

fn record_cert_entry(
    map: &mut BTreeMap<String, CtSubdomain>,
    row_seen: Vec<String>,
    not_before: Option<&str>,
    not_after: Option<&str>,
    issuer: Option<&str>,
) {
    for host in row_seen {
        let entry = map.entry(host.clone()).or_insert_with(|| CtSubdomain {
            hostname: host,
            cert_count: 0,
            first_seen: None,
            last_expires: None,
            issuer: None,
        });
        entry.cert_count += 1;
        if let Some(nb) = not_before
            && !nb.is_empty()
            && entry
                .first_seen
                .as_ref()
                .is_none_or(|cur| nb < cur.as_str())
        {
            entry.first_seen = Some(nb.to_owned());
        }
        if let Some(na) = not_after
            && !na.is_empty()
            && entry
                .last_expires
                .as_ref()
                .is_none_or(|cur| na > cur.as_str())
        {
            entry.last_expires = Some(na.to_owned());
            entry.issuer = issuer.map(ToOwned::to_owned);
        }
    }
}

fn finish_report(
    root: String,
    source_url: &str,
    raw_rows: usize,
    map: BTreeMap<String, CtSubdomain>,
) -> CtReport {
    let entries: Vec<CtSubdomain> = map.into_values().collect();
    let subdomains: Vec<String> = entries.iter().map(|e| e.hostname.clone()).collect();
    CtReport {
        domain: root,
        source_url: source_url.to_owned(),
        raw_rows,
        subdomains,
        entries,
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

        record_cert_entry(
            &mut map,
            row_seen,
            row.not_before.as_deref(),
            row.not_after.as_deref(),
            row.issuer_name.as_deref(),
        );
    }

    Ok(finish_report(root, source_url, raw_rows, map))
}

/// Parses a CertSpotter `/v1/issuances` JSON response, stripping wildcards and deduplicating subdomains.
pub fn parse_certspotter_response(domain: &str, source_url: &str, json: &str) -> Result<CtReport> {
    let root = normalize_domain(domain)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;
    let rows: Vec<CertSpotterRow> = serde_json::from_str(json)?;
    let raw_rows = rows.len();

    let mut map: BTreeMap<String, CtSubdomain> = BTreeMap::new();
    for row in rows {
        let mut row_seen = Vec::new();
        for raw_name in &row.dns_names {
            if let Some(host) = clean_candidate(raw_name, &root)
                && !row_seen.contains(&host)
            {
                row_seen.push(host);
            }
        }

        let issuer = row.issuer.as_ref().and_then(|i| i.friendly_name.as_deref());
        record_cert_entry(
            &mut map,
            row_seen,
            row.not_before.as_deref(),
            row.not_after.as_deref(),
            issuer,
        );
    }

    Ok(finish_report(root, source_url, raw_rows, map))
}

/// Parses a HackerTarget `hostsearch` CSV (`host,ip`) response, stripping wildcards and deduplicating subdomains.
pub fn parse_hackertarget_response(domain: &str, source_url: &str, csv: &str) -> Result<CtReport> {
    let root = normalize_domain(domain)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;

    let mut raw_rows = 0usize;
    let mut map: BTreeMap<String, CtSubdomain> = BTreeMap::new();
    for line in csv.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((raw_host, _ip)) = trimmed.split_once(',') else {
            continue;
        };
        raw_rows += 1;
        if let Some(host) = clean_candidate(raw_host, &root) {
            map.entry(host.clone()).or_insert_with(|| CtSubdomain {
                hostname: host,
                cert_count: 0,
                first_seen: None,
                last_expires: None,
                issuer: None,
            });
        }
    }

    Ok(finish_report(root, source_url, raw_rows, map))
}

fn build_request(url: String, accept: &str) -> FetchRequest {
    let mut req = FetchRequest::get(url);
    req.headers.push(("Accept".to_owned(), accept.to_owned()));
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.max_bytes = 8 * 1024 * 1024;
    req
}

async fn fetch_crt_sh<F: Fetcher>(fetcher: &F, clean: &str) -> Result<CtReport> {
    let url = crt_sh_url(clean)?;
    let mut resp = match fetcher
        .fetch(build_request(url.clone(), "application/json"))
        .await
    {
        Ok(resp) => resp,
        Err(bs_core::BeastError::HttpStatus(502..=504)) => {
            fetcher
                .fetch(build_request(url.clone(), "application/json"))
                .await?
        }
        Err(err) => return Err(err.into()),
    };
    if matches!(resp.status, 502..=504) {
        resp = fetcher
            .fetch(build_request(url.clone(), "application/json"))
            .await?;
    }
    if resp.status != 200 {
        return Err(OsintError::UnexpectedStatus {
            service: "crt.sh",
            status: resp.status,
            target: clean.to_owned(),
        });
    }
    let body = String::from_utf8_lossy(&resp.body);
    parse_crt_sh_response(clean, &url, &body)
}

async fn fetch_certspotter<F: Fetcher>(fetcher: &F, clean: &str) -> Result<CtReport> {
    let url = certspotter_url(clean)?;
    let resp = fetcher
        .fetch(build_request(url.clone(), "application/json"))
        .await?;
    if resp.status != 200 {
        return Err(OsintError::UnexpectedStatus {
            service: "certspotter",
            status: resp.status,
            target: clean.to_owned(),
        });
    }
    let body = String::from_utf8_lossy(&resp.body);
    parse_certspotter_response(clean, &url, &body)
}

async fn fetch_hackertarget<F: Fetcher>(fetcher: &F, clean: &str) -> Result<CtReport> {
    let url = hackertarget_url(clean)?;
    let resp = fetcher
        .fetch(build_request(url.clone(), "text/plain"))
        .await?;
    if resp.status != 200 {
        return Err(OsintError::UnexpectedStatus {
            service: "hackertarget",
            status: resp.status,
            target: clean.to_owned(),
        });
    }
    let body = String::from_utf8_lossy(&resp.body);
    parse_hackertarget_response(clean, &url, &body)
}

/// Fetches passive subdomains for `domain` from `crt.sh` (retrying once on 502/503/504),
/// cascading to CertSpotter and HackerTarget when `crt.sh` fails or returns empty.
pub async fn lookup_subdomains<F: Fetcher>(fetcher: &F, domain: &str) -> Result<CtReport> {
    let clean = normalize_domain(domain)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;

    let mut empty_report: Option<CtReport> = None;
    let mut first_err: Option<OsintError> = None;

    match fetch_crt_sh(fetcher, &clean).await {
        Ok(report) if !report.subdomains.is_empty() => return Ok(report),
        Ok(report) => empty_report = Some(report),
        Err(err) => first_err = Some(err),
    }

    match fetch_certspotter(fetcher, &clean).await {
        Ok(report) if !report.subdomains.is_empty() => return Ok(report),
        Ok(report) => {
            if empty_report.is_none() {
                empty_report = Some(report);
            }
        }
        Err(err) => {
            if first_err.is_none() {
                first_err = Some(err);
            }
        }
    }

    match fetch_hackertarget(fetcher, &clean).await {
        Ok(report) if !report.subdomains.is_empty() => return Ok(report),
        Ok(report) => {
            if empty_report.is_none() {
                empty_report = Some(report);
            }
        }
        Err(err) => {
            if first_err.is_none() {
                first_err = Some(err);
            }
        }
    }

    if let Some(report) = empty_report {
        Ok(report)
    } else {
        Err(first_err.unwrap_or(OsintError::UnexpectedStatus {
            service: "crt.sh",
            status: 503,
            target: clean,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::FetchResponse;
    use bytes::Bytes;
    use std::collections::HashMap;
    use std::sync::Mutex;

    struct SequenceFetcher {
        queues: Mutex<HashMap<String, Vec<(u16, String)>>>,
        calls: Mutex<Vec<String>>,
    }

    impl SequenceFetcher {
        fn new() -> Self {
            Self {
                queues: Mutex::new(HashMap::new()),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn push(&self, url: &str, status: u16, body: &str) {
            self.queues
                .lock()
                .unwrap()
                .entry(url.to_owned())
                .or_default()
                .push((status, body.to_owned()));
        }

        fn call_count(&self, url: &str) -> usize {
            self.calls
                .lock()
                .unwrap()
                .iter()
                .filter(|u| u.as_str() == url)
                .count()
        }
    }

    #[async_trait]
    impl Fetcher for SequenceFetcher {
        async fn fetch(&self, req: FetchRequest) -> bs_core::Result<FetchResponse> {
            self.calls.lock().unwrap().push(req.url.clone());
            let mut queues = self.queues.lock().unwrap();
            let (status, body) = queues
                .get_mut(&req.url)
                .and_then(|q| {
                    if q.is_empty() {
                        None
                    } else {
                        Some(q.remove(0))
                    }
                })
                .unwrap_or((404, String::new()));
            Ok(FetchResponse {
                url: req.url,
                status,
                content_type: "text/plain".to_owned(),
                charset: Some("utf-8".to_owned()),
                headers: Vec::new(),
                body: Bytes::from(body.into_bytes()),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[test]
    fn certspotter_dedup_wildcard_strip_and_scope_filter() {
        let json = r#"[
          {
            "dns_names": ["*.api.example.com", "API.EXAMPLE.COM.", "unrelated.other.org"],
            "not_before": "2025-01-01T00:00:00Z",
            "not_after": "2025-04-01T00:00:00Z",
            "issuer": {"friendly_name": "Let's Encrypt"}
          },
          {
            "dns_names": ["api.example.com", "cdn.example.com"],
            "not_before": "2025-03-01T00:00:00Z",
            "not_after": "2025-06-01T00:00:00Z",
            "issuer": {"friendly_name": "ZeroSSL"}
          }
        ]"#;
        let url = certspotter_url("example.com").unwrap();
        assert!(url.contains("include_subdomains=true"));
        assert!(url.contains("expand=dns_names"));
        let report = parse_certspotter_response("example.com", &url, json).unwrap();
        assert_eq!(report.raw_rows, 2);
        assert_eq!(
            report.subdomains,
            vec!["api.example.com", "cdn.example.com"]
        );
        let api = report
            .entries
            .iter()
            .find(|e| e.hostname == "api.example.com")
            .unwrap();
        assert_eq!(api.cert_count, 2);
        assert_eq!(api.first_seen.as_deref(), Some("2025-01-01T00:00:00Z"));
        assert_eq!(api.last_expires.as_deref(), Some("2025-06-01T00:00:00Z"));
        assert_eq!(api.issuer.as_deref(), Some("ZeroSSL"));
    }

    #[test]
    fn hackertarget_csv_dedup_wildcard_strip_and_scope_filter() {
        let csv = "\
API.example.com,93.184.216.34
*.api.example.com.,93.184.216.35
docs.example.com,93.184.216.36
evil.other.net,1.2.3.4
not a csv line
";
        let url = hackertarget_url("example.com").unwrap();
        assert!(url.contains("hostsearch/?q=example%2Ecom"));
        let report = parse_hackertarget_response("example.com", &url, csv).unwrap();
        assert_eq!(report.raw_rows, 4);
        assert_eq!(
            report.subdomains,
            vec!["api.example.com", "docs.example.com"]
        );
    }

    #[tokio::test]
    async fn crt_sh_retries_once_on_502_503_504() {
        let fetcher = SequenceFetcher::new();
        let crt_url = crt_sh_url("example.com").unwrap();
        fetcher.push(&crt_url, 503, "unavailable");
        fetcher.push(
            &crt_url,
            200,
            r#"[{"name_value":"*.blog.example.com","not_before":"2025-01-01","not_after":"2025-04-01"}]"#,
        );
        let report = lookup_subdomains(&fetcher, "example.com").await.unwrap();
        assert_eq!(report.subdomains, vec!["blog.example.com"]);
        assert_eq!(fetcher.call_count(&crt_url), 2);
    }

    #[tokio::test]
    async fn cascades_to_certspotter_when_crt_sh_fails() {
        let fetcher = SequenceFetcher::new();
        let crt_url = crt_sh_url("example.com").unwrap();
        let cs_url = certspotter_url("example.com").unwrap();
        fetcher.push(&crt_url, 502, "bad gateway");
        fetcher.push(&crt_url, 504, "gateway timeout");
        fetcher.push(
            &cs_url,
            200,
            r#"[{"dns_names":["app.example.com","*.staging.example.com"]}]"#,
        );
        let report = lookup_subdomains(&fetcher, "example.com").await.unwrap();
        assert_eq!(fetcher.call_count(&crt_url), 2);
        assert_eq!(fetcher.call_count(&cs_url), 1);
        assert_eq!(report.source_url, cs_url);
        assert_eq!(
            report.subdomains,
            vec!["app.example.com", "staging.example.com"]
        );
    }

    #[tokio::test]
    async fn cascades_to_hackertarget_when_crt_sh_empty_and_certspotter_fails() {
        let fetcher = SequenceFetcher::new();
        let crt_url = crt_sh_url("example.com").unwrap();
        let cs_url = certspotter_url("example.com").unwrap();
        let ht_url = hackertarget_url("example.com").unwrap();
        fetcher.push(&crt_url, 200, "[]");
        fetcher.push(&cs_url, 500, "server error");
        fetcher.push(&ht_url, 200, "mail.example.com,93.184.216.10\n");
        let report = lookup_subdomains(&fetcher, "example.com").await.unwrap();
        assert_eq!(fetcher.call_count(&crt_url), 1);
        assert_eq!(fetcher.call_count(&cs_url), 1);
        assert_eq!(fetcher.call_count(&ht_url), 1);
        assert_eq!(report.source_url, ht_url);
        assert_eq!(report.subdomains, vec!["mail.example.com"]);
    }

    #[tokio::test]
    async fn returns_error_when_all_three_sources_fail() {
        let fetcher = SequenceFetcher::new();
        let crt_url = crt_sh_url("example.com").unwrap();
        let cs_url = certspotter_url("example.com").unwrap();
        let ht_url = hackertarget_url("example.com").unwrap();
        fetcher.push(&crt_url, 503, "down");
        fetcher.push(&crt_url, 503, "down");
        fetcher.push(&cs_url, 500, "down");
        fetcher.push(&ht_url, 502, "down");
        let err = lookup_subdomains(&fetcher, "example.com")
            .await
            .unwrap_err();
        assert!(err.to_string().contains("503"));
    }
}

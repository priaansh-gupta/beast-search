#![forbid(unsafe_code)]
//! Zero-key public OSINT reconnaissance URL builders, response parsers,
//! and passive egress check descriptors.
//!
//! Strictly passive and read-only: zero mandatory API keys, zero active
//! probing or port scanning.

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{OsintError, Result};

/// Maximum response payload size accepted for curated `threat_feeds.toml` feeds (16 MiB).
pub const MAX_THREAT_FEED_BYTES: usize = 16 * 1024 * 1024;

/// RIPEstat public data API base URL.
pub const RIPESTAT_BASE_URL: &str = "https://stat.ripe.net/data";

/// URLScan public v1 API base URL.
pub const URLSCAN_BASE_URL: &str = "https://urlscan.io/api/v1";

/// XposedOrNot public v1 API base URL.
pub const XPOSEDORNOT_BASE_URL: &str = "https://api.xposedornot.com/v1";

/// BGPKIT public v3 API base URL.
pub const BGPKIT_BASE_URL: &str = "https://api.bgpkit.com/v3";

/// PeeringDB public REST API base URL.
pub const PEERINGDB_BASE_URL: &str = "https://www.peeringdb.com/api";

/// Internet Archive Wayback CDX search API base URL.
pub const WAYBACK_CDX_BASE_URL: &str = "https://web.archive.org/cdx/search/cdx";

/// Common Crawl index server base URL.
pub const COMMON_CRAWL_INDEX_BASE_URL: &str = "https://index.commoncrawl.org";

/// GLEIF public LEI records API base URL.
pub const GLEIF_LEI_BASE_URL: &str = "https://api.gleif.org/api/v1/lei-records";

/// OpenFEC public v1 API base URL (uses public `DEMO_KEY` when no key is supplied).
pub const OPENFEC_BASE_URL: &str = "https://api.open.fec.gov/v1";

/// FrameTrace public lookup API base URL.
pub const FRAMETRACE_BASE_URL: &str = "https://frametrace.org/api/v1";

/// Cloudflare passive egress trace endpoint (`MyIP` text key-value format).
pub const CLOUDFLARE_TRACE_URL: &str = "https://cloudflare.com/cdn-cgi/trace";

/// Passive `ipinfo.io` JSON egress descriptor endpoint.
pub const IPINFO_JSON_URL: &str = "https://ipinfo.io/json";

/// Public Cloudflare DNS-over-HTTPS JSON endpoint.
pub const CLOUDFLARE_DOH_EGRESS_URL: &str = "https://cloudflare-dns.com/dns-query";

fn encode_component(raw: &str) -> String {
    utf8_percent_encode(raw.trim(), NON_ALPHANUMERIC).to_string()
}

fn require_non_empty<'a>(raw: &'a str, label: &str) -> Result<&'a str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(OsintError::InvalidInput(format!("{label} cannot be empty")));
    }
    Ok(trimmed)
}

fn opt_string(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

// ---------------------------------------------------------------------------
// RIPEstat
// ---------------------------------------------------------------------------

/// Parsed summary from RIPEstat `network-info` endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RipeStatNetworkInfo {
    /// Originating Autonomous System Numbers (without `AS` prefix).
    pub asns: Vec<String>,
    /// Enclosing routed prefix (CIDR), if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
}

/// Builds the RIPEstat `network-info` lookup URL for an IP or prefix.
#[must_use]
pub fn ripestat_network_info_url(resource: &str) -> String {
    let encoded = encode_component(resource);
    format!("{RIPESTAT_BASE_URL}/network-info/data.json?resource={encoded}")
}

/// Builds the RIPEstat `as-overview` lookup URL for an ASN (e.g. `AS13335` or `13335`).
#[must_use]
pub fn ripestat_asn_overview_url(asn: &str) -> String {
    let encoded = encode_component(asn);
    format!("{RIPESTAT_BASE_URL}/as-overview/data.json?resource={encoded}")
}

/// Parses a RIPEstat `network-info` JSON payload.
pub fn parse_ripestat_network_info(body: &str) -> Result<RipeStatNetworkInfo> {
    let root: Value = serde_json::from_str(body)?;
    let data = root.get("data").unwrap_or(&Value::Null);
    let asns = data
        .get("asns")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    v.as_str()
                        .map(ToOwned::to_owned)
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    let prefix = opt_string(data, "prefix");
    Ok(RipeStatNetworkInfo { asns, prefix })
}

// ---------------------------------------------------------------------------
// URLScan
// ---------------------------------------------------------------------------

/// Single public search hit returned by URLScan `/api/v1/search/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UrlScanHit {
    /// Scan result UUID.
    pub id: String,
    /// Scanned page URL, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Scanned page domain, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Resolved IP address, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    /// Autonomous System identifier, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asn: Option<String>,
    /// HTTP status code reported by URLScan, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Scan timestamp (ISO-8601), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scanned_at: Option<String>,
    /// Permalink to the full URLScan report JSON.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_url: Option<String>,
}

/// Builds the public URLScan search URL (size clamped to `1..=100`).
#[must_use]
pub fn urlscan_search_url(query: &str, size: usize) -> String {
    let encoded = encode_component(query);
    let clamped = size.clamp(1, 100);
    format!("{URLSCAN_BASE_URL}/search/?q={encoded}&size={clamped}")
}

/// Parses a URLScan `/api/v1/search/` JSON payload.
pub fn parse_urlscan_search(body: &str) -> Result<Vec<UrlScanHit>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(items) = root.get("results").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut hits = Vec::with_capacity(items.len());
    for item in items {
        let Some(id) = opt_string(item, "_id") else {
            continue;
        };
        let page = item.get("page").unwrap_or(&Value::Null);
        let task = item.get("task").unwrap_or(&Value::Null);
        let status = page.get("status").and_then(|v| {
            v.as_str()
                .map(ToOwned::to_owned)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        });
        hits.push(UrlScanHit {
            id,
            url: opt_string(page, "url"),
            domain: opt_string(page, "domain"),
            ip: opt_string(page, "ip"),
            asn: opt_string(page, "asn"),
            status,
            scanned_at: opt_string(task, "time"),
            result_url: opt_string(item, "result"),
        });
    }
    Ok(hits)
}

// ---------------------------------------------------------------------------
// XposedOrNot
// ---------------------------------------------------------------------------

/// Summary of a zero-key XposedOrNot email breach lookup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XposedOrNotReport {
    /// Whether at least one public breach record matched.
    pub exposed: bool,
    /// List of breach names reported for the address.
    #[serde(default)]
    pub breaches: Vec<String>,
}

/// Builds the XposedOrNot email check URL.
pub fn xposedornot_check_email_url(email: &str) -> Result<String> {
    let clean = require_non_empty(email, "email")?;
    let encoded = encode_component(clean);
    Ok(format!("{XPOSEDORNOT_BASE_URL}/check-email/{encoded}"))
}

/// Parses an XposedOrNot `/v1/check-email/` JSON payload.
pub fn parse_xposedornot_response(body: &str) -> Result<XposedOrNotReport> {
    let root: Value = serde_json::from_str(body)?;
    if root.get("Error").is_some() {
        return Ok(XposedOrNotReport {
            exposed: false,
            breaches: Vec::new(),
        });
    }
    let mut breaches = Vec::new();
    if let Some(outer) = root.get("breaches").and_then(Value::as_array) {
        for entry in outer {
            if let Some(inner) = entry.as_array() {
                for name in inner.iter().filter_map(Value::as_str) {
                    let trimmed = name.trim();
                    if !trimmed.is_empty() && !breaches.contains(&trimmed.to_owned()) {
                        breaches.push(trimmed.to_owned());
                    }
                }
            } else if let Some(name) = entry.as_str() {
                let trimmed = name.trim();
                if !trimmed.is_empty() && !breaches.contains(&trimmed.to_owned()) {
                    breaches.push(trimmed.to_owned());
                }
            }
        }
    }
    Ok(XposedOrNotReport {
        exposed: !breaches.is_empty(),
        breaches,
    })
}

// ---------------------------------------------------------------------------
// BGPKIT
// ---------------------------------------------------------------------------

/// Prefix-to-ASN mapping record from BGPKIT v3 API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BgpkitPrefixRecord {
    /// Announced CIDR prefix, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    /// Origin ASN, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asn: Option<u32>,
    /// Organization / AS holder name, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Two-letter country code, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
}

/// Builds the BGPKIT v3 ASN search URL.
#[must_use]
pub fn bgpkit_asn_search_url(query: &str) -> String {
    let encoded = encode_component(query);
    format!("{BGPKIT_BASE_URL}/utils/asn?q={encoded}")
}

/// Builds the BGPKIT v3 prefix-to-AS lookup URL for an IP or prefix.
#[must_use]
pub fn bgpkit_pfx2as_url(ip_or_prefix: &str) -> String {
    let encoded = encode_component(ip_or_prefix);
    format!("{BGPKIT_BASE_URL}/utils/pfx2as?ip={encoded}")
}

/// Parses a BGPKIT v3 `pfx2as` JSON response.
pub fn parse_bgpkit_pfx2as(body: &str) -> Result<Vec<BgpkitPrefixRecord>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(items) = root.get("data").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let asn = item
            .get("asn")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok());
        out.push(BgpkitPrefixRecord {
            prefix: opt_string(item, "prefix"),
            asn,
            name: opt_string(item, "name"),
            country: opt_string(item, "country"),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// PeeringDB
// ---------------------------------------------------------------------------

/// Network record returned by PeeringDB `/api/net?asn=<asn>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeeringDbNetwork {
    /// PeeringDB internal network ID, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    /// Autonomous System Number.
    pub asn: u32,
    /// Network display name.
    pub name: String,
    /// Alternate name(s), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aka: Option<String>,
    /// Organization website URL, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    /// Network type classification (e.g. `Content`, `NSP`), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info_type: Option<String>,
    /// General peering policy (e.g. `Open`, `Selective`), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_general: Option<String>,
}

/// Builds the PeeringDB network lookup URL for `asn`.
#[must_use]
pub fn peeringdb_net_by_asn_url(asn: u32) -> String {
    format!("{PEERINGDB_BASE_URL}/net?asn={asn}")
}

/// Parses a PeeringDB `/api/net` JSON response.
pub fn parse_peeringdb_net(body: &str) -> Result<Vec<PeeringDbNetwork>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(items) = root.get("data").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(asn) = item
            .get("asn")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
        else {
            continue;
        };
        let name = opt_string(item, "name").unwrap_or_default();
        out.push(PeeringDbNetwork {
            id: item.get("id").and_then(Value::as_u64),
            asn,
            name,
            aka: opt_string(item, "aka"),
            website: opt_string(item, "website"),
            info_type: opt_string(item, "info_type"),
            policy_general: opt_string(item, "policy_general"),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Wayback CDX
// ---------------------------------------------------------------------------

/// Archived capture metadata row from the Wayback CDX API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaybackSnapshot {
    /// Capture timestamp (`YYYYMMDDhhmmss`).
    pub timestamp: String,
    /// Original archived URL.
    pub original: String,
    /// Reported MIME type, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mimetype: Option<String>,
    /// HTTP status code string, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statuscode: Option<String>,
    /// Content digest, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}

/// Builds a Wayback CDX JSON query URL (limit clamped to `1..=500`).
#[must_use]
pub fn wayback_cdx_url(target_url: &str, limit: usize) -> String {
    let encoded = encode_component(target_url);
    let clamped = limit.clamp(1, 500);
    format!(
        "{WAYBACK_CDX_BASE_URL}?url={encoded}&output=json&fl=timestamp,original,mimetype,statuscode,digest&limit={clamped}&collapse=digest"
    )
}

/// Parses a Wayback CDX JSON array-of-arrays payload (skipping the header row).
pub fn parse_wayback_cdx_json(body: &str) -> Result<Vec<WaybackSnapshot>> {
    let rows: Vec<Vec<String>> = serde_json::from_str(body)?;
    let mut out = Vec::new();
    for (idx, row) in rows.into_iter().enumerate() {
        if row.len() < 2 {
            continue;
        }
        if idx == 0 && row[0].eq_ignore_ascii_case("timestamp") {
            continue;
        }
        out.push(WaybackSnapshot {
            timestamp: row[0].clone(),
            original: row[1].clone(),
            mimetype: row.get(2).filter(|s| !s.is_empty()).cloned(),
            statuscode: row.get(3).filter(|s| !s.is_empty()).cloned(),
            digest: row.get(4).filter(|s| !s.is_empty()).cloned(),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Common Crawl
// ---------------------------------------------------------------------------

/// Capture metadata record parsed from Common Crawl index NDJSON output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommonCrawlRecord {
    /// Captured URL.
    pub url: String,
    /// Capture timestamp (`YYYYMMDDhhmmss`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    /// MIME type, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    /// HTTP status code string, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Content digest, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    /// WARC archive filename path, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
}

/// Builds a Common Crawl index query URL (e.g. collection `"CC-MAIN-2025-05"`).
#[must_use]
pub fn common_crawl_index_url(collection: &str, target_url: &str, limit: usize) -> String {
    let col = collection.trim();
    let encoded_col = utf8_percent_encode(col, NON_ALPHANUMERIC);
    let encoded_url = encode_component(target_url);
    let clamped = limit.clamp(1, 500);
    format!(
        "{COMMON_CRAWL_INDEX_BASE_URL}/{encoded_col}-index?url={encoded_url}&output=json&limit={clamped}"
    )
}

/// Parses Common Crawl index newline-delimited JSON (NDJSON) records.
pub fn parse_common_crawl_cdxj(body: &str) -> Result<Vec<CommonCrawlRecord>> {
    let mut out = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(trimmed)?;
        let Some(url) = opt_string(&v, "url") else {
            continue;
        };
        out.push(CommonCrawlRecord {
            url,
            timestamp: opt_string(&v, "timestamp"),
            mime: opt_string(&v, "mime"),
            status: opt_string(&v, "status"),
            digest: opt_string(&v, "digest"),
            filename: opt_string(&v, "filename"),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// GLEIF LEI
// ---------------------------------------------------------------------------

/// Legal Entity Identifier (LEI) summary parsed from the GLEIF public API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GleifLeiRecord {
    /// 20-character ISO 17442 LEI code.
    pub lei: String,
    /// Legal entity name, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_name: Option<String>,
    /// Legal jurisdiction code (e.g. `US-DE`), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
    /// Entity status (e.g. `ACTIVE`), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_status: Option<String>,
    /// LEI registration status (e.g. `ISSUED`), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_status: Option<String>,
    /// Initial registration date (ISO-8601), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_registration_date: Option<String>,
    /// Next renewal date (ISO-8601), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_renewal_date: Option<String>,
}

/// Builds the GLEIF LEI record lookup URL for a 20-character LEI code.
pub fn gleif_lei_url(lei: &str) -> Result<String> {
    let clean = require_non_empty(lei, "LEI")?.to_ascii_uppercase();
    if clean.len() != 20
        || !clean.bytes().all(|b| b.is_ascii_alphanumeric())
        || !clean.bytes().skip(18).all(|b| b.is_ascii_digit())
    {
        return Err(OsintError::InvalidInput(format!(
            "invalid LEI `{lei}` (expected 18 alphanumeric chars + 2 check digits)"
        )));
    }
    Ok(format!("{GLEIF_LEI_BASE_URL}/{clean}"))
}

/// Builds the GLEIF legal-name search URL (page size clamped to `1..=100`).
#[must_use]
pub fn gleif_search_name_url(name: &str, page_size: usize) -> String {
    let encoded = encode_component(name);
    let clamped = page_size.clamp(1, 100);
    format!("{GLEIF_LEI_BASE_URL}?filter[entity.legalName]={encoded}&page[size]={clamped}")
}

/// Parses a GLEIF `/api/v1/lei-records` JSON response (single record or array).
pub fn parse_gleif_lei_response(body: &str) -> Result<Vec<GleifLeiRecord>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(data) = root.get("data") else {
        return Ok(Vec::new());
    };
    let nodes: Vec<&Value> = if let Some(arr) = data.as_array() {
        arr.iter().collect()
    } else if data.is_object() {
        vec![data]
    } else {
        return Ok(Vec::new());
    };

    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        let attrs = node.get("attributes").unwrap_or(&Value::Null);
        let Some(lei) = opt_string(attrs, "lei").or_else(|| opt_string(node, "id")) else {
            continue;
        };
        let entity = attrs.get("entity").unwrap_or(&Value::Null);
        let legal_name = entity
            .get("legalName")
            .and_then(|ln| opt_string(ln, "name"));
        let registration = attrs.get("registration").unwrap_or(&Value::Null);
        out.push(GleifLeiRecord {
            lei: lei.to_ascii_uppercase(),
            legal_name,
            jurisdiction: opt_string(entity, "jurisdiction"),
            entity_status: opt_string(entity, "status"),
            registration_status: opt_string(registration, "status"),
            initial_registration_date: opt_string(registration, "initialRegistrationDate"),
            next_renewal_date: opt_string(registration, "nextRenewalDate"),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// OpenFEC
// ---------------------------------------------------------------------------

/// Committee record parsed from the OpenFEC public `/v1/committees/` endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenFecCommittee {
    /// FEC committee identifier (e.g. `C00123456`).
    pub committee_id: String,
    /// Registered committee name.
    pub name: String,
    /// Full party label, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party_full: Option<String>,
    /// Committee type description, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committee_type_full: Option<String>,
    /// Two-letter US state code, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Treasurer name, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub treasurer_name: Option<String>,
}

/// Builds a zero-key OpenFEC committee search URL using the public `DEMO_KEY`.
#[must_use]
pub fn openfec_committee_search_url(query: &str, per_page: usize) -> String {
    let encoded = encode_component(query);
    let clamped = per_page.clamp(1, 100);
    format!("{OPENFEC_BASE_URL}/committees/?q={encoded}&per_page={clamped}&api_key=DEMO_KEY")
}

/// Parses an OpenFEC `/v1/committees/` JSON response.
pub fn parse_openfec_committees(body: &str) -> Result<Vec<OpenFecCommittee>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(items) = root.get("results").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(committee_id) = opt_string(item, "committee_id") else {
            continue;
        };
        let name = opt_string(item, "name").unwrap_or_default();
        out.push(OpenFecCommittee {
            committee_id,
            name,
            party_full: opt_string(item, "party_full"),
            committee_type_full: opt_string(item, "committee_type_full"),
            state: opt_string(item, "state"),
            treasurer_name: opt_string(item, "treasurer_name"),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// FrameTrace
// ---------------------------------------------------------------------------

/// Media/frame provenance metadata record parsed from FrameTrace responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameTraceRecord {
    /// Record identifier.
    pub id: String,
    /// Reference URL, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Human-readable title, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Timestamp string, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    /// Media type classification, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    /// Originating source label, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// Builds the FrameTrace passive metadata lookup URL.
#[must_use]
pub fn frametrace_lookup_url(query: &str) -> String {
    let encoded = encode_component(query);
    format!("{FRAMETRACE_BASE_URL}/lookup?q={encoded}")
}

/// Parses a FrameTrace JSON response (object with `results` array or top-level array).
pub fn parse_frametrace_response(body: &str) -> Result<Vec<FrameTraceRecord>> {
    let root: Value = serde_json::from_str(body)?;
    let items: &[Value] = if let Some(arr) = root.as_array() {
        arr.as_slice()
    } else if let Some(arr) = root.get("results").and_then(Value::as_array) {
        arr.as_slice()
    } else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(id) = opt_string(item, "id") else {
            continue;
        };
        out.push(FrameTraceRecord {
            id,
            url: opt_string(item, "url"),
            title: opt_string(item, "title"),
            timestamp: opt_string(item, "timestamp"),
            media_type: opt_string(item, "media_type"),
            source: opt_string(item, "source"),
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Passive MyIP / DoH egress check descriptors
// ---------------------------------------------------------------------------

/// Kind of passive egress verification check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassiveEgressCheckKind {
    /// Passive public egress IP echo endpoint.
    MyIp,
    /// Passive DNS-over-HTTPS resolver endpoint.
    Doh,
}

/// Declarative descriptor for a passive `MyIP` or DoH egress check.
///
/// Always strictly passive (`passive_only = true`), read-only, and zero-key
/// (`requires_api_key = false`). Zero active probing or port scanning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassiveEgressCheckDescriptor {
    /// Human-readable check name.
    pub name: String,
    /// Check category (`my_ip` or `doh`).
    pub kind: PassiveEgressCheckKind,
    /// Target HTTPS endpoint URL.
    pub endpoint_url: String,
    /// HTTP method (`GET`).
    pub method: String,
    /// Expected `Accept` header value.
    pub accepts: String,
    /// Always `true` — guarantees zero active probing/scanning.
    pub passive_only: bool,
    /// Always `false` — requires zero mandatory API keys.
    pub requires_api_key: bool,
    /// Brief description of the passive check purpose.
    pub description: String,
}

/// Returns the built-in passive `MyIP` and DoH egress check descriptors.
#[must_use]
pub fn passive_egress_descriptors() -> Vec<PassiveEgressCheckDescriptor> {
    vec![
        PassiveEgressCheckDescriptor {
            name: "cloudflare-trace".to_owned(),
            kind: PassiveEgressCheckKind::MyIp,
            endpoint_url: CLOUDFLARE_TRACE_URL.to_owned(),
            method: "GET".to_owned(),
            accepts: "text/plain".to_owned(),
            passive_only: true,
            requires_api_key: false,
            description: "Passive Cloudflare egress IP, PoP, and country trace.".to_owned(),
        },
        PassiveEgressCheckDescriptor {
            name: "ipinfo-json".to_owned(),
            kind: PassiveEgressCheckKind::MyIp,
            endpoint_url: IPINFO_JSON_URL.to_owned(),
            method: "GET".to_owned(),
            accepts: "application/json".to_owned(),
            passive_only: true,
            requires_api_key: false,
            description: "Passive public egress IP metadata lookup via ipinfo.io.".to_owned(),
        },
        PassiveEgressCheckDescriptor {
            name: "cloudflare-doh".to_owned(),
            kind: PassiveEgressCheckKind::Doh,
            endpoint_url: CLOUDFLARE_DOH_EGRESS_URL.to_owned(),
            method: "GET".to_owned(),
            accepts: "application/dns-json".to_owned(),
            passive_only: true,
            requires_api_key: false,
            description: "Passive DNS-over-HTTPS JSON resolution check via Cloudflare.".to_owned(),
        },
    ]
}

/// Parsed fields from a passive Cloudflare `/cdn-cgi/trace` response.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EgressTraceInfo {
    /// Observed egress IP address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    /// Two-letter ISO country code (`loc`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loc: Option<String>,
    /// Cloudflare PoP IATA code (`colo`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colo: Option<String>,
    /// WARP status (`on`, `off`, `plus`), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warp: Option<String>,
    /// Negotiated TLS version (`tls`), if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<String>,
}

/// Parses a passive Cloudflare `cdn-cgi/trace` key=value text payload.
#[must_use]
pub fn parse_cloudflare_trace(body: &str) -> EgressTraceInfo {
    let mut info = EgressTraceInfo::default();
    for line in body.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let val = value.trim();
        if val.is_empty() {
            continue;
        }
        match key.trim() {
            "ip" => info.ip = Some(val.to_owned()),
            "loc" => info.loc = Some(val.to_owned()),
            "colo" => info.colo = Some(val.to_owned()),
            "warp" => info.warp = Some(val.to_owned()),
            "tls" => info.tls = Some(val.to_owned()),
            _ => {}
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_threat_feed_bytes_is_16_mib() {
        assert_eq!(MAX_THREAT_FEED_BYTES, 16 * 1024 * 1024);
    }

    #[test]
    fn parses_ripestat_and_builds_urls() {
        assert_eq!(
            ripestat_network_info_url("198.51.100.1"),
            "https://stat.ripe.net/data/network-info/data.json?resource=198%2E51%2E100%2E1"
        );
        assert!(ripestat_asn_overview_url("AS13335").contains("as-overview/data.json"));
        let fixture = r#"{"status":"ok","data":{"asns":["13335"],"prefix":"198.51.100.0/24"}}"#;
        let parsed = parse_ripestat_network_info(fixture).unwrap();
        assert_eq!(parsed.asns, vec!["13335"]);
        assert_eq!(parsed.prefix.as_deref(), Some("198.51.100.0/24"));
    }

    #[test]
    fn parses_urlscan_fixture() {
        assert!(urlscan_search_url("domain:example.com", 999).ends_with("&size=100"));
        let fixture = r#"{
            "results": [{
                "_id": "scan-001",
                "page": {"url": "https://example.com/", "domain": "example.com", "ip": "93.184.216.34", "asn": "AS15133", "status": "200"},
                "task": {"time": "2026-12-01T00:00:00Z"},
                "result": "https://urlscan.io/api/v1/result/scan-001/"
            }]
        }"#;
        let hits = parse_urlscan_search(fixture).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].domain.as_deref(), Some("example.com"));
        assert_eq!(hits[0].status.as_deref(), Some("200"));
    }

    #[test]
    fn parses_xposedornot_found_and_not_found() {
        assert!(
            xposedornot_check_email_url("alice@example.com")
                .unwrap()
                .contains("alice%40example%2Ecom")
        );
        assert!(xposedornot_check_email_url("  ").is_err());

        let found =
            parse_xposedornot_response(r#"{"breaches":[["Adobe","ExampleBreach"]]}"#).unwrap();
        assert!(found.exposed);
        assert_eq!(found.breaches, vec!["Adobe", "ExampleBreach"]);

        let clean = parse_xposedornot_response(r#"{"Error":"Not found"}"#).unwrap();
        assert!(!clean.exposed);
        assert!(clean.breaches.is_empty());
    }

    #[test]
    fn parses_bgpkit_and_peeringdb_fixtures() {
        assert!(bgpkit_asn_search_url("cloudflare").contains("/utils/asn?q=cloudflare"));
        assert!(bgpkit_pfx2as_url("198.51.100.1").contains("/utils/pfx2as?ip="));
        let bgp = parse_bgpkit_pfx2as(
            r#"{"data":[{"prefix":"198.51.100.0/24","asn":64496,"name":"TESTNET","country":"US"}]}"#,
        )
        .unwrap();
        assert_eq!(bgp.len(), 1);
        assert_eq!(bgp[0].asn, Some(64496));

        assert_eq!(
            peeringdb_net_by_asn_url(13335),
            "https://www.peeringdb.com/api/net?asn=13335"
        );
        let pdb = parse_peeringdb_net(
            r#"{"data":[{"id":42,"asn":13335,"name":"ExampleNet","policy_general":"Open"}]}"#,
        )
        .unwrap();
        assert_eq!(pdb.len(), 1);
        assert_eq!(pdb[0].id, Some(42));
        assert_eq!(pdb[0].policy_general.as_deref(), Some("Open"));
    }

    #[test]
    fn parses_wayback_and_common_crawl_fixtures() {
        assert!(wayback_cdx_url("https://example.com", 50).contains("output=json"));
        let wb = parse_wayback_cdx_json(
            r#"[
                ["timestamp","original","mimetype","statuscode","digest"],
                ["20250101120000","https://example.com/","text/html","200","ABC123"]
            ]"#,
        )
        .unwrap();
        assert_eq!(wb.len(), 1);
        assert_eq!(wb[0].statuscode.as_deref(), Some("200"));

        assert!(
            common_crawl_index_url("CC-MAIN-2025-05", "example.com/*", 10)
                .contains("CC%2DMAIN%2D2025%2D05-index")
        );
        let cc = parse_common_crawl_cdxj(
            "{\"url\":\"https://example.com/\",\"timestamp\":\"20250101000000\",\"mime\":\"text/html\",\"status\":\"200\",\"digest\":\"XYZ\"}\n",
        )
        .unwrap();
        assert_eq!(cc.len(), 1);
        assert_eq!(cc[0].digest.as_deref(), Some("XYZ"));
    }

    #[test]
    fn parses_gleif_openfec_and_frametrace_fixtures() {
        let lei_url = gleif_lei_url("5493001KJTIIGC8Y1R12").unwrap();
        assert_eq!(
            lei_url,
            "https://api.gleif.org/api/v1/lei-records/5493001KJTIIGC8Y1R12"
        );
        assert!(gleif_lei_url("short").is_err());
        assert!(gleif_search_name_url("Example Corp", 5).contains("filter[entity.legalName]="));

        let gleif_fixture = r#"{
            "data": {
                "id": "5493001KJTIIGC8Y1R12",
                "attributes": {
                    "lei": "5493001KJTIIGC8Y1R12",
                    "entity": {"legalName": {"name": "Example Holdings LLC"}, "jurisdiction": "US-DE", "status": "ACTIVE"},
                    "registration": {"status": "ISSUED", "initialRegistrationDate": "2020-01-01T00:00:00Z"}
                }
            }
        }"#;
        let gleif = parse_gleif_lei_response(gleif_fixture).unwrap();
        assert_eq!(gleif.len(), 1);
        assert_eq!(gleif[0].legal_name.as_deref(), Some("Example Holdings LLC"));

        assert!(openfec_committee_search_url("example", 10).contains("api_key=DEMO_KEY"));
        let fec = parse_openfec_committees(
            r#"{"results":[{"committee_id":"C00999999","name":"EXAMPLE PAC","state":"DC"}]}"#,
        )
        .unwrap();
        assert_eq!(fec.len(), 1);
        assert_eq!(fec[0].committee_id, "C00999999");

        assert!(frametrace_lookup_url("sample").contains("/lookup?q=sample"));
        let ft = parse_frametrace_response(
            r#"{"results":[{"id":"ft-1","title":"Clip","media_type":"video","source":"archive"}]}"#,
        )
        .unwrap();
        assert_eq!(ft.len(), 1);
        assert_eq!(ft[0].id, "ft-1");
    }

    #[test]
    fn passive_egress_descriptors_are_strictly_passive_and_zero_key() {
        let descriptors = passive_egress_descriptors();
        assert!(descriptors.len() >= 3);
        assert!(
            descriptors
                .iter()
                .all(|d| d.passive_only && !d.requires_api_key)
        );
        assert!(
            descriptors
                .iter()
                .any(|d| d.kind == PassiveEgressCheckKind::MyIp)
        );
        assert!(
            descriptors
                .iter()
                .any(|d| d.kind == PassiveEgressCheckKind::Doh)
        );

        let trace = parse_cloudflare_trace(
            "fl=123f45\nip=198.51.100.7\nloc=US\ncolo=SJC\nwarp=off\ntls=TLSv1.3\n",
        );
        assert_eq!(trace.ip.as_deref(), Some("198.51.100.7"));
        assert_eq!(trace.loc.as_deref(), Some("US"));
        assert_eq!(trace.colo.as_deref(), Some("SJC"));
        assert_eq!(trace.warp.as_deref(), Some("off"));
        assert_eq!(trace.tls.as_deref(), Some("TLSv1.3"));
    }
}

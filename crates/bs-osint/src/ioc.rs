#![forbid(unsafe_code)]
//! Public Threat-Intel Indicator of Compromise (IOC) feeds and lookups.
//!
//! Queries the zero-API-key CC0 TweetFeed v1 API (`https://api.tweetfeed.live/v1/{window}`)
//! supporting `today`, `week`, `month`, and `year` windows. Because the `year` window
//! redirects to a raw CSV feed, response parsing transparently supports both JSON arrays
//! and RFC-4180 CSV rows.

use std::fmt;
use std::net::IpAddr;
use std::str::FromStr;

use bs_core::{FetchRequest, Fetcher};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use url::Url;

use crate::error::{OsintError, Result};

/// Base endpoint for the public CC0 TweetFeed v1 API.
pub const TWEETFEED_BASE_URL: &str = "https://api.tweetfeed.live/v1";

/// Maximum response payload size accepted for IOC feeds (16 MiB).
const MAX_FEED_BYTES: usize = 16 * 1024 * 1024;

/// Time window supported by the TweetFeed v1 API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IocWindow {
    /// Current UTC calendar day.
    Today,
    /// Trailing 7 days.
    Week,
    /// Trailing 30 days.
    Month,
    /// Trailing 365 days (served via redirect to raw CSV).
    Year,
}

impl IocWindow {
    /// Returns the lowercase path segment expected by the API.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }
}

impl fmt::Display for IocWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for IocWindow {
    type Err = OsintError;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "today" => Ok(Self::Today),
            "week" => Ok(Self::Week),
            "month" => Ok(Self::Month),
            "year" => Ok(Self::Year),
            other => Err(OsintError::InvalidInput(format!(
                "invalid IOC window `{other}` (expected today, week, month, or year)"
            ))),
        }
    }
}

/// Indicator of Compromise (IOC) classification.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum IocType {
    /// Full malicious or suspicious URL.
    Url,
    /// Domain name.
    Domain,
    /// IPv4 or IPv6 address.
    Ip,
    /// SHA-256 file digest (64 hex characters).
    Sha256,
    /// MD5 file digest (32 hex characters).
    Md5,
    /// Any other indicator type reported by an upstream feed.
    Other(String),
}

impl IocType {
    /// Parses a raw feed type label into a normalized [`IocType`].
    #[must_use]
    pub fn from_raw(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "url" => Self::Url,
            "domain" => Self::Domain,
            "ip" => Self::Ip,
            "sha256" => Self::Sha256,
            "md5" => Self::Md5,
            other => Self::Other(other.to_owned()),
        }
    }

    /// Returns the lowercase wire representation of this IOC type.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Url => "url",
            Self::Domain => "domain",
            Self::Ip => "ip",
            Self::Sha256 => "sha256",
            Self::Md5 => "md5",
            Self::Other(s) => s.as_str(),
        }
    }
}

impl fmt::Display for IocType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for IocType {
    type Err = OsintError;

    fn from_str(s: &str) -> Result<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(OsintError::InvalidInput(
                "IOC type filter cannot be empty".to_owned(),
            ));
        }
        Ok(Self::from_raw(trimmed))
    }
}

impl Serialize for IocType {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for IocType {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(Self::from_raw(&raw))
    }
}

/// Raw JSON object shape returned by `GET /v1/{window}`.
#[derive(Debug, Clone, Deserialize)]
struct RawTweetFeedRow {
    #[serde(default)]
    date: String,
    #[serde(default)]
    user: String,
    #[serde(default, rename = "type")]
    ioc_type: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    tweet: Option<String>,
}

/// Normalized Indicator of Compromise entry from a public threat-intel feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IocEntry {
    /// UTC timestamp reported by the feed (e.g. `2026-12-19 00:00:39`).
    pub date: String,
    /// Reporter handle or feed contributor.
    pub user: String,
    /// Indicator classification (`url`, `domain`, `ip`, `sha256`, `md5`, or other).
    #[serde(rename = "type")]
    pub ioc_type: IocType,
    /// Indicator value (with HTML-escaped `&amp;` unescaped for URLs).
    pub value: String,
    /// Associated tags (e.g. `#phishing`).
    #[serde(default)]
    pub tags: Vec<String>,
    /// Optional source post URL.
    #[serde(default)]
    pub tweet: Option<String>,
}

/// Result of fetching and optionally filtering an IOC feed window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IocFeedReport {
    /// Time window queried.
    pub window: IocWindow,
    /// Feed URL requested.
    pub source_url: String,
    /// Total parsed rows before applying type filtering or `limit`.
    pub raw_count: usize,
    /// Optional IOC type filter applied to `entries`.
    pub ioc_type_filter: Option<IocType>,
    /// Whether the upstream API indicated truncation via `X-Result-Truncated: true`.
    pub truncated: bool,
    /// Returned IOC entries after filtering and truncation.
    pub entries: Vec<IocEntry>,
}

/// Result of checking a single URL, IP address, or file hash against an IOC window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IocCheckResult {
    /// Raw query string supplied by the caller.
    pub query: String,
    /// Refanged/canonicalized query value used for matching.
    pub normalized_query: String,
    /// Time window checked.
    pub window: IocWindow,
    /// Feed URL requested.
    pub source_url: String,
    /// `true` if at least one indicator in the feed matched the query.
    pub matched: bool,
    /// All matching feed entries.
    pub matches: Vec<IocEntry>,
}

/// Builds the TweetFeed v1 endpoint URL for `window`.
#[must_use]
pub fn tweetfeed_url(window: IocWindow) -> String {
    format!("{TWEETFEED_BASE_URL}/{}", window.as_str())
}

/// Unescapes the common HTML ampersand entity seen in raw URL feed entries.
fn unescape_feed_value(raw: &str, ioc_type: &IocType) -> String {
    let trimmed = raw.trim();
    if *ioc_type == IocType::Url && trimmed.contains("&amp;") {
        trimmed.replace("&amp;", "&")
    } else {
        trimmed.to_owned()
    }
}

/// Refangs common indicator defanging notations (`hxxp`, `hxxp[s]`, `h**p`, `[.]`, `(.)`, `{.}`, `[dot]`, `[:]`, `[://]`).
fn refang(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|&c| !matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}'))
        .collect();
    let mut s = cleaned;
    if s.get(..10)
        .is_some_and(|p| p.eq_ignore_ascii_case("hxxp[s]://"))
    {
        s.replace_range(..10, "https://");
    } else if s
        .get(..11)
        .is_some_and(|p| p.eq_ignore_ascii_case("hxxps[:]//"))
    {
        s.replace_range(..11, "https://");
    } else if s
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("hxxps://") || p.eq_ignore_ascii_case("h**ps://"))
    {
        s.replace_range(..8, "https://");
    } else if s
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("hxxp://") || p.eq_ignore_ascii_case("h**p://"))
    {
        s.replace_range(..7, "http://");
    }
    let out = s
        .replace("[://]", "://")
        .replace("(://)", "://")
        .replace("[:]//", "://")
        .replace("[.]", ".")
        .replace("(.)", ".")
        .replace("{.}", ".")
        .replace("[dot]", ".")
        .replace("(dot)", ".")
        .replace("[DOT]", ".")
        .replace("(DOT)", ".")
        .replace("[:]", ":");
    if out
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("hxxps://"))
    {
        format!("https://{}", &out[8..])
    } else if out
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("hxxp://"))
    {
        format!("http://{}", &out[7..])
    } else {
        out
    }
}

/// Normalizes a URL for comparison (refangs defanged forms, lowercases scheme/host,
/// strips trailing slash when the path is empty or `/`).
#[must_use]
pub fn normalize_ioc_url(raw: &str) -> Option<String> {
    let refanged = refang(raw).replace("&amp;", "&");
    if refanged.is_empty() {
        return None;
    }
    if let Ok(parsed) = Url::parse(&refanged) {
        if !matches!(parsed.scheme(), "http" | "https") {
            return None;
        }
        let mut normalized = parsed.to_string();
        if parsed.path() == "/" && parsed.query().is_none() && parsed.fragment().is_none() {
            normalized = normalized.trim_end_matches('/').to_owned();
        }
        Some(normalized)
    } else {
        None
    }
}

/// Normalizes and validates an IPv4 or IPv6 address (refanging `[.]`/`[:]`,
/// handling optional IPv6 brackets `[...]` and `%zone_id` suffixes).
#[must_use]
pub fn normalize_ioc_ip(raw: &str) -> Option<String> {
    let refanged = refang(raw);
    let addr: IpAddr = bs_core::ssrf::parse_ip_str(&refanged)?;
    Some(addr.to_string())
}

/// Normalizes and validates a hexadecimal file hash (MD5, SHA-1, SHA-256, or SHA-512).
#[must_use]
pub fn normalize_ioc_hash(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let valid_len = matches!(trimmed.len(), 32 | 40 | 64 | 128);
    if !valid_len || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(trimmed)
}

/// Parses a JSON array returned by `GET /v1/{window}`.
pub fn parse_tweetfeed_json(json: &str) -> Result<Vec<IocEntry>> {
    let rows: Vec<RawTweetFeedRow> = serde_json::from_str(json)?;
    let entries = rows
        .into_iter()
        .filter(|row| !row.value.trim().is_empty())
        .map(|row| {
            let ioc_type = IocType::from_raw(&row.ioc_type);
            let value = unescape_feed_value(&row.value, &ioc_type);
            let tags = row
                .tags
                .into_iter()
                .map(|t| t.trim().to_owned())
                .filter(|t| !t.is_empty())
                .collect();
            let tweet = row
                .tweet
                .map(|t| t.trim().to_owned())
                .filter(|t| !t.is_empty());
            IocEntry {
                date: row.date.trim().to_owned(),
                user: row.user.trim().to_owned(),
                ioc_type,
                value,
                tags,
                tweet,
            }
        })
        .collect();
    Ok(entries)
}

/// Parses an RFC-4180 CSV document into logical rows, preserving quoted commas,
/// doubled quotes (`""`), and embedded newlines (`\n` / `\r\n`).
fn parse_csv_records(csv: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = csv.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    field.push('"');
                    let _ = chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                row.push(std::mem::take(&mut field));
            }
            '\r' if !in_quotes => {
                if chars.peek() == Some(&'\n') {
                    let _ = chars.next();
                }
                row.push(std::mem::take(&mut field));
                if row.iter().any(|c| !c.trim().is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            '\n' if !in_quotes => {
                row.push(std::mem::take(&mut field));
                if row.iter().any(|c| !c.trim().is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            _ => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|c| !c.trim().is_empty()) {
            rows.push(row);
        }
    }
    rows
}

/// Parses a raw TweetFeed CSV feed (`date,user,type,value,tags,tweet`).
#[must_use]
pub fn parse_tweetfeed_csv(csv: &str) -> Vec<IocEntry> {
    let mut entries = Vec::new();
    let cleaned = csv.strip_prefix('\u{feff}').unwrap_or(csv);
    for (idx, cols) in parse_csv_records(cleaned).into_iter().enumerate() {
        if cols.len() < 4 {
            continue;
        }
        if idx == 0
            && cols[0].trim().eq_ignore_ascii_case("date")
            && cols[2].trim().eq_ignore_ascii_case("type")
        {
            continue;
        }
        let ioc_type = IocType::from_raw(&cols[2]);
        let value = unescape_feed_value(&cols[3], &ioc_type);
        if value.is_empty() {
            continue;
        }
        let tags = cols
            .get(4)
            .map(|raw| {
                raw.split_whitespace()
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let tweet = cols
            .get(5)
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty());

        entries.push(IocEntry {
            date: cols[0].trim().to_owned(),
            user: cols[1].trim().to_owned(),
            ioc_type,
            value,
            tags,
            tweet,
        });
    }
    entries
}

/// Parses a TweetFeed response body, transparently handling JSON arrays and raw CSV.
pub fn parse_tweetfeed_body(body: &str) -> Result<Vec<IocEntry>> {
    let trimmed = body.trim_start_matches('\u{feff}').trim_start();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    if trimmed.starts_with('[') {
        parse_tweetfeed_json(trimmed)
    } else {
        Ok(parse_tweetfeed_csv(trimmed))
    }
}

/// Filters `entries` by optional `ioc_type` and truncates to optional `limit`.
#[must_use]
pub fn filter_iocs(
    entries: Vec<IocEntry>,
    ioc_type: Option<&IocType>,
    limit: Option<usize>,
) -> Vec<IocEntry> {
    let iter = entries
        .into_iter()
        .filter(|entry| ioc_type.is_none_or(|wanted| &entry.ioc_type == wanted));
    match limit {
        Some(n) => iter.take(n).collect(),
        None => iter.collect(),
    }
}

/// Finds entries matching `query_url` either by normalized URL or exact host match
/// against flagged domain indicators.
#[must_use]
pub fn match_url(entries: &[IocEntry], query_url: &str) -> Vec<IocEntry> {
    let Some(normalized) = normalize_ioc_url(query_url) else {
        return Vec::new();
    };
    let query_host = Url::parse(&normalized)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()));

    entries
        .iter()
        .filter(|entry| match entry.ioc_type {
            IocType::Url => normalize_ioc_url(&entry.value).as_deref() == Some(normalized.as_str()),
            IocType::Domain => {
                let entry_domain = refang(&entry.value)
                    .trim_end_matches('.')
                    .to_ascii_lowercase();
                query_host.as_deref() == Some(entry_domain.as_str())
            }
            _ => false,
        })
        .cloned()
        .collect()
}

/// Finds IP indicator entries matching `ip` after normalization.
#[must_use]
pub fn match_ip(entries: &[IocEntry], ip: &str) -> Vec<IocEntry> {
    let Some(normalized) = normalize_ioc_ip(ip) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter(|entry| {
            entry.ioc_type == IocType::Ip
                && normalize_ioc_ip(&entry.value).as_deref() == Some(normalized.as_str())
        })
        .cloned()
        .collect()
}

/// Finds hash indicator entries matching `hash` (case-insensitive exact match).
#[must_use]
pub fn match_hash(entries: &[IocEntry], hash: &str) -> Vec<IocEntry> {
    let Some(normalized) = normalize_ioc_hash(hash) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter(|entry| {
            matches!(
                entry.ioc_type,
                IocType::Sha256 | IocType::Md5 | IocType::Other(_)
            ) && normalize_ioc_hash(&entry.value).as_deref() == Some(normalized.as_str())
        })
        .cloned()
        .collect()
}

fn build_request(url: String) -> FetchRequest {
    let mut req = FetchRequest::get(url);
    req.headers.push((
        "Accept".to_owned(),
        "application/json, text/csv;q=0.9".to_owned(),
    ));
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.max_bytes = MAX_FEED_BYTES;
    req
}

fn is_truncated_header(headers: &[(String, String)]) -> bool {
    headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("x-result-truncated") && value.trim().eq_ignore_ascii_case("true")
    })
}

async fn fetch_raw_window<F: Fetcher>(
    fetcher: &F,
    window: IocWindow,
) -> Result<(String, bool, Vec<IocEntry>)> {
    let url = tweetfeed_url(window);
    let mut resp = match fetcher.fetch(build_request(url.clone())).await {
        Ok(resp) => resp,
        Err(bs_core::BeastError::HttpStatus(502..=504)) => {
            fetcher.fetch(build_request(url.clone())).await?
        }
        Err(err) => return Err(err.into()),
    };
    if matches!(resp.status, 502..=504) {
        resp = fetcher.fetch(build_request(url.clone())).await?;
    }
    if resp.status != 200 {
        return Err(OsintError::UnexpectedStatus {
            service: "tweetfeed",
            status: resp.status,
            target: window.as_str().to_owned(),
        });
    }
    let truncated = is_truncated_header(&resp.headers);
    let body = String::from_utf8_lossy(&resp.body);
    let entries = parse_tweetfeed_body(&body)?;
    Ok((url, truncated, entries))
}

/// Fetches IOCs from TweetFeed for `window`, optionally filtered by `ioc_type` and `limit`.
pub async fn fetch_iocs<F: Fetcher>(
    fetcher: &F,
    window: IocWindow,
    ioc_type: Option<IocType>,
    limit: Option<usize>,
) -> Result<IocFeedReport> {
    let (source_url, truncated, all_entries) = fetch_raw_window(fetcher, window).await?;
    let raw_count = all_entries.len();
    let entries = filter_iocs(all_entries, ioc_type.as_ref(), limit);
    Ok(IocFeedReport {
        window,
        source_url,
        raw_count,
        ioc_type_filter: ioc_type,
        truncated,
        entries,
    })
}

/// Checks whether `url` (or its host domain) appears in the TweetFeed IOC window.
pub async fn check_url<F: Fetcher>(
    fetcher: &F,
    url: &str,
    window: IocWindow,
) -> Result<IocCheckResult> {
    let normalized_query = normalize_ioc_url(url)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid URL `{url}`")))?;
    let (source_url, _truncated, all_entries) = fetch_raw_window(fetcher, window).await?;
    let matches = match_url(&all_entries, &normalized_query);
    Ok(IocCheckResult {
        query: url.to_owned(),
        normalized_query,
        window,
        source_url,
        matched: !matches.is_empty(),
        matches,
    })
}

/// Checks whether `ip` appears in the TweetFeed IOC window.
pub async fn check_ip<F: Fetcher>(
    fetcher: &F,
    ip: &str,
    window: IocWindow,
) -> Result<IocCheckResult> {
    let normalized_query = normalize_ioc_ip(ip)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid IP address `{ip}`")))?;
    let (source_url, _truncated, all_entries) = fetch_raw_window(fetcher, window).await?;
    let matches = match_ip(&all_entries, &normalized_query);
    Ok(IocCheckResult {
        query: ip.to_owned(),
        normalized_query,
        window,
        source_url,
        matched: !matches.is_empty(),
        matches,
    })
}

/// Checks whether a file digest (`md5`, `sha1`, `sha256`, or `sha512`) appears in the IOC window.
pub async fn check_hash<F: Fetcher>(
    fetcher: &F,
    hash: &str,
    window: IocWindow,
) -> Result<IocCheckResult> {
    let normalized_query = normalize_ioc_hash(hash)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid file hash `{hash}`")))?;
    let (source_url, _truncated, all_entries) = fetch_raw_window(fetcher, window).await?;
    let matches = match_hash(&all_entries, &normalized_query);
    Ok(IocCheckResult {
        query: hash.to_owned(),
        normalized_query,
        window,
        source_url,
        matched: !matches.is_empty(),
        matches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::FetchResponse;
    use bytes::Bytes;
    use std::sync::Mutex;

    const SAMPLE_JSON: &str = r##"[
        {
            "date": "2026-12-19 00:00:39",
            "user": "PhishStats",
            "type": "domain",
            "value": "evil.example",
            "tags": ["#phishing"],
            "tweet": "https://x.com/PhishStats/status/1"
        },
        {
            "date": "2026-12-19 00:00:40",
            "user": "PhishStats",
            "type": "url",
            "value": "https://evil.example/login?a=1&amp;b=2",
            "tags": ["#phishing", "#creds"],
            "tweet": "https://x.com/PhishStats/status/2"
        },
        {
            "date": "2026-12-19 00:01:00",
            "user": "ResearcherA",
            "type": "ip",
            "value": "198.51.100.42",
            "tags": ["#c2"],
            "tweet": "https://x.com/ResearcherA/status/3"
        },
        {
            "date": "2026-12-19 00:02:00",
            "user": "ResearcherB",
            "type": "sha256",
            "value": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "tags": ["#malware"]
        },
        {
            "date": "2026-12-19 00:03:00",
            "user": "ResearcherC",
            "type": "md5",
            "value": "d41d8cd98f00b204e9800998ecf8427e",
            "tags": ["#dropper"]
        }
    ]"##;

    const SAMPLE_CSV: &str = "\
date,user,type,value,tags,tweet
2026-12-19 00:00:39,PhishStats,domain,evil.example,#phishing,https://x.com/PhishStats/status/1
2026-12-19 00:00:40,PhishStats,url,\"https://evil.example/a?x=1&amp;y=2\",\"#phishing #scam\",https://x.com/PhishStats/status/2
2026-12-19 00:01:00,ResearcherA,ip,203.0.113.7,#botnet,
";

    type HeaderPairs = Vec<(String, String)>;
    type MockResponse = (u16, HeaderPairs, String);

    struct MockFetcher {
        responses: Mutex<Vec<MockResponse>>,
        calls: Mutex<Vec<String>>,
    }

    impl MockFetcher {
        fn new(responses: Vec<(u16, HeaderPairs, &str)>) -> Self {
            Self {
                responses: Mutex::new(
                    responses
                        .into_iter()
                        .map(|(s, h, b)| (s, h, b.to_owned()))
                        .collect(),
                ),
                calls: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn fetch(&self, req: FetchRequest) -> bs_core::Result<FetchResponse> {
            self.calls.lock().unwrap().push(req.url.clone());
            let (status, headers, body) = self.responses.lock().unwrap().remove(0);
            Ok(FetchResponse {
                url: req.url,
                status,
                content_type: "application/json".to_owned(),
                charset: Some("utf-8".to_owned()),
                headers,
                body: Bytes::from(body),
                title: None,
                text: None,
                elapsed_ms: 5,
            })
        }
    }

    #[test]
    fn parses_window_and_type_from_str() {
        assert_eq!("TODAY".parse::<IocWindow>().unwrap(), IocWindow::Today);
        assert_eq!("week".parse::<IocWindow>().unwrap(), IocWindow::Week);
        assert_eq!("month".parse::<IocWindow>().unwrap(), IocWindow::Month);
        assert_eq!("year".parse::<IocWindow>().unwrap(), IocWindow::Year);
        assert!("decade".parse::<IocWindow>().is_err());

        assert_eq!("SHA256".parse::<IocType>().unwrap(), IocType::Sha256);
        assert_eq!("md5".parse::<IocType>().unwrap(), IocType::Md5);
        assert_eq!(
            "custom".parse::<IocType>().unwrap(),
            IocType::Other("custom".to_owned())
        );
        assert!("   ".parse::<IocType>().is_err());
    }

    #[test]
    fn parses_json_fixture_and_unescapes_url_amp() {
        let entries = parse_tweetfeed_json(SAMPLE_JSON).unwrap();
        assert_eq!(entries.len(), 5);
        assert_eq!(entries[0].ioc_type, IocType::Domain);
        assert_eq!(entries[1].ioc_type, IocType::Url);
        assert_eq!(entries[1].value, "https://evil.example/login?a=1&b=2");
        assert_eq!(entries[3].tweet, None);
    }

    #[test]
    fn parses_csv_fixture_and_skips_header() {
        let entries = parse_tweetfeed_body(SAMPLE_CSV).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].ioc_type, IocType::Domain);
        assert_eq!(entries[1].value, "https://evil.example/a?x=1&y=2");
        assert_eq!(entries[1].tags, vec!["#phishing", "#scam"]);
        assert_eq!(entries[2].ioc_type, IocType::Ip);
        assert_eq!(entries[2].tweet, None);
    }

    #[test]
    fn filters_by_type_and_limit() {
        let entries = parse_tweetfeed_json(SAMPLE_JSON).unwrap();
        let ips = filter_iocs(entries.clone(), Some(&IocType::Ip), None);
        assert_eq!(ips.len(), 1);
        assert_eq!(ips[0].value, "198.51.100.42");

        let capped = filter_iocs(entries, None, Some(2));
        assert_eq!(capped.len(), 2);
    }

    #[test]
    fn matches_urls_including_defanged_and_domain_hits() {
        let entries = parse_tweetfeed_json(SAMPLE_JSON).unwrap();
        let exact_and_domain = match_url(&entries, "hxxps://evil[.]example/login?a=1&b=2");
        assert_eq!(exact_and_domain.len(), 2);

        let domain_only = match_url(&entries, "https://evil.example/other");
        assert_eq!(domain_only.len(), 1);
        assert_eq!(domain_only[0].ioc_type, IocType::Domain);

        assert!(match_url(&entries, "https://safe.example/").is_empty());
    }

    #[test]
    fn matches_ips_and_hashes_case_insensitively() {
        let entries = parse_tweetfeed_json(SAMPLE_JSON).unwrap();
        assert_eq!(match_ip(&entries, "198[.]51[.]100[.]42").len(), 1);
        assert!(match_ip(&entries, "192.0.2.1").is_empty());

        let sha = "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855";
        assert_eq!(match_hash(&entries, sha).len(), 1);
        assert_eq!(
            match_hash(&entries, "D41D8CD98F00B204E9800998ECF8427E").len(),
            1
        );
        assert!(match_hash(&entries, "not-a-hash").is_empty());
    }

    #[tokio::test]
    async fn fetch_iocs_retries_503_and_reads_truncation_header() {
        let fetcher = MockFetcher::new(vec![
            (503, vec![], ""),
            (
                200,
                vec![("X-Result-Truncated".to_owned(), "true".to_owned())],
                SAMPLE_JSON,
            ),
        ]);
        let report = fetch_iocs(&fetcher, IocWindow::Month, Some(IocType::Url), Some(5))
            .await
            .unwrap();
        assert_eq!(fetcher.calls.lock().unwrap().len(), 2);
        assert!(report.truncated);
        assert_eq!(report.raw_count, 5);
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.source_url, "https://api.tweetfeed.live/v1/month");
    }

    #[tokio::test]
    async fn fetch_iocs_handles_429_gracefully() {
        let fetcher = MockFetcher::new(vec![(429, vec![], "rate limited")]);
        let err = fetch_iocs(&fetcher, IocWindow::Today, None, None)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            OsintError::UnexpectedStatus {
                service: "tweetfeed",
                status: 429,
                ..
            }
        ));
    }

    #[tokio::test]
    async fn check_helpers_validate_and_match() {
        let fetcher = MockFetcher::new(vec![
            (200, vec![], SAMPLE_JSON),
            (200, vec![], SAMPLE_JSON),
            (200, vec![], SAMPLE_JSON),
        ]);
        let url_res = check_url(
            &fetcher,
            "https://evil.example/login?a=1&b=2",
            IocWindow::Today,
        )
        .await
        .unwrap();
        assert!(url_res.matched);
        assert_eq!(url_res.matches.len(), 2);

        let ip_res = check_ip(&fetcher, "198.51.100.42", IocWindow::Today)
            .await
            .unwrap();
        assert!(ip_res.matched);

        let hash_res = check_hash(
            &fetcher,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            IocWindow::Today,
        )
        .await
        .unwrap();
        assert!(hash_res.matched);

        assert!(
            check_ip(&fetcher, "not-an-ip", IocWindow::Today)
                .await
                .is_err()
        );
        assert!(check_hash(&fetcher, "xyz", IocWindow::Today).await.is_err());
    }

    #[test]
    fn refang_handles_unicode_without_panic_and_ipv6_and_quoted_csv_newlines() {
        // Multibyte prefix previously panicked on `s[..7]` / `s[..8]`.
        assert_eq!(normalize_ioc_url("🦀hello world"), None);
        assert_eq!(
            normalize_ioc_url("\u{200b}hxxps[:]//evil[dot]example/path").as_deref(),
            Some("https://evil.example/path")
        );
        assert_eq!(
            normalize_ioc_url("h**p://evil{.}example/a").as_deref(),
            Some("http://evil.example/a")
        );
        assert_eq!(
            normalize_ioc_ip("[2001:DB8::1]").as_deref(),
            Some("2001:db8::1")
        );
        assert_eq!(
            normalize_ioc_ip("2001[:]db8[::]1"),
            None // malformed double-colon with brackets
        );
        assert_eq!(
            normalize_ioc_ip("2001[:]db8[:]0[:]0[:]0[:]0[:]0[:]1").as_deref(),
            Some("2001:db8::1")
        );

        let csv = "\u{feff}date,user,type,value,tags,tweet\r\n\
2026-12-19 01:00:00,\"Analyst, Jr.\",domain,evil.example,\"#phish\n#apt\",\"https://x.com/a/status/9\"\r\n\
2026-12-19 02:00:00,Bot,ip,2001:0DB8:0000:0000:0000:0000:0000:0001,#c2,\r\n";
        let rows = parse_tweetfeed_csv(csv);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].user, "Analyst, Jr.");
        assert_eq!(rows[0].tags, vec!["#phish", "#apt"]);
        assert_eq!(rows[1].ioc_type, IocType::Ip);
        assert_eq!(match_ip(&rows, "[2001:db8::1]").len(), 1);
    }
}

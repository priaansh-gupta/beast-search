//! Public configuration, output item, format, and statistics types for `bs-crawl`.

use std::{collections::BTreeMap, fmt, path::Path, path::PathBuf, str::FromStr};

use bs_core::error::{BeastError, Result};
use bs_core::traits::{ExtractFormat, ImpersonateProfile};
use serde::{Deserialize, Serialize};

/// Default maximum number of queued URLs retained in memory before spilling or dropping.
pub const DEFAULT_MAX_IN_MEMORY_URLS: usize = 5000;

/// Default capacity of the bounded streaming export channel.
pub const DEFAULT_EXPORT_CHANNEL_CAPACITY: usize = 64;

/// Output serialization format for streamed crawl exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CrawlFormat {
    /// Newline-delimited JSON objects (one [`CrawlItem`] per line).
    #[default]
    Jsonl,
    /// RFC 4180 CSV with header row.
    Csv,
    /// Multi-section Markdown document.
    Markdown,
}

impl CrawlFormat {
    /// Infers [`CrawlFormat`] from a file extension (`.jsonl`, `.csv`, `.md`, `.markdown`).
    #[must_use]
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "jsonl" | "ndjson" => Some(Self::Jsonl),
            "csv" => Some(Self::Csv),
            "md" | "markdown" => Some(Self::Markdown),
            _ => None,
        }
    }
}

impl fmt::Display for CrawlFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Jsonl => f.write_str("jsonl"),
            Self::Csv => f.write_str("csv"),
            Self::Markdown => f.write_str("markdown"),
        }
    }
}

impl FromStr for CrawlFormat {
    type Err = BeastError;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "jsonl" | "ndjson" => Ok(Self::Jsonl),
            "csv" => Ok(Self::Csv),
            "md" | "markdown" => Ok(Self::Markdown),
            other => Err(BeastError::Config(format!(
                "unsupported crawl format '{other}' (expected jsonl, csv, or markdown)"
            ))),
        }
    }
}

/// Configuration for a bounded concurrent [`crate::Spider`] run.
///
/// # Examples
///
/// ```
/// use bs_crawl::{CrawlFormat, SpiderConfig};
///
/// let mut cfg = SpiderConfig::for_url("https://example.com/");
/// cfg.max_depth = 2;
/// cfg.max_pages = 100;
/// cfg.format = CrawlFormat::Jsonl;
/// assert!(cfg.validate().is_ok());
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpiderConfig {
    /// Seed URLs to begin crawling from.
    pub start_urls: Vec<String>,
    /// Allowed domain suffixes (empty allows all domains).
    pub allowed_domains: Vec<String>,
    /// Maximum link traversal depth (`0` crawls only `start_urls`).
    pub max_depth: usize,
    /// Hard cap on total pages fetched during a crawl run.
    pub max_pages: usize,
    /// Global maximum concurrent in-flight fetch tasks.
    pub concurrent_requests: usize,
    /// Maximum concurrent requests per host (`0` uses global limit only).
    pub concurrent_requests_per_domain: usize,
    /// Minimum baseline delay between requests to the same domain, in milliseconds.
    pub download_delay_ms: u64,
    /// Respect `robots.txt` `Allow`, `Disallow`, `Crawl-delay`, and `Request-rate`.
    pub robots_txt_obey: bool,
    /// Dynamically adjust per-domain delay from latency, blocks, and `Retry-After`.
    pub autothrottle_enabled: bool,
    /// Initial per-domain delay used by AutoThrottle in milliseconds.
    pub autothrottle_start_delay_ms: u64,
    /// Maximum per-domain delay cap used by AutoThrottle in milliseconds.
    pub autothrottle_max_delay_ms: u64,
    /// Target in-flight concurrency per domain for AutoThrottle latency scaling.
    pub autothrottle_target_concurrency: f64,
    /// Double per-domain delay (or honor `Retry-After`) on `429`/`503`/bot blocks.
    pub autothrottle_block_backoff: bool,
    /// Maximum retry attempts for blocked (`429`/`503`/challenge) responses.
    pub max_blocked_retries: usize,
    /// Maximum queued frontier URLs kept in RAM (`VecDeque` cap).
    pub max_in_memory_urls: usize,
    /// Capacity of the bounded `mpsc` channel feeding the disk export writer.
    pub export_channel_capacity: usize,
    /// Optional output file path for streaming exported [`CrawlItem`] records.
    pub output_path: Option<PathBuf>,
    /// Serialization format used when `output_path` is set.
    pub format: CrawlFormat,
    /// Optional checkpoint directory enabling `redb` ACID frontier & idempotent resume.
    pub crawldir: Option<PathBuf>,
    /// Extracted content format produced by [`bs_core::Extractor`].
    pub extract_format: ExtractFormat,
    /// Optional CSS selector scoping page extraction.
    pub css_selector: Option<String>,
    /// Whether to apply dominant `<main>`/`<article>` content filtering.
    pub main_content_only: bool,
    /// `User-Agent` token used for `robots.txt` directive matching.
    pub user_agent: String,
    /// Browser TLS/HTTP2 impersonation profile forwarded to [`bs_core::Fetcher`].
    pub impersonate: ImpersonateProfile,
    /// Preserve `#fragment` identifiers during URL canonicalization.
    pub keep_fragments: bool,
}

impl Default for SpiderConfig {
    fn default() -> Self {
        Self {
            start_urls: Vec::new(),
            allowed_domains: Vec::new(),
            max_depth: 2,
            max_pages: 500,
            concurrent_requests: 4,
            concurrent_requests_per_domain: 2,
            download_delay_ms: 0,
            robots_txt_obey: false,
            autothrottle_enabled: true,
            autothrottle_start_delay_ms: 0,
            autothrottle_max_delay_ms: 60_000,
            autothrottle_target_concurrency: 1.0,
            autothrottle_block_backoff: true,
            max_blocked_retries: 3,
            max_in_memory_urls: DEFAULT_MAX_IN_MEMORY_URLS,
            export_channel_capacity: DEFAULT_EXPORT_CHANNEL_CAPACITY,
            output_path: None,
            format: CrawlFormat::Jsonl,
            crawldir: None,
            extract_format: ExtractFormat::Markdown,
            css_selector: None,
            main_content_only: true,
            user_agent: "BeastSearchBot/0.1".to_string(),
            impersonate: ImpersonateProfile::Safari,
            keep_fragments: false,
        }
    }
}

impl SpiderConfig {
    /// Creates a [`SpiderConfig`] with the given `start_urls` and default bounds.
    #[must_use]
    pub fn new(start_urls: Vec<String>) -> Self {
        Self {
            start_urls,
            ..Self::default()
        }
    }

    /// Creates a [`SpiderConfig`] seeded with a single start URL.
    #[must_use]
    pub fn for_url(url: impl Into<String>) -> Self {
        Self::new(vec![url.into()])
    }

    /// Validates configuration invariants before starting a crawl.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Config`] if `start_urls` is empty or numeric bounds are invalid.
    pub fn validate(&self) -> Result<()> {
        if self.start_urls.is_empty() {
            return Err(BeastError::Config(
                "SpiderConfig requires at least one start_url".to_string(),
            ));
        }
        if self.concurrent_requests == 0 {
            return Err(BeastError::Config(
                "concurrent_requests must be >= 1".to_string(),
            ));
        }
        if self.max_pages == 0 {
            return Err(BeastError::Config("max_pages must be >= 1".to_string()));
        }
        if self.max_in_memory_urls == 0 {
            return Err(BeastError::Config(
                "max_in_memory_urls must be >= 1".to_string(),
            ));
        }
        if self.export_channel_capacity == 0 {
            return Err(BeastError::Config(
                "export_channel_capacity must be >= 1".to_string(),
            ));
        }
        if self.autothrottle_target_concurrency <= 0.0
            || !self.autothrottle_target_concurrency.is_finite()
        {
            return Err(BeastError::Config(
                "autothrottle_target_concurrency must be finite and > 0".to_string(),
            ));
        }
        if self.autothrottle_max_delay_ms < self.autothrottle_start_delay_ms {
            return Err(BeastError::Config(
                "autothrottle_max_delay_ms must be >= autothrottle_start_delay_ms".to_string(),
            ));
        }
        Ok(())
    }
}

/// Single scraped page streamed directly to the disk exporter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrawlItem {
    /// Fetched URL (final URL after redirects if applicable).
    pub url: String,
    /// Canonicalized URL used for deduplication.
    pub canonical_url: String,
    /// Hex-encoded SHA-256 hash of `canonical_url` used as the idempotency key.
    pub idempotency_key: String,
    /// HTTP status code returned by the origin.
    pub status: u16,
    /// Link distance from `start_urls` (`0` for seed URLs).
    pub depth: usize,
    /// Extracted page `<title>`.
    pub title: String,
    /// Extracted content in the configured [`ExtractFormat`].
    pub content: String,
    /// Number of valid outbound links discovered on the page.
    pub links_count: usize,
    /// Unix epoch timestamp in milliseconds when the page was fetched.
    pub fetched_at_ms: u64,
}

/// Aggregate summary metrics returned by [`crate::Spider::run`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CrawlStats {
    /// Total fetch attempts completed (including non-2xx/blocked pages).
    pub pages_crawled: u64,
    /// Total unique items flushed to the export writer.
    pub items_exported: u64,
    /// Items skipped because their canonical URL hash was already exported.
    pub items_skipped_idempotent: u64,
    /// Requests that failed due to transport, timeout, or SSRF errors.
    pub failed_requests: u64,
    /// Responses flagged as blocked (`429`, `503`, or bot-check interstitials).
    pub blocked_requests: u64,
    /// Candidate URLs skipped due to `robots.txt` `Disallow` rules.
    pub robots_disallowed: u64,
    /// Discovered links skipped because they fell outside `allowed_domains`.
    pub offsite_filtered: u64,
    /// Discovered links skipped because they were already seen.
    pub duplicates_filtered: u64,
    /// Cumulative response payload bytes received.
    pub response_bytes: u64,
    /// Total wall-clock crawl duration in milliseconds.
    pub elapsed_ms: u64,
    /// `true` if the crawl stopped early due to pause / `Ctrl+C` and saved checkpoint state.
    pub paused: bool,
    /// `true` if this run resumed from an existing `crawldir` checkpoint.
    pub resumed_from_checkpoint: bool,
    /// Histogram of observed HTTP status codes.
    pub status_counts: BTreeMap<u16, u64>,
    /// Final AutoThrottle delay per domain in milliseconds.
    pub autothrottle_delays_ms: BTreeMap<String, u64>,
}

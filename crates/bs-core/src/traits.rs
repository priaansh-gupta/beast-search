#![forbid(unsafe_code)]
//! Shared public traits and data transfer objects across Beast Search crates.

use async_trait::async_trait;
use bytes::Bytes;
use serde::{Deserialize, Serialize};

use crate::error::Result;

/// Browser TLS/HTTP2 impersonation profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImpersonateProfile {
    /// Safari TLS/H2 fingerprint (default).
    #[default]
    Safari,
    /// Chrome TLS/H2 fingerprint.
    Chrome,
    /// Firefox TLS/H2 fingerprint.
    Firefox,
    /// Edge TLS/H2 fingerprint.
    Edge,
    /// Randomly select among browser profiles per request.
    Random,
    /// Disable TLS impersonation.
    None,
}

/// Supported HTTP request methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    /// HTTP GET.
    #[default]
    Get,
    /// HTTP POST.
    Post,
    /// HTTP PUT.
    Put,
    /// HTTP DELETE.
    Delete,
    /// HTTP HEAD.
    Head,
}

impl HttpMethod {
    /// Returns the uppercase HTTP method token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
        }
    }
}

/// Parameters for an SSRF-checked stealth HTTP fetch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchRequest {
    /// Target `http://` or `https://` URL.
    pub url: String,
    /// HTTP method.
    pub method: HttpMethod,
    /// Additional request headers (`name`, `value`).
    pub headers: Vec<(String, String)>,
    /// Optional raw request body.
    pub body: Option<Vec<u8>>,
    /// Optional `Content-Type` header for non-GET requests.
    pub content_type: Option<String>,
    /// Optional `(name, value)` request cookies.
    pub cookies: Vec<(String, String)>,
    /// Browser TLS/H2 impersonation profile.
    pub impersonate: ImpersonateProfile,
    /// Populate realistic browser headers and Google referer when absent.
    pub stealthy_headers: bool,
    /// Retry blocked/sparse responses with link-preview fallback agents.
    pub allow_fallbacks: bool,
    /// Execute offline JS challenge solver when a page is scripted and empty.
    pub solve_challenges: bool,
    /// Maximum manual redirect hops before failing.
    pub max_redirects: usize,
    /// Maximum response body bytes to stream before truncating.
    pub max_bytes: usize,
    /// Whole-fetch deadline in milliseconds.
    pub timeout_ms: u64,
    /// Optional proxy URL (`http://...`, `socks5://...`).
    pub proxy: Option<String>,
    /// Send `Accept: text/markdown, text/html;q=0.9, */*;q=0.8` to negotiate Markdown responses.
    #[serde(default)]
    pub negotiate_markdown: bool,
    /// Allow non-text/binary `Content-Type` payloads (e.g. `application/octet-stream` for `bs update`).
    #[serde(default)]
    pub allow_binary: bool,
    /// Additional header names to strip on cross-origin redirects.
    #[serde(default)]
    pub sensitive_headers: Vec<String>,
    /// Additional query parameter names to strip on cross-origin redirects.
    #[serde(default)]
    pub sensitive_query_params: Vec<String>,
}

impl Default for FetchRequest {
    fn default() -> Self {
        Self {
            url: String::new(),
            method: HttpMethod::Get,
            headers: Vec::new(),
            body: None,
            content_type: None,
            cookies: Vec::new(),
            impersonate: ImpersonateProfile::Safari,
            stealthy_headers: true,
            allow_fallbacks: true,
            solve_challenges: true,
            max_redirects: 5,
            max_bytes: 2 * 1024 * 1024,
            timeout_ms: 30_000,
            proxy: None,
            negotiate_markdown: false,
            allow_binary: false,
            sensitive_headers: Vec::new(),
            sensitive_query_params: Vec::new(),
        }
    }
}

impl FetchRequest {
    /// Constructs a default GET request for `url`.
    #[must_use]
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }
}

/// Result of an HTTP fetch, optionally including extracted title and text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchResponse {
    /// Final or displayed URL for the fetched resource.
    pub url: String,
    /// HTTP status code returned by the origin.
    pub status: u16,
    /// Normalized lowercase MIME media type (without parameters).
    pub content_type: String,
    /// Detected or declared character encoding name.
    pub charset: Option<String>,
    /// Response headers (`name`, `value`).
    pub headers: Vec<(String, String)>,
    /// Raw response payload (truncated to `max_bytes`).
    #[serde(skip)]
    pub body: Bytes,
    /// Extracted page title if available.
    pub title: Option<String>,
    /// Extracted Markdown or plain text if available.
    pub text: Option<String>,
    /// Total elapsed wall-clock duration in milliseconds.
    pub elapsed_ms: u64,
}

/// Input passed to an offline JS bot-challenge sandbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeRequest {
    /// Origin URL of the challenge page.
    pub url: String,
    /// Raw HTML document containing inline challenge scripts.
    pub html: String,
    /// Optional `User-Agent` exposed via `navigator.userAgent`.
    pub user_agent: Option<String>,
    /// Execution deadline in milliseconds (default 5,000 ms).
    pub timeout_ms: u64,
    /// Hard QuickJS heap ceiling in bytes (default 16 MiB).
    pub memory_limit_bytes: usize,
}

impl ChallengeRequest {
    /// Creates a challenge request with default sandbox caps (16 MiB, 5 s).
    #[must_use]
    pub fn new(url: impl Into<String>, html: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            html: html.into(),
            user_agent: None,
            timeout_ms: 5_000,
            memory_limit_bytes: 16 * 1024 * 1024,
        }
    }
}

/// Navigation and cookie state captured from a JS bot-challenge run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeOutcome {
    /// Target HTTP method triggered by script/form navigation.
    pub method: HttpMethod,
    /// Target navigation URL (resolved against challenge URL).
    pub url: String,
    /// Optional serialized request body (e.g. `application/x-www-form-urlencoded`).
    pub body: Option<String>,
    /// Optional `Content-Type` header for non-GET navigation.
    pub content_type: Option<String>,
    /// Optional `document.cookie` string set during execution.
    pub cookie: Option<String>,
}

/// Output format for HTML extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExtractFormat {
    /// LLM-clean Markdown.
    #[default]
    Markdown,
    /// Plain inner text.
    Text,
    /// Cleaned HTML fragment or document.
    Html,
}

/// Content pruning mode applied during Markdown extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PruneMode {
    /// No heuristic block pruning (default; preserves exact parity).
    #[default]
    None,
    /// Balanced text-to-link density pruning and boilerplate stripping when `<main>`/`<article>` is absent.
    Balanced,
}

/// Options controlling HTML parsing, streaming hydration, and extraction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractOptions {
    /// Base URL for resolving relative `<a href>` links.
    pub base_url: String,
    /// Declared or sniffed character encoding (`None` defaults to UTF-8 / HTML fallback).
    pub charset: Option<String>,
    /// Output format (`markdown`, `text`, `html`).
    pub format: ExtractFormat,
    /// Optional CSS selector to scope extraction.
    pub css_selector: Option<String>,
    /// Whether to apply the `<main>` / `<article>` dominant-content heuristic.
    pub main_content_only: bool,
    /// Heuristic block pruning mode (`none` by default).
    #[serde(default)]
    pub prune_mode: PruneMode,
    /// Strip hyperlink targets, keeping only anchor text.
    #[serde(default)]
    pub no_links: bool,
    /// Optional character budget for fence-safe Markdown truncation.
    #[serde(default)]
    pub max_chars: Option<usize>,
    /// Prepend an H1–H3 heading outline with character offsets.
    #[serde(default)]
    pub outline: bool,
}

impl ExtractOptions {
    /// Creates default Markdown extraction options for `base_url`.
    #[must_use]
    pub fn markdown(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            charset: None,
            format: ExtractFormat::Markdown,
            css_selector: None,
            main_content_only: true,
            prune_mode: PruneMode::None,
            no_links: false,
            max_chars: None,
            outline: false,
        }
    }
}

/// Extracted document title, content, and link metrics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedPage {
    /// Base URL associated with the extracted page.
    pub url: String,
    /// Normalized page `<title>`.
    pub title: String,
    /// Extracted Markdown, plain text, or HTML content.
    pub text: String,
    /// Count of valid external/relative `<a href>` links (used for sparse interstitial detection).
    pub link_count: usize,
}

/// Single ranked web search hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    /// Result title.
    pub title: String,
    /// Canonical destination URL.
    pub url: String,
    /// Snippet text (truncated to `MAX_SNIPPET = 500` chars on display).
    pub snippet: String,
    /// Originating engine identifier (e.g., `"duckduckgo"`, `"bing"`).
    pub engine: String,
    /// Fused ranking score (e.g., RRF score).
    pub score: f64,
}

/// Knowledge panel or infobox entry returned alongside web hits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchInfobox {
    /// Entity or topic heading.
    pub title: String,
    /// Summary body text.
    pub content: String,
}

/// Aggregated meta-search response across engines.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SearchResult {
    /// Normalized query string.
    pub query: String,
    /// Direct instant answers, if any.
    pub answers: Vec<String>,
    /// Knowledge infoboxes, if any.
    pub infoboxes: Vec<SearchInfobox>,
    /// Ranked, deduplicated search hits.
    pub hits: Vec<SearchHit>,
    /// Engines that failed or hit rate limits `(engine, reason)`.
    pub unresponsive_engines: Vec<(String, String)>,
    /// Total elapsed search time in milliseconds.
    pub elapsed_ms: u64,
}

/// Async SSRF-safe HTTP fetcher abstraction.
#[async_trait]
pub trait Fetcher: Send + Sync {
    /// Fetches a web resource according to `request`.
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse>;
}

/// Offline JavaScript bot-challenge solver abstraction.
#[async_trait]
pub trait ChallengeSolver: Send + Sync {
    /// Evaluates inline challenge scripts offline and returns any triggered navigation.
    async fn solve(&self, request: ChallengeRequest) -> Result<Option<ChallengeOutcome>>;
}

/// Synchronous HTML extraction and Markdown conversion abstraction.
pub trait Extractor: Send + Sync {
    /// Extracts content from raw HTML bytes using an internal buffer.
    fn extract(&self, body: &[u8], options: &ExtractOptions) -> Result<ExtractedPage> {
        let mut scratch = String::new();
        self.extract_into(body, options, &mut scratch)
    }

    /// Extracts content into a caller-owned reusable scratch `String`.
    fn extract_into(
        &self,
        body: &[u8],
        options: &ExtractOptions,
        scratch: &mut String,
    ) -> Result<ExtractedPage>;
}

/// Async search engine or meta-search provider abstraction.
#[async_trait]
pub trait SearchProvider: Send + Sync {
    /// Provider identifier (e.g., `"duckduckgo"`, `"meta"`).
    fn name(&self) -> &'static str;

    /// Executes a web search returning at most `limit` ranked hits.
    async fn search(&self, query: &str, limit: usize) -> Result<SearchResult>;
}

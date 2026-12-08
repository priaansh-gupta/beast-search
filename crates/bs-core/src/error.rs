#![forbid(unsafe_code)]
//! Error types for Beast Search.

use thiserror::Error;

/// Unified result type for Beast Search operations.
pub type Result<T> = std::result::Result<T, BeastError>;

/// Errors produced across Beast Search subsystems.
#[derive(Debug, Error)]
pub enum BeastError {
    /// Target URL is missing an `http`/`https` scheme, host, or valid port.
    #[error("not an http(s) URL: {0}")]
    InvalidUrl(String),

    /// DNS lookup failed for the target hostname.
    #[error("could not resolve {host}: {reason}")]
    DnsResolutionFailed {
        /// Target hostname.
        host: String,
        /// Underlying resolver failure message.
        reason: String,
    },

    /// Target resolved to a loopback, private, link-local, CGNAT, NAT64, or multicast address.
    #[error("{0} is not a public address")]
    NonPublicAddress(String),

    /// HTTP redirect chain exceeded `MAX_REDIRECTS`.
    #[error("could not load the page: too many redirects")]
    TooManyRedirects,

    /// Remote site blocked the request via status code or bot-check interstitial.
    #[error("could not load the page: {reason}")]
    Blocked {
        /// HTTP status code if available.
        status: Option<u16>,
        /// Diagnostic reason (status code or challenge marker).
        reason: String,
    },

    /// Non-success HTTP status returned by origin.
    #[error("could not load the page: HTTP {0}")]
    HttpStatus(u16),

    /// Response `Content-Type` is not a readable text/HTML/JSON/XML/JS payload.
    #[error("not a text page: {0}")]
    UnsupportedMediaType(String),

    /// Underlying HTTP/TLS transport failure.
    #[error("could not load the page: {0}")]
    Transport(String),

    /// Whole-operation deadline elapsed.
    #[error("request timed out")]
    Timeout,

    /// Sandboxed JS bot-challenge execution failed, timed out, or hit its memory limit.
    #[error("challenge sandbox failed: {0}")]
    ChallengeFailed(String),

    /// HTML parsing, Markdown rendering, or selector evaluation failed.
    #[error("extraction failed: {0}")]
    ExtractionFailed(String),

    /// Search query was empty after trimming whitespace.
    #[error("The query is empty")]
    SearchEmptyQuery,

    /// Search query contained `"!!"` bang syntax which is disallowed for SSRF safety.
    #[error("\"!!\" shortcuts are not supported. Remove \"!!\" from the query")]
    SearchBangUnsupported,

    /// Search provider failed or returned an unparseable response.
    #[error("the search engine failed: {0}")]
    SearchFailed(String),

    /// Invalid configuration or CLI/MCP parameter.
    #[error("configuration error: {0}")]
    Config(String),

    /// Standard I/O failure.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

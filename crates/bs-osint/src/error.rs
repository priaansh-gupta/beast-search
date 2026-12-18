#![forbid(unsafe_code)]
//! Error types for the OSINT pivot engine.

use bs_core::BeastError;
use thiserror::Error;

/// Unified result type for `bs-osint` operations.
pub type Result<T> = std::result::Result<T, OsintError>;

/// Errors produced by `bs-osint` lookups and dataset parsing.
#[derive(Debug, Error)]
pub enum OsintError {
    /// Invalid handle, domain, or target URL supplied by the caller.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Underlying HTTP fetch or core error.
    #[error(transparent)]
    Core(#[from] BeastError),

    /// JSON serialization or deserialization failure.
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    /// Invalid regular expression in a declarative rule set.
    #[error("invalid regex pattern `{pattern}`: {message}")]
    InvalidRegex {
        /// The offending pattern string.
        pattern: String,
        /// Compiler error detail.
        message: String,
    },

    /// No RDAP server matched the domain's TLD in the IANA bootstrap registry.
    #[error("no RDAP bootstrap service found for domain `{0}`")]
    RdapServiceNotFound(String),

    /// Remote service returned an unexpected HTTP status.
    #[error("{service} returned HTTP {status} for `{target}`")]
    UnexpectedStatus {
        /// Upstream service label.
        service: &'static str,
        /// HTTP status code.
        status: u16,
        /// Target handle, domain, or URL.
        target: String,
    },
}

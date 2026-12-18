#![forbid(unsafe_code)]
//! Shared types, diagnostics, and result envelopes for `bs-social`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned by social and community search operations.
#[derive(Debug, Error)]
pub enum SocialError {
    /// Query string was empty or invalid.
    #[error("query cannot be empty")]
    EmptyQuery,

    /// Input parameter or URL was invalid.
    #[error("invalid parameter: {0}")]
    InvalidInput(String),

    /// Upstream HTTP or transport error from `bs-core`.
    #[error("fetch failed: {0}")]
    Fetch(#[from] bs_core::BeastError),

    /// JSON or XML response could not be parsed.
    #[error("parse error for {source_name}: {detail}")]
    Parse {
        /// Originating provider or feed name.
        source_name: String,
        /// Diagnostic failure detail.
        detail: String,
    },

    /// Platform requires authentication (cookies or CDP browser session).
    #[error("{platform} requires authentication: {hint}")]
    AuthRequired {
        /// Platform identifier.
        platform: String,
        /// Actionable remediation hint.
        hint: String,
    },

    /// Platform HTML/JSON schema changed and could not be extracted.
    #[error("{platform} schema changed: {detail}")]
    SchemaChanged {
        /// Platform identifier.
        platform: String,
        /// Diagnostic detail.
        detail: String,
    },
}

/// Convenience result alias for `bs-social`.
pub type SocialResult<T> = std::result::Result<T, SocialError>;

/// Non-fatal diagnostic emitted when a provider fails, is rate-limited, or needs auth/CDP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlatformDiagnostic {
    /// Endpoint returned a login wall, 401/403, or bot-auth challenge.
    AuthRequired {
        /// Platform name (e.g., `"x"`, `"linkedin"`, `"google_maps"`).
        platform: String,
        /// Actionable hint (e.g., pass cookie or `--cdp`).
        hint: String,
    },
    /// Public endpoint markup or JSON structure changed.
    SchemaChanged {
        /// Platform name.
        platform: String,
        /// Description of the missing/changed field or marker.
        detail: String,
    },
    /// Upstream rate limit (HTTP 429) or quota exhaustion.
    RateLimited {
        /// Platform name.
        platform: String,
        /// Optional `Retry-After` seconds if provided.
        retry_after_secs: Option<u64>,
    },
    /// Browser CDP session is required for full rendering/auth.
    CdpRequired {
        /// Platform name.
        platform: String,
        /// Actionable CDP instruction.
        hint: String,
    },
    /// Network, timeout, or non-2xx error on an individual source.
    SourceError {
        /// Platform or feed name.
        platform: String,
        /// Error message.
        detail: String,
    },
}

/// Generic search response envelope with graceful partial results and diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SocialSearchResponse<T> {
    /// Normalized query string.
    pub query: String,
    /// Returned items sorted by relevance/rank.
    pub items: Vec<T>,
    /// Non-fatal warnings from partial source failures.
    pub warnings: Vec<PlatformDiagnostic>,
    /// Total elapsed wall-clock milliseconds.
    pub elapsed_ms: u64,
}

impl<T> SocialSearchResponse<T> {
    /// Creates an empty response envelope.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
        }
    }
}

/// Optional authentication/browser fallback configuration for gated platforms.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthFallbackConfig {
    /// Optional raw `Cookie` header or `(name, value)` pairs.
    pub cookies: Vec<(String, String)>,
    /// Optional Chrome DevTools Protocol WebSocket/HTTP endpoint (e.g. `http://127.0.0.1:9222`).
    pub cdp_endpoint: Option<String>,
}

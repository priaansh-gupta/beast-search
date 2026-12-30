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
    /// Informational notice that an alternate zero-key fallback source served results.
    FallbackUsed {
        /// Platform or feed name.
        platform: String,
        /// Fallback description (e.g., `"served via PullPush zero-key index"`).
        detail: String,
    },
}

/// Summary demand/traction metrics aggregated over a list of trend or intent items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DemandSummary {
    /// Total number of stories/threads returned.
    pub stories_count: usize,
    /// Sum of engagement/points across the top 5 items by engagement.
    pub top5_points_sum: u64,
    /// Sum of engagement/points across all returned items.
    pub total_engagement: u64,
    /// Sum of comments across all returned items.
    pub total_comments: u64,
    /// Mean engagement per returned item (`0.0` when empty).
    pub avg_engagement: f64,
}

impl DemandSummary {
    /// Computes demand metrics from parallel engagement and comment slices.
    #[must_use]
    pub fn from_metrics(engagements: &[u64], comments: &[u64]) -> Self {
        let stories_count = engagements.len();
        let mut sorted = engagements.to_vec();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        let top5_points_sum = sorted.iter().take(5).copied().sum();
        let total_engagement = engagements.iter().copied().sum();
        let total_comments = comments.iter().copied().sum();
        let avg_engagement = if stories_count == 0 {
            0.0
        } else {
            total_engagement as f64 / stories_count as f64
        };
        Self {
            stories_count,
            top5_points_sum,
            total_engagement,
            total_comments,
            avg_engagement,
        }
    }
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
    /// Optional aggregated demand/traction metrics (populated by `doomscroll` and `intent`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demand: Option<DemandSummary>,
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
            demand: None,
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

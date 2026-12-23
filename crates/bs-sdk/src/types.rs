#![forbid(unsafe_code)]
//! Shared SDK types, self-healing error envelopes, and typed command options.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use bs_core::error_envelope::{ErrorBody, ErrorEnvelope as StructuredErrorEnvelope};
pub use bs_core::local_ai::LocalAiTier;

/// Frozen JSON Schema contract version implemented by this SDK.
pub const SCHEMA_VERSION: &str = "1.0.0";

/// Structured self-healing error envelope emitted by `bs` on failure.
///
/// Supports both the legacy flat envelope (`{error, why, suggestion, example}`)
/// and the Wave E nested envelope
/// (`{"error":{"code","message","retryable","did_you_mean"?,"retry_example"?,"hint"}}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorEnvelope {
    /// Short error headline (or Wave E `code` when decoded from a nested envelope).
    pub error: String,
    /// Clear explanation of why the command failed (or Wave E `message`).
    #[serde(default)]
    pub why: String,
    /// Exact actionable fix suggestion (or Wave E `hint`).
    #[serde(default)]
    pub suggestion: String,
    /// Copy-pasteable working command example (or Wave E `retry_example`).
    #[serde(default)]
    pub example: String,
    /// Stable machine-readable Wave E error code (e.g. `"INVALID_FLAG"`, `"RATE_LIMITED"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Wave E human-readable error message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Whether retrying the exact same call may succeed (`false` stops retry loops).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retryable: Option<bool>,
    /// Optional close matches for misspelled flags, tools, or identifiers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub did_you_mean: Option<Vec<String>>,
    /// Optional concrete command or JSON payload showing a valid retry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_example: Option<String>,
    /// Concise actionable guidance for the caller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl ErrorEnvelope {
    /// Converts a Wave E nested [`StructuredErrorEnvelope`] into [`ErrorEnvelope`].
    #[must_use]
    pub fn from_structured(structured: StructuredErrorEnvelope) -> Self {
        let b = structured.error;
        Self {
            error: b.code.clone(),
            why: b.message.clone(),
            suggestion: b.hint.clone(),
            example: b.retry_example.clone().unwrap_or_default(),
            code: Some(b.code),
            message: Some(b.message),
            retryable: Some(b.retryable),
            did_you_mean: b.did_you_mean,
            retry_example: b.retry_example,
            hint: Some(b.hint),
        }
    }

    fn parse_single_json(raw: &str) -> Option<Self> {
        if let Ok(structured) = serde_json::from_str::<StructuredErrorEnvelope>(raw) {
            return Some(Self::from_structured(structured));
        }
        serde_json::from_str::<Self>(raw).ok()
    }

    /// Attempts to decode an [`ErrorEnvelope`] from raw JSON text (exact or last JSON line).
    #[must_use]
    pub fn parse_from_output(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(env) = Self::parse_single_json(trimmed) {
            return Some(env);
        }
        for line in trimmed.lines().rev() {
            let line = line.trim();
            if line.starts_with('{')
                && line.ends_with('}')
                && let Some(env) = Self::parse_single_json(line)
            {
                return Some(env);
            }
        }
        None
    }
}

impl fmt::Display for ErrorEnvelope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} (suggestion: {}; example: {})",
            self.error, self.why, self.suggestion, self.example
        )
    }
}

/// Errors returned by [`crate::BeastClient`] and webhook helpers.
#[derive(Debug, Error)]
pub enum BeastSdkError {
    /// Could not locate the `bs` / `bs.exe` executable.
    #[error("bs binary not found; searched {searched:?}")]
    BinaryNotFound { searched: Vec<PathBuf> },

    /// The `bs` subprocess exited with a non-zero status code.
    #[error("command '{command}' failed (exit {code:?}): {}", match envelope { Some(e) => e.to_string(), None => stderr.clone() })]
    ProcessFailed {
        command: String,
        code: Option<i32>,
        envelope: Option<Box<ErrorEnvelope>>,
        stderr: String,
    },

    /// Underlying I/O error spawning or reading the subprocess.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization or deserialization error.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Unexpected response payload shape from `bs`.
    #[error("invalid response: {0}")]
    InvalidResponse(String),

    /// Webhook URL failed SSRF validation via `bs_core::ssrf`.
    #[error("SSRF check blocked webhook URL '{url}': {reason}")]
    SsrfBlocked { url: String, reason: String },

    /// Webhook HTTP delivery failed.
    #[error("webhook POST to '{url}' failed (status {status:?}): {message}")]
    WebhookFailed {
        url: String,
        status: Option<u16>,
        message: String,
    },

    /// A `before_call` lifecycle hook aborted execution.
    #[error("hook '{hook}' aborted execution: {reason}")]
    HookAborted { hook: String, reason: String },

    /// Invalid client or config input.
    #[error("invalid config: {0}")]
    InvalidConfig(String),
}

impl BeastSdkError {
    /// Returns the parsed self-healing [`ErrorEnvelope`] when available.
    #[must_use]
    pub fn envelope(&self) -> Option<&ErrorEnvelope> {
        match self {
            Self::ProcessFailed { envelope, .. } => envelope.as_deref(),
            _ => None,
        }
    }
}

/// Serialized request passed to the `bs` runner and lifecycle hooks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandRequest {
    /// Logical subcommand name (e.g. `"search"`, `"config"`).
    pub command: String,
    /// Full argv passed after the `bs` binary path.
    pub args: Vec<String>,
    /// Optional timeout applied to the subprocess call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}

impl CommandRequest {
    /// Creates a new [`CommandRequest`].
    #[must_use]
    pub fn new(command: impl Into<String>, args: Vec<String>) -> Self {
        Self {
            command: command.into(),
            args,
            timeout_ms: None,
        }
    }

    /// Sets the optional timeout duration.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout_ms = Some(u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX));
        self
    }
}

/// Result returned from a successful `bs` invocation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandResponse {
    /// Logical subcommand name.
    pub command: String,
    /// Full argv passed after the `bs` binary path.
    pub args: Vec<String>,
    /// Captured UTF-8 stdout.
    pub stdout: String,
    /// Captured UTF-8 stderr.
    pub stderr: String,
    /// Process exit code (`0` for success).
    pub exit_code: i32,
    /// Elapsed execution time in milliseconds.
    pub elapsed_ms: u64,
    /// Parsed JSON stdout when `--json` was requested and output is valid JSON.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json: Option<serde_json::Value>,
}

/// Snapshot of persistent `local_ai.*` configuration keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalAiStatus {
    /// Active tier (`off`, `low`, `medium`, `high`).
    pub tier: LocalAiTier,
    /// Optional path to compact extract binary or model pack.
    pub extract_model_path: Option<String>,
    /// Optional path to vision binary or model pack.
    pub vision_model_path: Option<String>,
    /// Whether OCR fallback (`ocr_mobile`) is enabled.
    pub ocr_fallback: bool,
}

/// Options for `bs search`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchOptions {
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs fetch`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FetchOptions {
    pub format: Option<String>,
    pub css: Option<String>,
    pub impersonate: Option<String>,
    pub no_fallbacks: bool,
    pub no_challenges: bool,
    pub timeout_ms: Option<u64>,
    pub raw: bool,
    pub outline: bool,
    pub no_links: bool,
    pub json: bool,
}

/// Options for `bs extract`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractOptions {
    pub method: String,
    pub url: String,
    pub out: PathBuf,
    pub css_selector: Option<String>,
    pub main_only: Option<bool>,
    pub headers: Vec<String>,
    pub data: Option<String>,
    pub json_body: Option<String>,
    pub cookies: Option<String>,
    pub impersonate: Option<String>,
    pub timeout_secs: Option<u64>,
}

impl ExtractOptions {
    /// Creates a minimal `bs extract` request.
    #[must_use]
    pub fn new(method: impl Into<String>, url: impl Into<String>, out: impl Into<PathBuf>) -> Self {
        Self {
            method: method.into(),
            url: url.into(),
            out: out.into(),
            css_selector: None,
            main_only: None,
            headers: Vec::new(),
            data: None,
            json_body: None,
            cookies: None,
            impersonate: None,
            timeout_secs: None,
        }
    }
}

/// Options for `bs docs`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocsOptions {
    pub query: Option<String>,
    pub version: Option<String>,
    pub ecosystem: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs research`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResearchOptions {
    pub depth: Option<u8>,
    pub per_domain: Option<usize>,
    pub no_academic: bool,
    pub category: Option<String>,
    pub country: Option<String>,
    pub json: bool,
}

/// Options for `bs jobs`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JobsOptions {
    pub query: Option<String>,
    pub company: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub remote: bool,
    pub ats_only: bool,
    pub json: bool,
}

/// Options for `bs papers`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PapersOptions {
    pub sources: Vec<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs audit`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuditOptions {
    pub keywords: bool,
    pub cro: bool,
    pub max_graph_pages: Option<usize>,
    pub graph_db: Option<PathBuf>,
    pub json: bool,
}

/// Options for `bs hunter` (alias `osint`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HunterOptions {
    pub handle: bool,
    pub rdap: bool,
    pub subdomains: bool,
    pub tech: bool,
    pub ioc: bool,
    pub json: bool,
}

/// Options for `bs local`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LocalOptions {
    pub query: Option<String>,
    pub sessions: bool,
    pub allow_local_roots: Vec<PathBuf>,
    pub watch: bool,
    pub props: Option<PathBuf>,
    pub all_drives: bool,
    pub list_archive: Option<PathBuf>,
    pub duplicates: bool,
    pub scan: Option<PathBuf>,
    pub check_scanners: bool,
    pub git_status: Option<PathBuf>,
    pub mode: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs colors`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ColorsOptions {
    pub action: String,
    pub a: Option<String>,
    pub b: Option<String>,
    pub scheme: Option<String>,
    pub ratio: Option<f64>,
    pub json: bool,
}

impl ColorsOptions {
    /// Creates a `bs colors <action>` options struct.
    #[must_use]
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            a: None,
            b: None,
            scheme: None,
            ratio: None,
            json: false,
        }
    }
}

/// Options for `bs pkg`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PkgOptions {
    pub name: Option<String>,
    pub ecosystem: Option<String>,
    pub manifest: Option<PathBuf>,
    pub advisories: Option<bool>,
    pub json: bool,
}

/// Options for `bs git`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitOptions {
    pub target: String,
    pub target_arg: Option<String>,
    pub ingest: bool,
    pub compress: bool,
    pub diagram: bool,
    pub wiki: bool,
    pub search_registry: Option<String>,
    pub json: bool,
}

impl GitOptions {
    /// Creates a minimal `bs git <target>` options struct.
    #[must_use]
    pub fn new(target: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            target_arg: None,
            ingest: false,
            compress: false,
            diagram: false,
            wiki: false,
            search_registry: None,
            json: false,
        }
    }
}

// --- Wave D & Wave E options ---

/// Options for `bs academia uni`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AcademiaUniOptions {
    pub country: Option<String>,
    pub compare: bool,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs academia scholarships`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AcademiaScholarshipsOptions {
    pub query: Option<String>,
    pub country: Option<String>,
    pub level: Option<String>,
    pub ics: Option<PathBuf>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs academia tests`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AcademiaTestsOptions {
    pub query: Option<String>,
    pub country: Option<String>,
    pub live_dates: bool,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs academia visa`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AcademiaVisaOptions {
    pub country: Option<String>,
    pub json: bool,
}

/// Options for `bs academia exchanges`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AcademiaExchangesOptions {
    pub query: Option<String>,
    pub region: Option<String>,
    pub level: Option<String>,
    pub registries: bool,
    pub json: bool,
}

/// Options for `bs startups`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StartupsOptions {
    /// Mode: `launches` (default), `funding`, `funded`, `launch`, `sponsors`, or `investors`.
    pub mode: Option<String>,
    pub batch: Option<String>,
    pub country: Option<String>,
    pub program_type: Option<String>,
    pub open_only: bool,
    pub equity_free: bool,
    pub ics: Option<PathBuf>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs communities`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommunitiesOptions {
    pub platforms: Vec<String>,
    pub persona: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs music`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MusicOptions {
    /// Kind: `track`, `album`, `artist`, `lyrics`, `radio`, `cover`, or `sfx`.
    pub kind: Option<String>,
    pub source: Option<String>,
    pub artist: Option<String>,
    pub license_type: Option<String>,
    pub audio_source: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs sponsors`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SponsorsOptions {
    pub handle: Option<String>,
    pub url: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs investors`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InvestorsOptions {
    pub stage: Option<String>,
    pub sector: Option<String>,
    pub geo: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs visas`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VisasOptions {
    pub visa_type: Option<String>,
    pub live: bool,
    pub json: bool,
}

/// Options for `bs shop`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShopOptions {
    /// Kind: `product`, `barcode`, `flights`, or `trains`.
    pub kind: Option<String>,
    pub country: Option<String>,
    pub currency: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs deals`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DealsOptions {
    /// Category: `general`, `tech`, `games`, `groceries`, `travel`, `student`, or `tickets`.
    pub category: Option<String>,
    pub region: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

// --- v0.3.0 options ---

/// Options for `bs prospects`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProspectsOptions {
    /// Mode: `b2b` (default) or `b2c`.
    pub mode: Option<String>,
    pub sources: Vec<String>,
    pub ats_slugs: Vec<String>,
    pub app_id: Option<String>,
    pub country: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs legal`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LegalOptions {
    /// Jurisdiction: `us`, `gb`, `eu`, `de`, `ca`, `au`, or `jp`.
    pub country: Option<String>,
    /// Document kind: `legislation`, `regulation`, `case-law`, or `official-journal`.
    pub kind: Option<String>,
    pub limit: Option<usize>,
    pub list_sources: bool,
    pub json: bool,
}

/// Options for `bs safety`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SafetyOptions {
    /// Category: `food-recall`, `drug-recall`, `device-recall`, `drug-label`, `rxnorm`,
    /// `product-recall`, `vehicle-recall`, `financial-complaint`, `drug-pricing`, or `food-score`.
    pub category: Option<String>,
    /// Optional ISO country code filter (e.g. `US`, `CA`, `GB`, `EU`, `IN`, `AU`).
    pub country: Option<String>,
    /// Optional continent/region filter (`global`, `americas`, `europe`, `asia`, `oceania`, `africa`).
    pub region: Option<String>,
    /// Optional vehicle model year for `vehicle-recall`.
    pub year: Option<u16>,
    pub limit: Option<usize>,
    pub list_sources: bool,
    pub json: bool,
}

/// Options for `bs watch status`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WatchStatusOptions {
    pub state_file: Option<PathBuf>,
    pub json: bool,
}

/// Options for `bs watch price`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WatchPriceOptions {
    pub price_cents: u64,
    pub currency: Option<String>,
    /// Availability: `in_stock`, `out_of_stock`, or `unknown`.
    pub stock: Option<String>,
    pub url: Option<String>,
    pub state_file: Option<PathBuf>,
    pub json: bool,
}

impl WatchPriceOptions {
    /// Creates a `bs watch price` options struct with the observed price in minor units.
    #[must_use]
    pub fn new(price_cents: u64) -> Self {
        Self {
            price_cents,
            ..Self::default()
        }
    }
}

/// Options for `bs watch page`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WatchPageOptions {
    pub url: Option<String>,
    pub body: Option<String>,
    pub state_file: Option<PathBuf>,
    pub json: bool,
}

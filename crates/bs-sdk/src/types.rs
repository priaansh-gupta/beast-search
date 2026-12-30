#![forbid(unsafe_code)]
//! Shared SDK types, self-healing error envelopes, and typed command options.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use bs_core::error_envelope::{ErrorBody, ErrorEnvelope as StructuredErrorEnvelope};

/// Canonical error code emitted when a Windows `.cmd`/`.bat` batch shim is refused (`CVE-2024-27980`).
pub const UNSAFE_WINDOWS_BATCH_SHIM_CODE: &str = "UNSAFE_WINDOWS_BATCH_SHIM";

/// Canonical v0.5.0 error codes where retrying the exact same call may succeed.
pub const RETRYABLE_ERROR_CODES: &[&str] = &[
    "RATE_LIMITED",
    "UPSTREAM_TIMEOUT",
    "NETWORK_ERROR",
    "BATCH_TIMEOUT",
    "SNAPSHOT_STALE",
];

/// Canonical v0.5.0 non-retryable error codes (stopping identical retry loops).
pub const NON_RETRYABLE_ERROR_CODES: &[&str] = &[
    "INVALID_FLAG",
    "INVALID_QUERY",
    "INVALID_ARGS",
    "MISSING_VALUE",
    "INVALID_VALUE",
    "FLAG_CONFLICT",
    "MISSING_REQUIRED_ARG",
    "UNKNOWN_ACTION",
    "ACTION_DENIED_BY_POLICY",
    "LOCAL_ROOT_DENIED",
    "SENSITIVE_PATH_DENIED",
    "SSRF_BLOCKED",
    "NOT_FOUND",
    "BLOCKED_CAPTCHA",
    "AUTH_QUOTA_EXHAUSTED",
    "KEYRING_UNAVAILABLE",
    "UPSTREAM_SCHEMA_DRIFT",
    "INTERNAL_ERROR",
    UNSAFE_WINDOWS_BATCH_SHIM_CODE,
];

/// Returns `true` only for known retryable v0.5.0 error codes (fail-closed `false` for unknowns).
#[must_use]
pub fn is_retryable_error_code(code: &str) -> bool {
    RETRYABLE_ERROR_CODES
        .iter()
        .any(|c| c.eq_ignore_ascii_case(code.trim()))
}

/// Frozen JSON Schema contract version implemented by this SDK.
pub const SCHEMA_VERSION: &str = "1.0.0";

/// Structured self-healing error envelope emitted by `bs` on failure.
///
/// Supports both the canonical v0.5.0 nested envelope
/// (`{"error":{"code","message","retryable","did_you_mean"?,"retry_example"?,"hint","expected_schema"?,"field"?},"exit_code"?}`)
/// and the legacy flat envelope (`{error, why, suggestion, example}`) as a read-only fallback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorEnvelope {
    /// Short error headline (or canonical `code` when decoded from a nested envelope).
    pub error: String,
    /// Clear explanation of why the command failed (or canonical `message`).
    #[serde(default)]
    pub why: String,
    /// Exact actionable fix suggestion (populated from `hint` when absent).
    #[serde(default)]
    pub suggestion: String,
    /// Copy-pasteable working command example (or canonical `retry_example`).
    #[serde(default)]
    pub example: String,
    /// Stable machine-readable v0.5.0 error code (e.g. `"INVALID_FLAG"`, `"RATE_LIMITED"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Canonical human-readable error message.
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
    /// Optional compact JSON schema echo for the failing action to enable single-turn self-healing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_schema: Option<serde_json::Value>,
    /// Optional offending flag, field, or parameter name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// Optional process exit code when emitted by the CLI (`0..=255`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
}

impl ErrorEnvelope {
    /// Converts a canonical nested [`StructuredErrorEnvelope`] into [`ErrorEnvelope`].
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
            expected_schema: b.expected_schema,
            field: b.field,
            exit_code: structured.exit_code,
        }
    }

    /// Constructs the non-retryable envelope for refused Windows `.cmd`/`.bat` shims (`CVE-2024-27980`).
    #[must_use]
    pub fn unsafe_windows_batch_shim(path: &std::path::Path) -> Self {
        let message = format!(
            "refused unsafe Windows batch shim '{}' (CVE-2024-27980); execute the native bs.exe binary directly",
            path.display()
        );
        let hint = "Point BS_BIN or BeastClient::from_binary to the native bs.exe executable instead of a .cmd or .bat shim.".to_string();
        Self {
            error: UNSAFE_WINDOWS_BATCH_SHIM_CODE.to_string(),
            why: message.clone(),
            suggestion: hint.clone(),
            example: "bs --help".to_string(),
            code: Some(UNSAFE_WINDOWS_BATCH_SHIM_CODE.to_string()),
            message: Some(message),
            retryable: Some(false),
            did_you_mean: None,
            retry_example: Some("bs --help".to_string()),
            hint: Some(hint),
            expected_schema: None,
            field: Some("binary".to_string()),
            exit_code: None,
        }
    }

    /// Returns whether this error is safe to retry identically.
    ///
    /// Uses the explicit `retryable` boolean when present; otherwise classifies
    /// `code` (or legacy `error`) against [`RETRYABLE_ERROR_CODES`].
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        if let Some(flag) = self.retryable {
            return flag;
        }
        let key = self.code.as_deref().unwrap_or(&self.error);
        is_retryable_error_code(key)
    }

    fn normalize_legacy_flat(mut self) -> Self {
        if self.suggestion.trim().is_empty()
            && let Some(ref hint) = self.hint
            && !hint.trim().is_empty()
        {
            self.suggestion = hint.clone();
        }
        if self.why.trim().is_empty()
            && let Some(ref msg) = self.message
            && !msg.trim().is_empty()
        {
            self.why = msg.clone();
        }
        if self.example.trim().is_empty()
            && let Some(ref ex) = self.retry_example
            && !ex.trim().is_empty()
        {
            self.example = ex.clone();
        }
        self
    }

    fn parse_single_json(raw: &str) -> Option<Self> {
        if let Ok(structured) = serde_json::from_str::<StructuredErrorEnvelope>(raw) {
            return Some(Self::from_structured(structured));
        }
        serde_json::from_str::<Self>(raw)
            .ok()
            .map(Self::normalize_legacy_flat)
    }

    /// Attempts to decode an [`ErrorEnvelope`] from raw JSON text (exact, trailing single-line JSON,
    /// or trailing multi-line JSON object after noisy log lines).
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
        if let Some(end) = trimmed.rfind('}') {
            let prefix = &trimmed[..=end];
            let mut offset = 0usize;
            let mut starts = Vec::new();
            for line in prefix.split_inclusive('\n') {
                let lead_trimmed = line.trim_start();
                if lead_trimmed.starts_with('{') {
                    let ws = line.len() - lead_trimmed.len();
                    starts.push(offset + ws);
                } else if let Some(rel) = line.find('{') {
                    starts.push(offset + rel);
                }
                offset += line.len();
            }
            for start in starts.into_iter().rev().take(16) {
                if start < end
                    && let Some(env) = Self::parse_single_json(&prefix[start..])
                {
                    return Some(env);
                }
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

    /// Refused to resolve or execute an unsafe Windows `.cmd`/`.bat` batch shim (`CVE-2024-27980`).
    #[error("refused unsafe Windows batch shim '{path}': {envelope}")]
    UnsafeWindowsBatchShim {
        path: PathBuf,
        envelope: Box<ErrorEnvelope>,
    },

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
            Self::UnsafeWindowsBatchShim { envelope, .. } => Some(envelope.as_ref()),
            _ => None,
        }
    }

    /// Classifies whether retrying the failed SDK operation identically may succeed.
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::ProcessFailed { envelope, .. } => {
                envelope.as_deref().is_some_and(ErrorEnvelope::is_retryable)
            }
            Self::UnsafeWindowsBatchShim { .. }
            | Self::BinaryNotFound { .. }
            | Self::Json(_)
            | Self::InvalidResponse(_)
            | Self::SsrfBlocked { .. }
            | Self::HookAborted { .. }
            | Self::InvalidConfig(_) => false,
            Self::WebhookFailed { status, .. } => {
                matches!(status, None | Some(429 | 500..=599))
            }
            Self::Io(err) => matches!(
                err.kind(),
                std::io::ErrorKind::TimedOut
                    | std::io::ErrorKind::Interrupted
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::WouldBlock
            ),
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

/// Read-only local runtime asset status returned by `bs status --json`.
///
/// Matches `schema/runtime_assets_status_v050.json` (`additionalProperties: false`,
/// all 7 fields including nullable `last_error` are required).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuntimeAssetsStatus {
    /// True when all local runtime assets are present, verified, and ready for use.
    pub ready: bool,
    /// Installed runtime asset manifest version string (empty string if not yet fetched).
    pub version: String,
    /// Total on-disk size in bytes of verified runtime assets inside `cache_dir`.
    pub bytes: u64,
    /// Resolved platform cache directory holding verified runtime assets.
    pub cache_dir: String,
    /// True when the compact structured extraction asset is verified and ready.
    pub compact_extract_ready: bool,
    /// True when the static semantic embedding asset is verified and ready.
    pub static_embed_ready: bool,
    /// Most recent fetch or verification error message, or `None` when healthy.
    pub last_error: Option<String>,
}

enum LastErrorField {
    Missing,
    Null,
    Value(String),
}

fn missing_last_error() -> LastErrorField {
    LastErrorField::Missing
}

impl<'de> Deserialize<'de> for LastErrorField {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match Option::<String>::deserialize(deserializer)? {
            None => Self::Null,
            Some(s) => Self::Value(s),
        })
    }
}

impl<'de> Deserialize<'de> for RuntimeAssetsStatus {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct RawRuntimeAssetsStatus {
            ready: bool,
            version: String,
            bytes: u64,
            cache_dir: String,
            compact_extract_ready: bool,
            static_embed_ready: bool,
            #[serde(default = "missing_last_error")]
            last_error: LastErrorField,
        }

        let raw = RawRuntimeAssetsStatus::deserialize(deserializer)?;
        let last_error = match raw.last_error {
            LastErrorField::Missing => {
                return Err(serde::de::Error::missing_field("last_error"));
            }
            LastErrorField::Null => None,
            LastErrorField::Value(s) => Some(s),
        };
        Ok(Self {
            ready: raw.ready,
            version: raw.version,
            bytes: raw.bytes,
            cache_dir: raw.cache_dir,
            compact_extract_ready: raw.compact_extract_ready,
            static_embed_ready: raw.static_embed_ready,
            last_error,
        })
    }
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
    pub reverse: bool,
    pub history_file: Option<String>,
    pub search_registry: Option<String>,
    pub branch: Option<String>,
    pub subpath: Option<String>,
    pub awesome: bool,
    pub limit: Option<usize>,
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
            reverse: false,
            history_file: None,
            search_registry: None,
            branch: None,
            subpath: None,
            awesome: false,
            limit: None,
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

// --- v0.5.0 parity command options ---

/// Options for `bs search-batch`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchBatchOptions {
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs crawl`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CrawlOptions {
    pub depth: Option<usize>,
    pub max_pages: Option<usize>,
    pub concurrency: Option<usize>,
    pub out: Option<PathBuf>,
    pub format: Option<String>,
    pub crawldir: Option<PathBuf>,
    pub robots: bool,
    pub allowed_domains: Vec<String>,
    pub css_selector: Option<String>,
    pub json: bool,
}

/// Options for `bs map`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MapOptions {
    pub max_urls: Option<usize>,
    pub no_links: bool,
    pub json: bool,
}

/// Options for `bs batch`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatchOptions {
    pub compact: bool,
    pub no_fallbacks: bool,
    pub json: bool,
}

/// Options for `bs dataset`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DatasetOptions {
    pub sources: Vec<String>,
    pub limit: Option<usize>,
    pub preview: bool,
    pub json: bool,
}

/// Options for `bs vuln` (aliases `cve`, `sec`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VulnOptions {
    pub sbom_file: Option<PathBuf>,
    pub format: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs site-check`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SiteCheckOptions {
    pub checks: Vec<String>,
    pub json: bool,
}

/// Options for `bs ui`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UiOptions {
    pub query: Option<String>,
    pub framework: Option<String>,
    pub category: Option<String>,
    pub style: Option<String>,
    pub theme: Option<String>,
    pub cro: bool,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs fonts`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FontsOptions {
    pub query: Option<String>,
    pub category: Option<String>,
    pub source: Option<String>,
    pub pairing: Option<String>,
    pub fontsource: bool,
    pub scale: bool,
    pub hygiene: bool,
    pub base_px: Option<f64>,
    pub ratio: Option<String>,
    pub min_vp: Option<f64>,
    pub max_vp: Option<f64>,
    pub font_size: Option<f64>,
    pub line_height: Option<f64>,
    pub measure: Option<usize>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs apis`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApisOptions {
    pub query: Option<String>,
    pub category: Option<String>,
    pub no_auth: bool,
    pub https: bool,
    pub cors: Option<String>,
    pub check: bool,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs free`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FreeOptions {
    pub query: Option<String>,
    pub category: Option<String>,
    pub subcategory: Option<String>,
    pub stack: bool,
    pub compare: bool,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs skill-search` and `bs mcp-search`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkillSearchOptions {
    pub kind: Option<String>,
    pub pin: Option<PathBuf>,
    pub verify_pin: Option<PathBuf>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs design`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DesignOptions {
    pub url: Option<String>,
    pub cdp_url: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub lint: Option<PathBuf>,
    pub export: Option<String>,
    pub patterns: Option<String>,
    pub breakpoints: bool,
    pub json: bool,
}

/// Options for `bs linkedin`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinkedinOptions {
    pub limit: Option<usize>,
    pub cookie_file: Option<PathBuf>,
    pub cdp_url: Option<String>,
    pub json: bool,
}

/// Options for `bs tiktok`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TiktokOptions {
    pub limit: Option<usize>,
    pub cookie_file: Option<PathBuf>,
    pub cdp_url: Option<String>,
    pub json: bool,
}

/// Options for `bs auth`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuthOptions {
    pub action: String,
    pub provider: Option<String>,
    pub json: bool,
}

impl AuthOptions {
    /// Creates a minimal `bs auth <action>` options struct.
    #[must_use]
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            provider: None,
            json: false,
        }
    }
}

/// Options for `bs analytics`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AnalyticsOptions {
    pub action: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs config sources <action>`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourcesOptions {
    pub action: String,
    pub arg: Option<String>,
    pub json: bool,
}

impl SourcesOptions {
    /// Creates a minimal `bs config sources <action>` options struct.
    #[must_use]
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            arg: None,
            json: false,
        }
    }
}

/// Options for `bs hook <event>`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HookOptions {
    pub action: String,
    /// Target IDE adapter (`antigravity`, `claude-code`, `cursor`, `codex`, `gemini`, `opencode`, `auto`).
    pub ide: Option<String>,
    /// Deprecated alias for `ide`; emitted as `--ide <value>` when `ide` is `None`.
    pub target: Option<String>,
    /// Deprecated and ignored: `bs hook` does not accept `--json`.
    pub json: bool,
}

impl HookOptions {
    /// Creates a minimal `bs hook <event>` options struct.
    #[must_use]
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            ide: None,
            target: None,
            json: false,
        }
    }
}

/// Options for `bs markets`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarketsOptions {
    pub query: Option<String>,
    pub json: bool,
}

/// Options for `bs media`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaOptions {
    /// Kind: `all`, `both`, `image`, `audio`, `video`, `icon`, `gif`, or `3d`.
    pub kind: Option<String>,
    pub sources: Vec<String>,
    pub license: Option<String>,
    pub category: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs news`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewsOptions {
    pub sources: Vec<String>,
    pub feed_urls: Vec<String>,
    pub country: Option<String>,
    /// Optional Google News topic (`world`, `nation`, `business`, `technology`, etc.).
    pub topic: Option<String>,
    pub currency: Option<String>,
    pub impact: Option<String>,
    pub local: bool,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs maps`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MapsOptions {
    pub city: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub osm: Option<bool>,
    pub google: bool,
    pub missing_website: bool,
    pub preset: Option<String>,
    pub overpass_ql: Option<String>,
    pub limit: Option<usize>,
    pub cookie_file: Option<PathBuf>,
    pub cdp_url: Option<String>,
    pub json: bool,
}

/// Options for `bs intent`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IntentOptions {
    /// Kind: `alternative`, `pain`, `howto`, or `comparison`.
    pub kind: Option<String>,
    pub days: Option<u64>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs patents`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PatentsOptions {
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs books`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BooksOptions {
    pub sources: Vec<String>,
    pub open_access_only: Option<bool>,
    pub extract: bool,
    pub download: Option<PathBuf>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs reddit`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RedditOptions {
    pub subreddit: Option<String>,
    pub thread: bool,
    pub post: bool,
    pub user_posts: bool,
    pub user_comments: bool,
    pub sort: Option<String>,
    pub time: Option<String>,
    pub limit: Option<usize>,
    pub oauth_token: Option<String>,
    pub cookie_file: Option<PathBuf>,
    pub cdp_url: Option<String>,
    pub json: bool,
}

/// Options for `bs x`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XOptions {
    pub limit: Option<usize>,
    pub cookie_file: Option<PathBuf>,
    pub cdp_url: Option<String>,
    pub json: bool,
}

/// Options for `bs youtube`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct YoutubeOptions {
    pub transcript: bool,
    pub rss: bool,
    pub list_tracks: bool,
    pub stt_sidecar: bool,
    pub media_sidecar: bool,
    pub lang: Option<String>,
    pub quote: Option<String>,
    pub limit: Option<usize>,
    pub json: bool,
}

/// Options for `bs insta` (alias `instagram`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstaOptions {
    pub limit: Option<usize>,
    pub cookie_file: Option<PathBuf>,
    pub cdp_url: Option<String>,
    pub json: bool,
}

/// Options for `bs facebook`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FacebookOptions {
    pub limit: Option<usize>,
    pub cookie_file: Option<PathBuf>,
    pub cdp_url: Option<String>,
    pub json: bool,
}

/// Options for `bs doomscroll`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DoomscrollOptions {
    pub platforms: Vec<String>,
    pub limit: Option<usize>,
    pub cookie_file: Option<PathBuf>,
    pub cdp_url: Option<String>,
    pub json: bool,
}

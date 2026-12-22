#![forbid(unsafe_code)]
//! Pluggable lifecycle hooks and SSRF-safe webhook delivery.

use std::sync::{Arc, Mutex};

use bs_core::ssrf::{ValidatedUrl, validate_url};
use serde::{Deserialize, Serialize};

use crate::types::{BeastSdkError, CommandRequest, CommandResponse, ErrorEnvelope, SCHEMA_VERSION};

/// Serializable lifecycle event emitted to webhooks and hook listeners.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookEvent {
    /// Contract version (`"1.0.0"`).
    pub schema_version: String,
    /// Lifecycle stage: `"before_call"`, `"after_call"`, or `"on_error"`.
    pub event: String,
    /// Logical subcommand name.
    pub command: String,
    /// Arguments passed to `bs`.
    pub args: Vec<String>,
    /// Elapsed milliseconds (present on `after_call`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<u64>,
    /// Process exit code (present on `after_call` and when available on `on_error`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Self-healing error envelope (present on `on_error` when decoded).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorEnvelope>,
}

impl HookEvent {
    /// Builds a `before_call` event.
    #[must_use]
    pub fn before_call(req: &CommandRequest) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            event: "before_call".to_string(),
            command: req.command.clone(),
            args: req.args.clone(),
            elapsed_ms: None,
            exit_code: None,
            error: None,
        }
    }

    /// Builds an `after_call` event.
    #[must_use]
    pub fn after_call(req: &CommandRequest, res: &CommandResponse) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            event: "after_call".to_string(),
            command: req.command.clone(),
            args: req.args.clone(),
            elapsed_ms: Some(res.elapsed_ms),
            exit_code: Some(res.exit_code),
            error: None,
        }
    }

    /// Builds an `on_error` event.
    #[must_use]
    pub fn on_error(req: &CommandRequest, err: &BeastSdkError) -> Self {
        let exit_code = match err {
            BeastSdkError::ProcessFailed { code, .. } => *code,
            _ => None,
        };
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            event: "on_error".to_string(),
            command: req.command.clone(),
            args: req.args.clone(),
            elapsed_ms: None,
            exit_code,
            error: err.envelope().cloned(),
        }
    }
}

/// Lifecycle hook trait invoked around every [`crate::BeastClient::execute`] call.
pub trait SdkHook: Send + Sync {
    /// Human-readable hook name used in error reporting.
    fn name(&self) -> &str {
        "sdk-hook"
    }

    /// Called before invoking `bs`. Return `Err(reason)` to abort execution.
    fn before_call(&self, _req: &CommandRequest) -> Result<(), String> {
        Ok(())
    }

    /// Called after `bs` exits with status `0`.
    fn after_call(&self, _req: &CommandRequest, _res: &CommandResponse) {}

    /// Called when binary invocation fails or returns a non-zero exit status.
    fn on_error(&self, _req: &CommandRequest, _err: &BeastSdkError) {}
}

/// Injectable HTTP POST transport used by [`WebhookHook`] and [`post_webhook_json`].
///
/// Keeping the transport pluggable allows offline unit tests and custom TLS/proxy
/// stacks without introducing extra dependencies into `bs-sdk`.
pub trait WebhookTransport: Send + Sync {
    /// POSTs `body` (JSON) to the SSRF-validated `url` and returns the HTTP status code.
    fn post_json(&self, url: &str, body: &str) -> Result<u16, String>;
}

/// Recorded webhook call captured by [`DryRunTransport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedWebhookPost {
    /// Validated destination URL.
    pub url: String,
    /// Serialized JSON event body.
    pub body: String,
}

/// Offline no-network transport that records all webhook POST payloads in memory.
#[derive(Debug, Default)]
pub struct DryRunTransport {
    posts: Mutex<Vec<RecordedWebhookPost>>,
    status: u16,
}

impl DryRunTransport {
    /// Creates a dry-run transport returning HTTP `200 OK`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_status(200)
    }

    /// Creates a dry-run transport returning a custom HTTP status code.
    #[must_use]
    pub fn with_status(status: u16) -> Self {
        Self {
            posts: Mutex::new(Vec::new()),
            status,
        }
    }

    /// Returns a snapshot of recorded webhook POSTs.
    #[must_use]
    pub fn recorded(&self) -> Vec<RecordedWebhookPost> {
        self.posts.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl WebhookTransport for DryRunTransport {
    fn post_json(&self, url: &str, body: &str) -> Result<u16, String> {
        let mut guard = self
            .posts
            .lock()
            .map_err(|_| "dry-run transport mutex poisoned".to_string())?;
        guard.push(RecordedWebhookPost {
            url: url.to_string(),
            body: body.to_string(),
        });
        Ok(self.status)
    }
}

/// Validates a webhook URL using `bs_core::ssrf::validate_url`, rejecting non-HTTP(S)
/// schemes, `localhost`, private RFC 1918 ranges, loopback, link-local, metadata IPs,
/// and non-public IPv6 ranges.
pub fn validate_webhook_url(raw: &str) -> Result<ValidatedUrl, BeastSdkError> {
    validate_url(raw).map_err(|err| BeastSdkError::SsrfBlocked {
        url: raw.to_string(),
        reason: err.to_string(),
    })
}

/// Validates `url` with [`validate_webhook_url`] and POSTs `event` as JSON via `transport`.
pub fn post_webhook_json(
    url: &str,
    event: &HookEvent,
    transport: &dyn WebhookTransport,
) -> Result<u16, BeastSdkError> {
    let validated = validate_webhook_url(url)?;
    let body = serde_json::to_string(event)?;
    let status = transport
        .post_json(validated.as_str(), &body)
        .map_err(|message| BeastSdkError::WebhookFailed {
            url: validated.as_str().to_string(),
            status: None,
            message,
        })?;
    if !(200..300).contains(&status) {
        return Err(BeastSdkError::WebhookFailed {
            url: validated.as_str().to_string(),
            status: Some(status),
            message: format!("unexpected HTTP status {status}"),
        });
    }
    Ok(status)
}

/// SSRF-safe [`SdkHook`] that POSTs lifecycle events as JSON to a validated webhook URL.
pub struct WebhookHook {
    url: String,
    transport: Arc<dyn WebhookTransport>,
    emit_before: bool,
    emit_after: bool,
    emit_error: bool,
    last_error: Mutex<Option<String>>,
}

impl WebhookHook {
    /// Creates a new [`WebhookHook`], validating `url` immediately via `bs_core::ssrf`.
    pub fn new(
        url: impl Into<String>,
        transport: Arc<dyn WebhookTransport>,
    ) -> Result<Self, BeastSdkError> {
        let url = url.into();
        let validated = validate_webhook_url(&url)?;
        Ok(Self {
            url: validated.as_str().to_string(),
            transport,
            emit_before: false,
            emit_after: true,
            emit_error: true,
            last_error: Mutex::new(None),
        })
    }

    /// Creates a dry-run [`WebhookHook`] backed by an in-memory [`DryRunTransport`].
    pub fn dry_run(url: impl Into<String>) -> Result<(Self, Arc<DryRunTransport>), BeastSdkError> {
        let transport = Arc::new(DryRunTransport::new());
        let hook = Self::new(url, Arc::clone(&transport) as Arc<dyn WebhookTransport>)?;
        Ok((hook, transport))
    }

    /// Enables or disables `before_call` webhook delivery (default: `false`).
    #[must_use]
    pub fn with_before(mut self, enabled: bool) -> Self {
        self.emit_before = enabled;
        self
    }

    /// Enables or disables `after_call` webhook delivery (default: `true`).
    #[must_use]
    pub fn with_after(mut self, enabled: bool) -> Self {
        self.emit_after = enabled;
        self
    }

    /// Enables or disables `on_error` webhook delivery (default: `true`).
    #[must_use]
    pub fn with_error(mut self, enabled: bool) -> Self {
        self.emit_error = enabled;
        self
    }

    /// Returns the validated webhook URL.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns the most recent delivery error, if any.
    #[must_use]
    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|g| g.clone())
    }

    fn dispatch(&self, event: &HookEvent) -> Result<(), String> {
        match post_webhook_json(&self.url, event, self.transport.as_ref()) {
            Ok(_) => Ok(()),
            Err(err) => {
                let msg = err.to_string();
                if let Ok(mut guard) = self.last_error.lock() {
                    *guard = Some(msg.clone());
                }
                Err(msg)
            }
        }
    }
}

impl SdkHook for WebhookHook {
    fn name(&self) -> &str {
        "webhook"
    }

    fn before_call(&self, req: &CommandRequest) -> Result<(), String> {
        if !self.emit_before {
            return Ok(());
        }
        self.dispatch(&HookEvent::before_call(req))
    }

    fn after_call(&self, req: &CommandRequest, res: &CommandResponse) {
        if !self.emit_after {
            return;
        }
        let _ = self.dispatch(&HookEvent::after_call(req, res));
    }

    fn on_error(&self, req: &CommandRequest, err: &BeastSdkError) {
        if !self.emit_error {
            return;
        }
        let _ = self.dispatch(&HookEvent::on_error(req, err));
    }
}

#![forbid(unsafe_code)]
//! Declarative site signature schema, compiled rule wrapper, and handle check DTOs.

use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::error::{OsintError, Result};

/// Characters percent-encoded when interpolating a handle into a URL path or query.
const HANDLE_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'/')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'@')
    .add(b'\\')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

/// Declarative signature for a single site loaded from JSON.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SiteSignature {
    /// Human-readable site name.
    pub name: String,
    /// Broad platform category (e.g., `code`, `social`, `packages`).
    pub category: String,
    /// Public profile URL template containing `{handle}`.
    pub url: String,
    /// Optional lightweight API/probe URL template containing `{handle}`.
    #[serde(default)]
    pub probe_url: Option<String>,
    /// Optional regex validating acceptable handles for this site.
    #[serde(default)]
    pub username_regex: Option<String>,
    /// HTTP statuses that indicate a candidate hit.
    #[serde(default = "default_exists_status")]
    pub exists_status: Vec<u16>,
    /// HTTP statuses that definitively indicate absence.
    #[serde(default = "default_missing_status")]
    pub missing_status: Vec<u16>,
    /// Case-insensitive body substrings proving the account does not exist.
    #[serde(default)]
    pub missing_body_contains: Vec<String>,
    /// Case-insensitive body substrings required for a positive hit when non-empty.
    #[serde(default)]
    pub exists_body_contains: Vec<String>,
    /// Optional regex proving the account does not exist.
    #[serde(default)]
    pub missing_body_regex: Option<String>,
    /// Optional regex required for a positive hit.
    #[serde(default)]
    pub exists_body_regex: Option<String>,
    /// Case-insensitive final-URL substrings indicating a redirect trap (e.g., `/login`).
    #[serde(default)]
    pub missing_redirect_contains: Vec<String>,
}

fn default_exists_status() -> Vec<u16> {
    vec![200]
}

fn default_missing_status() -> Vec<u16> {
    vec![404, 410]
}

/// Pre-compiled site rule ready for fast matching.
#[derive(Debug, Clone)]
pub struct CompiledSiteRule {
    /// Original declarative signature.
    pub signature: SiteSignature,
    pub(crate) username_re: Option<Regex>,
    pub(crate) missing_body_re: Option<Regex>,
    pub(crate) exists_body_re: Option<Regex>,
}

impl CompiledSiteRule {
    /// Compiles regex fields in a [`SiteSignature`].
    pub fn compile(signature: SiteSignature) -> Result<Self> {
        let username_re = compile_opt(&signature.username_regex)?;
        let missing_body_re = compile_opt(&signature.missing_body_regex)?;
        let exists_body_re = compile_opt(&signature.exists_body_regex)?;
        Ok(Self {
            signature,
            username_re,
            missing_body_re,
            exists_body_re,
        })
    }

    /// Returns `true` if `handle` satisfies the optional `username_regex`.
    #[must_use]
    pub fn accepts_handle(&self, handle: &str) -> bool {
        self.username_re
            .as_ref()
            .is_none_or(|re| re.is_match(handle))
    }

    /// Formats the public profile URL for `handle`.
    #[must_use]
    pub fn profile_url(&self, handle: &str) -> String {
        interpolate_url(&self.signature.url, handle)
    }

    /// Formats the probe URL (falling back to the profile URL) for `handle`.
    #[must_use]
    pub fn probe_url(&self, handle: &str) -> String {
        let template = self
            .signature
            .probe_url
            .as_deref()
            .unwrap_or(&self.signature.url);
        interpolate_url(template, handle)
    }
}

fn compile_opt(pattern: &Option<String>) -> Result<Option<Regex>> {
    match pattern {
        Some(p) if !p.is_empty() => Regex::new(p)
            .map(Some)
            .map_err(|e| OsintError::InvalidRegex {
                pattern: p.clone(),
                message: e.to_string(),
            }),
        _ => Ok(None),
    }
}

fn interpolate_url(template: &str, handle: &str) -> String {
    let encoded = utf8_percent_encode(handle, HANDLE_ENCODE_SET).to_string();
    template.replace("{handle}", &encoded)
}

/// Outcome classification for a single site probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandleStatus {
    /// Positive signature match confirmed.
    Found,
    /// Definitively absent (404/410, error marker, redirect trap, or missing positive marker).
    Missing,
    /// Handle failed the site's `username_regex` pre-check.
    InvalidHandle,
    /// Response could not be classified cleanly (e.g., 403/429/5xx).
    Unknown,
    /// Request failed due to transport, SSRF, or timeout error.
    Error,
}

/// Result of checking a single handle against a single site signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandleCheckResult {
    /// Site name from the declarative registry.
    pub site: String,
    /// Site category.
    pub category: String,
    /// Public profile URL.
    pub url: String,
    /// Classification verdict.
    pub status: HandleStatus,
    /// HTTP status code, if a response was received.
    pub http_status: Option<u16>,
    /// Final URL after redirects, if different or returned by the fetcher.
    pub final_url: Option<String>,
    /// Short diagnostic note.
    pub reason: String,
}

impl HandleCheckResult {
    pub(crate) fn from_rule(
        rule: &CompiledSiteRule,
        url: String,
        status: HandleStatus,
        http_status: Option<u16>,
        final_url: Option<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            site: rule.signature.name.clone(),
            category: rule.signature.category.clone(),
            url,
            status,
            http_status,
            final_url,
            reason: reason.into(),
        }
    }
}

/// Options controlling bounded concurrent handle checks.
#[derive(Debug, Clone)]
pub struct HandleCheckOptions {
    /// Maximum simultaneous in-flight probes (clamped to `1..=64`).
    pub concurrency: usize,
    /// Per-probe timeout in milliseconds.
    pub timeout_ms: u64,
    /// Optional category filter (lowercase exact match).
    pub categories: Vec<String>,
    /// Optional site-name filter (case-insensitive substring or exact match).
    pub sites: Vec<String>,
    /// Optional maximum number of sites to probe.
    pub limit: Option<usize>,
}

impl Default for HandleCheckOptions {
    fn default() -> Self {
        Self {
            concurrency: 8,
            timeout_ms: 10_000,
            categories: Vec::new(),
            sites: Vec::new(),
            limit: None,
        }
    }
}

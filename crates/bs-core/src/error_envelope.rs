//! Structured self-healing error envelopes, Levenshtein suggestions, and empty-state metadata.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Structured error body nested under `"error"` in [`ErrorEnvelope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// Stable machine-readable error code (e.g. `"INVALID_FLAG"`, `"RATE_LIMITED"`).
    pub code: String,
    /// Human-readable description of what failed.
    pub message: String,
    /// Whether retrying the exact same call may succeed (`false` stops retry loops).
    pub retryable: bool,
    /// Optional close matches for misspelled flags, tools, or identifiers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub did_you_mean: Option<Vec<String>>,
    /// Optional concrete command or JSON payload showing a valid retry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_example: Option<String>,
    /// Concise actionable guidance for the caller.
    pub hint: String,
    /// Optional compact JSON schema echo for the failing action to enable single-turn self-healing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_schema: Option<Value>,
    /// Optional offending flag, field, or parameter name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

/// Wire-level self-healing error envelope conforming to `schema/error_envelope_v050.json`:
/// `{"error":{"code","message","retryable":bool,"did_you_mean"?:[...],"retry_example"?:str,"hint":str,"expected_schema"?:obj,"field"?:str},"exit_code"?:int}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorEnvelope {
    /// Structured error payload.
    pub error: ErrorBody,
    /// Optional process exit code when emitted by the CLI (`0..=255`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
}

impl ErrorEnvelope {
    /// Constructs a new [`ErrorEnvelope`] with explicit fields.
    #[must_use]
    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        retryable: bool,
        hint: impl Into<String>,
    ) -> Self {
        Self {
            error: ErrorBody {
                code: code.into(),
                message: message.into(),
                retryable,
                did_you_mean: None,
                retry_example: None,
                hint: hint.into(),
                expected_schema: None,
                field: None,
            },
            exit_code: None,
        }
    }

    /// Attaches `did_you_mean` suggestions if non-empty.
    #[must_use]
    pub fn with_did_you_mean(mut self, suggestions: Vec<String>) -> Self {
        self.error.did_you_mean = if suggestions.is_empty() {
            None
        } else {
            Some(suggestions)
        };
        self
    }

    /// Attaches a concrete `retry_example`.
    #[must_use]
    pub fn with_retry_example(mut self, example: impl Into<String>) -> Self {
        let s = example.into();
        self.error.retry_example = if s.trim().is_empty() { None } else { Some(s) };
        self
    }

    /// Replaces the actionable `hint`.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.error.hint = hint.into();
        self
    }

    /// Attaches a compact `expected_schema` JSON object echo for single-turn self-healing.
    #[must_use]
    pub fn with_expected_schema(mut self, schema: Value) -> Self {
        self.error.expected_schema = if schema.is_null() { None } else { Some(schema) };
        self
    }

    /// Attaches the offending `field`, flag, or parameter name.
    #[must_use]
    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        let s = field.into();
        self.error.field = if s.trim().is_empty() { None } else { Some(s) };
        self
    }

    /// Attaches an optional CLI process `exit_code` (`0..=255`).
    #[must_use]
    pub fn with_exit_code(mut self, code: i32) -> Self {
        self.exit_code = Some(code);
        self
    }

    /// Non-retryable error for an unknown or misspelled CLI flag / parameter.
    #[must_use]
    pub fn invalid_flag(
        flag: impl Into<String>,
        suggestions: Vec<String>,
        retry_example: Option<String>,
    ) -> Self {
        let flag = flag.into();
        let hint = if let Some(first) = suggestions.first() {
            format!("Unknown flag '{flag}'. Did you mean '{first}'? Check --help for valid flags.")
        } else {
            format!("Unknown flag '{flag}'. Run with --help to see supported flags.")
        };
        let mut env = Self::new("INVALID_FLAG", format!("unknown flag: {flag}"), false, hint)
            .with_did_you_mean(suggestions);
        if let Some(ex) = retry_example {
            env = env.with_retry_example(ex);
        }
        env
    }

    /// Non-retryable error for an empty, malformed, or conflicting query/argument.
    #[must_use]
    pub fn invalid_query(message: impl Into<String>, retry_example: Option<String>) -> Self {
        let mut env = Self::new(
            "INVALID_QUERY",
            message,
            false,
            "Fix the query syntax or required arguments before retrying.",
        );
        if let Some(ex) = retry_example {
            env = env.with_retry_example(ex);
        }
        env
    }

    /// Non-retryable error when a requested resource does not exist.
    #[must_use]
    pub fn not_found(message: impl Into<String>, hint: impl Into<String>) -> Self {
        Self::new("NOT_FOUND", message, false, hint)
    }

    /// Retryable error when an upstream endpoint rate-limits requests.
    #[must_use]
    pub fn rate_limited(message: impl Into<String>, hint: impl Into<String>) -> Self {
        Self::new("RATE_LIMITED", message, true, hint)
    }

    /// Retryable error when an upstream request times out.
    #[must_use]
    pub fn upstream_timeout(message: impl Into<String>, retry_example: Option<String>) -> Self {
        let mut env = Self::new(
            "UPSTREAM_TIMEOUT",
            message,
            true,
            "Retry after a brief backoff or narrow the query / reduce result limit.",
        );
        if let Some(ex) = retry_example {
            env = env.with_retry_example(ex);
        }
        env
    }

    /// Non-retryable error when a target blocks automated access with a CAPTCHA or WAF.
    #[must_use]
    pub fn blocked_captcha(message: impl Into<String>, hint: impl Into<String>) -> Self {
        Self::new("BLOCKED_CAPTCHA", message, false, hint)
    }

    /// Retryable error for transient network/DNS/connection failures.
    #[must_use]
    pub fn network_error(message: impl Into<String>, hint: impl Into<String>) -> Self {
        Self::new("NETWORK_ERROR", message, true, hint)
    }

    /// Non-retryable internal failure.
    #[must_use]
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(
            "INTERNAL_ERROR",
            message,
            false,
            "Do not retry identically. Verify arguments and environment, or report the bug.",
        )
    }

    /// Serializes this envelope into a [`serde_json::Value`].
    #[must_use]
    pub fn to_json_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| {
            serde_json::json!({
                "error": {
                    "code": self.error.code,
                    "message": self.error.message,
                    "retryable": self.error.retryable,
                    "hint": self.error.hint
                }
            })
        })
    }

    /// Serializes this envelope into a compact JSON string.
    #[must_use]
    pub fn to_json_string(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| self.to_json_value().to_string())
    }
}

/// Computes the Unicode-scalar Levenshtein edit distance between `a` and `b`.
#[must_use]
pub fn levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    if a_chars.is_empty() {
        return b_chars.len();
    }
    if b_chars.is_empty() {
        return a_chars.len();
    }
    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    let mut curr = vec![0usize; b_chars.len() + 1];
    for (i, &ac) in a_chars.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &bc) in b_chars.iter().enumerate() {
            let cost = usize::from(ac != bc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_chars.len()]
}

/// Returns up to `max_results` candidates within `max_distance` Levenshtein edits of `input`,
/// compared case-insensitively and sorted by `(distance, candidate)`.
#[must_use]
pub fn did_you_mean(
    input: &str,
    candidates: &[&str],
    max_distance: usize,
    max_results: usize,
) -> Vec<String> {
    if max_results == 0 || candidates.is_empty() {
        return Vec::new();
    }
    let needle = input.trim();
    if needle.is_empty() {
        return Vec::new();
    }
    let needle_lower = needle.to_lowercase();
    let mut scored: Vec<(usize, &str)> = candidates
        .iter()
        .copied()
        .filter(|cand| *cand != needle)
        .filter_map(|cand| {
            let dist = levenshtein(&needle_lower, &cand.to_lowercase());
            (dist <= max_distance).then_some((dist, cand))
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    let mut out = Vec::with_capacity(scored.len().min(max_results));
    for (_, cand) in scored {
        if out.len() >= max_results {
            break;
        }
        if !out.iter().any(|existing: &String| existing == cand) {
            out.push(cand.to_string());
        }
    }
    out
}

/// Actionable metadata attached to empty search/list responses so callers always receive
/// `[]` (never `null`) plus concrete query-broadening hints.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmptyStateMeta {
    /// Suggestions for broadening or adjusting the query.
    #[serde(default)]
    pub broadening_suggestions: Vec<String>,
    /// Optional example query/command to try next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_example: Option<String>,
    /// Optional normalized form of the user query, if normalization changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalized_query: Option<String>,
}

impl EmptyStateMeta {
    /// Builds default broadening guidance for an empty query result.
    #[must_use]
    pub fn for_query(query: &str, normalized_query: Option<String>) -> Self {
        let base = normalized_query
            .as_deref()
            .unwrap_or(query)
            .trim()
            .to_string();
        let mut suggestions = vec![
            "Remove strict quotes or site: filters to broaden results.".to_string(),
            "Try fewer, more general keywords or synonyms.".to_string(),
        ];
        let mut retry_example = None;
        if base.contains("site:") {
            let without_site: String = base
                .split_whitespace()
                .filter(|tok| !tok.to_ascii_lowercase().starts_with("site:"))
                .collect::<Vec<_>>()
                .join(" ");
            if !without_site.is_empty() {
                suggestions.push(format!("Retry without site: filter: \"{without_site}\""));
                retry_example = Some(without_site);
            }
        } else if base.contains('"') {
            let unquoted = base.replace('"', "").trim().to_string();
            if !unquoted.is_empty() {
                suggestions.push(format!("Retry without quotes: \"{unquoted}\""));
                retry_example = Some(unquoted);
            }
        } else if base.split_whitespace().count() > 4 {
            let shorter = base
                .split_whitespace()
                .take(3)
                .collect::<Vec<_>>()
                .join(" ");
            retry_example = Some(shorter);
        }
        Self {
            broadening_suggestions: suggestions,
            retry_example,
            normalized_query,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn envelope_serializes_expected_shape_and_omits_empty_optionals() {
        let env = ErrorEnvelope::not_found("missing item", "Check the ID.");
        let val = env.to_json_value();
        assert_eq!(
            val,
            json!({
                "error": {
                    "code": "NOT_FOUND",
                    "message": "missing item",
                    "retryable": false,
                    "hint": "Check the ID."
                }
            })
        );
        let roundtrip: ErrorEnvelope = serde_json::from_value(val).expect("deserialize");
        assert_eq!(roundtrip, env);
    }

    #[test]
    fn v050_optional_fields_serialize_roundtrip_and_accept_nulls() {
        let env = ErrorEnvelope::invalid_query("missing query", None)
            .with_field("query")
            .with_expected_schema(json!({
                "type": "object",
                "required": ["query"]
            }))
            .with_exit_code(2);
        let val = env.to_json_value();
        assert_eq!(val["error"]["field"], json!("query"));
        assert_eq!(
            val["error"]["expected_schema"],
            json!({ "type": "object", "required": ["query"] })
        );
        assert_eq!(val["exit_code"], json!(2));

        let roundtrip: ErrorEnvelope = serde_json::from_value(val).expect("roundtrip");
        assert_eq!(roundtrip, env);

        let with_nulls = json!({
            "error": {
                "code": "INVALID_ARGS",
                "message": "bad args",
                "retryable": false,
                "did_you_mean": null,
                "retry_example": null,
                "hint": "Check arguments.",
                "expected_schema": null,
                "field": null
            },
            "exit_code": null
        });
        let parsed: ErrorEnvelope = serde_json::from_value(with_nulls).expect("parse nulls");
        assert_eq!(parsed.error.expected_schema, None);
        assert_eq!(parsed.error.field, None);
        assert_eq!(parsed.exit_code, None);
    }

    #[test]
    fn retryable_flags_prevent_non_retryable_loops() {
        assert!(
            !ErrorEnvelope::invalid_flag("--limt", vec!["--limit".into()], None)
                .error
                .retryable
        );
        assert!(
            !ErrorEnvelope::invalid_query("empty query", None)
                .error
                .retryable
        );
        assert!(!ErrorEnvelope::not_found("gone", "stop").error.retryable);
        assert!(
            !ErrorEnvelope::blocked_captcha("captcha", "use browser")
                .error
                .retryable
        );
        assert!(!ErrorEnvelope::internal("bug").error.retryable);

        assert!(ErrorEnvelope::rate_limited("429", "wait").error.retryable);
        assert!(
            ErrorEnvelope::upstream_timeout("timed out", None)
                .error
                .retryable
        );
        assert!(
            ErrorEnvelope::network_error("reset", "retry")
                .error
                .retryable
        );
    }

    #[test]
    fn invalid_flag_includes_did_you_mean_and_retry_example() {
        let env = ErrorEnvelope::invalid_flag(
            "--limt",
            vec!["--limit".to_string()],
            Some("bs search \"rust\" --limit 5".to_string()),
        );
        let val = env.to_json_value();
        assert_eq!(val["error"]["code"], json!("INVALID_FLAG"));
        assert_eq!(val["error"]["did_you_mean"], json!(["--limit"]));
        assert_eq!(
            val["error"]["retry_example"],
            json!("bs search \"rust\" --limit 5")
        );
        assert!(
            val["error"]["hint"]
                .as_str()
                .expect("hint")
                .contains("--limit")
        );
    }

    #[test]
    fn levenshtein_and_did_you_mean_handle_typos_and_unicode() {
        assert_eq!(levenshtein("", ""), 0);
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        assert_eq!(levenshtein("café", "cafe"), 1);

        let candidates = ["--limit", "--lang", "--format", "--timeout", "--no-cache"];
        assert_eq!(
            did_you_mean("--limt", &candidates, 2, 3),
            vec!["--limit".to_string()]
        );
        assert!(did_you_mean("--zzzzzzzz", &candidates, 2, 3).is_empty());
        assert_eq!(
            did_you_mean("--LIMIT", &candidates, 0, 3),
            vec!["--limit".to_string()]
        );
    }

    #[test]
    fn empty_state_meta_always_emits_array_and_broadens_site_or_quotes() {
        let site_meta = EmptyStateMeta::for_query(
            "site:example.com rust async",
            Some("site:example.com rust async".to_string()),
        );
        let val = serde_json::to_value(&site_meta).expect("serialize");
        assert!(val["broadening_suggestions"].is_array());
        assert!(!site_meta.broadening_suggestions.is_empty());
        assert_eq!(site_meta.retry_example.as_deref(), Some("rust async"));

        let empty_default = EmptyStateMeta::default();
        let def_val = serde_json::to_value(&empty_default).expect("serialize");
        assert_eq!(def_val["broadening_suggestions"], json!([]));
    }
}

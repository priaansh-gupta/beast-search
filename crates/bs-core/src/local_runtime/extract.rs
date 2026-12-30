#![forbid(unsafe_code)]
//! Deterministic rule-based extraction fallback with mandatory untrusted-data framing.
//!
//! Extracts titles, key facts, numeric lines, and URLs without external assets
//! or native dependencies. Every returned payload passes through
//! [`crate::compact::delimit_untrusted`] before leaving this module.

use std::collections::HashSet;
use std::future::Future;

use serde::{Deserialize, Serialize};

use crate::compact::{
    CompactOptions, compact_output, delimit_untrusted, estimate_tokens, neutralize_delimiter,
    truncate_chars,
};

use super::{
    INFERENCE_TIMEOUT_MS, LocalRuntimeError, MAX_CONTEXT_TOKENS, run_guarded_with_timeout_ms,
};

const DEFAULT_MAX_FACTS: usize = 8;
const DEFAULT_MAX_NUMERIC_LINES: usize = 8;
const DEFAULT_MAX_URLS: usize = 16;
const MAX_TITLE_CHARS: usize = 160;
const MIN_FACT_CHARS: usize = 12;
const MAX_FACT_CHARS: usize = 320;
/// Mode identifier returned when deterministic rule-based extraction runs.
pub const FALLBACK_MODE_LABEL: &str = "deterministic_fallback";

/// Options controlling deterministic extraction fallback and untrusted framing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractFallbackOptions {
    /// Source identifier embedded in the untrusted-data boundary tag.
    pub source: String,
    /// Maximum number of key factual lines captured.
    pub max_facts: usize,
    /// Maximum number of numeric lines captured.
    pub max_numeric_lines: usize,
    /// Maximum number of unique URLs captured.
    pub max_urls: usize,
    /// Optional character limit applied to the inner summary before framing.
    pub max_chars: Option<usize>,
    /// Maximum estimated input tokens inspected (hard-capped at [`MAX_CONTEXT_TOKENS`]).
    pub max_context_tokens: usize,
}

impl Default for ExtractFallbackOptions {
    fn default() -> Self {
        Self {
            source: "local-extract".to_string(),
            max_facts: DEFAULT_MAX_FACTS,
            max_numeric_lines: DEFAULT_MAX_NUMERIC_LINES,
            max_urls: DEFAULT_MAX_URLS,
            max_chars: None,
            max_context_tokens: MAX_CONTEXT_TOKENS,
        }
    }
}

impl ExtractFallbackOptions {
    /// Creates options bound to a specific untrusted `source` label.
    #[must_use]
    pub fn for_source(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            ..Self::default()
        }
    }
}

/// Deterministic structured extraction output with mandatory untrusted-data framing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedPayload {
    /// Extracted title line, if one was identified.
    pub title: Option<String>,
    /// High-signal factual lines extracted from the bounded input.
    pub key_facts: Vec<String>,
    /// Lines containing numeric values outside embedded URLs.
    pub numeric_lines: Vec<String>,
    /// Deduplicated HTTP(S) URLs found in the bounded input.
    pub urls: Vec<String>,
    /// True when the input exceeded the configured context token cap.
    pub truncated: bool,
    /// Execution mode identifier (e.g., `"deterministic_fallback"` or `"local_runtime"`).
    pub mode: String,
    /// Rendered payload always wrapped in [`crate::compact::delimit_untrusted`].
    pub framed_text: String,
}

/// Runs deterministic rule-based extraction on `text`, honoring the hard
/// [`MAX_CONTEXT_TOKENS`] cap and wrapping the result in [`delimit_untrusted`].
#[must_use]
pub fn extract_deterministic(text: &str, opts: &ExtractFallbackOptions) -> ExtractedPayload {
    let cap_tokens = opts.max_context_tokens.min(MAX_CONTEXT_TOKENS);
    let (bounded, truncated) = if cap_tokens == 0 {
        (String::new(), !text.is_empty())
    } else if estimate_tokens(text) > cap_tokens {
        let compact_opts = CompactOptions {
            text_only: false,
            max_chars: None,
            budget_tokens: Some(cap_tokens),
            keep_urls: true,
        };
        (compact_output(text, &compact_opts), true)
    } else {
        (text.to_string(), false)
    };

    let mut title: Option<String> = None;
    let mut key_facts: Vec<String> = Vec::new();
    let mut numeric_lines: Vec<String> = Vec::new();
    let mut urls: Vec<String> = Vec::new();

    let mut seen_facts: HashSet<String> = HashSet::new();
    let mut seen_numeric: HashSet<String> = HashSet::new();
    let mut seen_urls: HashSet<String> = HashSet::new();

    for raw_line in bounded.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || is_fence_or_rule(trimmed) {
            continue;
        }

        // Collect URLs even from lines that also contribute to other buckets.
        if urls.len() < opts.max_urls {
            extract_urls_from_line(trimmed, opts.max_urls, &mut seen_urls, &mut urls);
        }

        // Identify the document title once from heading, HTML title, or short opening line.
        if title.is_none()
            && let Some(candidate) = parse_title_candidate(trimmed)
        {
            title = Some(neutralize_delimiter(&candidate));
            continue;
        }

        let cleaned = strip_list_prefix(trimmed);
        let safe_line = neutralize_delimiter(cleaned);

        if title.as_deref() == Some(safe_line.as_str()) {
            continue;
        }

        if numeric_lines.len() < opts.max_numeric_lines
            && is_numeric_line(cleaned)
            && seen_numeric.insert(safe_line.clone())
        {
            numeric_lines.push(safe_line.clone());
        }

        if key_facts.len() < opts.max_facts
            && is_fact_line(cleaned)
            && seen_facts.insert(safe_line.clone())
        {
            key_facts.push(safe_line);
        }
    }

    let rendered = render_summary(
        title.as_deref(),
        &key_facts,
        &numeric_lines,
        &urls,
        &bounded,
        opts.max_chars,
    );
    let framed_text = delimit_untrusted(&opts.source, &rendered);

    ExtractedPayload {
        title,
        key_facts,
        numeric_lines,
        urls,
        truncated,
        mode: FALLBACK_MODE_LABEL.to_string(),
        framed_text,
    }
}

/// Convenience helper returning only the framed deterministic extraction summary.
#[must_use]
pub fn extract_framed_text(source: &str, text: &str) -> String {
    extract_deterministic(text, &ExtractFallbackOptions::for_source(source)).framed_text
}

/// Executes an optional async extraction future under the process-wide concurrency
/// limiter and [`INFERENCE_TIMEOUT_MS`] deadline, falling back cleanly to
/// [`extract_deterministic`] on timeout or error.
///
/// Regardless of which path succeeds, the returned `framed_text` is always
/// wrapped via [`delimit_untrusted`].
pub async fn extract_with_timeout_fallback<F>(
    text: &str,
    opts: &ExtractFallbackOptions,
    future: F,
) -> ExtractedPayload
where
    F: Future<Output = Result<String, LocalRuntimeError>>,
{
    extract_with_timeout_ms_fallback(text, opts, INFERENCE_TIMEOUT_MS, future).await
}

/// Same as [`extract_with_timeout_fallback`] with an explicit deadline in milliseconds.
pub async fn extract_with_timeout_ms_fallback<F>(
    text: &str,
    opts: &ExtractFallbackOptions,
    timeout_ms: u64,
    future: F,
) -> ExtractedPayload
where
    F: Future<Output = Result<String, LocalRuntimeError>>,
{
    match run_guarded_with_timeout_ms(timeout_ms, future).await {
        Ok(Ok(raw)) => {
            let trimmed = raw.trim();
            let body = match opts.max_chars {
                Some(max) => truncate_chars(trimmed, max),
                None => trimmed,
            };
            let framed_text = delimit_untrusted(&opts.source, body);
            ExtractedPayload {
                title: None,
                key_facts: Vec::new(),
                numeric_lines: Vec::new(),
                urls: Vec::new(),
                truncated: false,
                mode: "local_runtime".to_string(),
                framed_text,
            }
        }
        Ok(Err(_)) | Err(_) => extract_deterministic(text, opts),
    }
}

fn is_fence_or_rule(trimmed: &str) -> bool {
    trimmed.starts_with("```")
        || trimmed.starts_with("~~~")
        || (trimmed.len() >= 3
            && trimmed
                .bytes()
                .all(|b| matches!(b, b'-' | b'*' | b'_' | b' ' | b'\t')))
}

fn parse_title_candidate(trimmed: &str) -> Option<String> {
    if trimmed.starts_with('#') {
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) {
            let rest = trimmed[hashes..].trim().trim_end_matches('#').trim();
            if !rest.is_empty() {
                return Some(truncate_chars(rest, MAX_TITLE_CHARS).to_string());
            }
        }
    }

    if let Some(html_title) = extract_html_title(trimmed) {
        return Some(truncate_chars(&html_title, MAX_TITLE_CHARS).to_string());
    }

    let is_url_only = trimmed.starts_with("http://") || trimmed.starts_with("https://");
    let is_list_item = trimmed.starts_with("- ") || trimmed.starts_with("* ");
    if !is_url_only && !is_list_item && trimmed.chars().count() <= MAX_TITLE_CHARS {
        return Some(trimmed.to_string());
    }
    None
}

fn extract_html_title(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    let start_tag = lower.find("<title")?;
    let after_open = line.get(start_tag..)?;
    let open_end = after_open.find('>')?;
    let inner_and_rest = after_open.get(open_end + 1..)?;
    let lower_rest = inner_and_rest.to_ascii_lowercase();
    let close_idx = lower_rest.find("</title>")?;
    let inner = inner_and_rest[..close_idx].trim();
    if inner.is_empty() {
        None
    } else {
        Some(inner.to_string())
    }
}

fn strip_list_prefix(trimmed: &str) -> &str {
    for prefix in ["- ", "* ", "• ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return rest.trim();
        }
    }
    let digit_count = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    if digit_count > 0
        && let Some(rest) = trimmed.get(digit_count..)
        && let Some(after_sep) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))
    {
        return after_sep.trim();
    }
    trimmed
}

fn extract_urls_from_line(
    line: &str,
    max_urls: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<String>,
) {
    let mut rest = line;
    while out.len() < max_urls {
        let next_http = rest.find("http://");
        let next_https = rest.find("https://");
        let idx = match (next_http, next_https) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => break,
        };
        let after = &rest[idx..];
        let raw_len = after
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        ')' | '(' | '<' | '>' | '"' | '\'' | '[' | ']' | '{' | '}' | '|'
                    )
            })
            .unwrap_or(after.len());
        let candidate = after[..raw_len].trim_end_matches(['.', ',', ';', ':', '!', '?']);
        if candidate.len() > "https://".len() {
            let safe = neutralize_delimiter(candidate);
            if seen.insert(safe.clone()) {
                out.push(safe);
            }
        }
        rest = &after[raw_len.max(1)..];
    }
}

fn strip_urls(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while !rest.is_empty() {
        let next_http = rest.find("http://");
        let next_https = rest.find("https://");
        let idx = match (next_http, next_https) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => {
                out.push_str(rest);
                break;
            }
        };
        out.push_str(&rest[..idx]);
        let after = &rest[idx..];
        let raw_len = after
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        ')' | '(' | '<' | '>' | '"' | '\'' | '[' | ']' | '{' | '}' | '|'
                    )
            })
            .unwrap_or(after.len());
        rest = &after[raw_len.max(1)..];
    }
    out
}

fn is_numeric_line(cleaned: &str) -> bool {
    let without_urls = strip_urls(cleaned);
    let trimmed = without_urls.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed.bytes().any(|b| b.is_ascii_digit())
}

fn is_fact_line(cleaned: &str) -> bool {
    let char_count = cleaned.chars().count();
    if !(MIN_FACT_CHARS..=MAX_FACT_CHARS).contains(&char_count) {
        return false;
    }
    if cleaned.starts_with("http://") || cleaned.starts_with("https://") {
        return false;
    }
    let words = cleaned.split_whitespace().count();
    words >= 4
        || cleaned.contains(": ")
        || cleaned.ends_with('.')
        || cleaned.ends_with('!')
        || cleaned.ends_with('?')
}

fn render_summary(
    title: Option<&str>,
    key_facts: &[String],
    numeric_lines: &[String],
    urls: &[String],
    bounded: &str,
    max_chars: Option<usize>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(t) = title {
        parts.push(format!("Title: {t}"));
    }
    if !key_facts.is_empty() {
        let mut block = String::from("Key Facts:");
        for fact in key_facts {
            block.push_str("\n- ");
            block.push_str(fact);
        }
        parts.push(block);
    }
    if !numeric_lines.is_empty() {
        let mut block = String::from("Numeric Lines:");
        for line in numeric_lines {
            block.push_str("\n- ");
            block.push_str(line);
        }
        parts.push(block);
    }
    if !urls.is_empty() {
        let mut block = String::from("URLs:");
        for url in urls {
            block.push_str("\n- ");
            block.push_str(url);
        }
        parts.push(block);
    }

    let mut rendered = if parts.is_empty() {
        neutralize_delimiter(bounded.trim())
    } else {
        parts.join("\n\n")
    };

    if let Some(cap) = max_chars {
        rendered = truncate_chars(&rendered, cap).to_string();
    }
    rendered
}

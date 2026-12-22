//! HTTP content-negotiation helpers for `Accept: text/markdown` edge responses.
//!
//! Parses `Content-Type`, `X-Markdown-Tokens`, `Content-Signal`, and `Vary`
//! headers so callers can detect when an origin or CDN returned negotiated
//! Markdown directly instead of HTML.

use serde::{Deserialize, Serialize};

/// Recommended `Accept` header value requesting Markdown with HTML fallback.
pub const ACCEPT_MARKDOWN_HEADER: &str =
    "text/markdown, text/html;q=0.9, application/xhtml+xml;q=0.8, */*;q=0.1";

/// Parsed `Content-Signal` directive flags (`search`, `ai-train`, `ai-input`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentSignal {
    /// Whether indexing/search use is permitted (`search=yes` / `search=no`).
    pub search: Option<bool>,
    /// Whether model training is permitted (`ai-train=yes` / `ai-train=no`).
    pub ai_train: Option<bool>,
    /// Whether real-time AI input/RAG use is permitted (`ai-input=yes` / `ai-input=no`).
    pub ai_input: Option<bool>,
    /// Raw header value preserved for diagnostics.
    pub raw: Option<String>,
}

/// Metadata extracted from HTTP response headers for Markdown negotiation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkdownNegotiation {
    /// `true` when `Content-Type` media type is `text/markdown`.
    pub is_markdown: bool,
    /// Optional server-reported token estimate from `X-Markdown-Tokens`.
    pub markdown_tokens: Option<u64>,
    /// Parsed `Content-Signal` directives if present.
    pub content_signal: ContentSignal,
    /// `true` when `Vary` includes `Accept` (or `*`).
    pub vary_accept: bool,
}

impl MarkdownNegotiation {
    /// Returns `true` if the origin negotiated Markdown cleanly and does not
    /// explicitly forbid search indexing via `Content-Signal: search=no`.
    #[must_use]
    pub const fn allows_search(&self) -> bool {
        !matches!(self.content_signal.search, Some(false))
    }

    /// Returns `true` if `Content-Signal` permits AI input (`ai-input=yes` or unset).
    #[must_use]
    pub const fn allows_ai_input(&self) -> bool {
        !matches!(self.content_signal.ai_input, Some(false))
    }

    /// Returns `true` if `Content-Signal` permits AI training (`ai-train=yes` or unset).
    #[must_use]
    pub const fn allows_ai_train(&self) -> bool {
        !matches!(self.content_signal.ai_train, Some(false))
    }
}

/// Returns `true` when `content_type` has media type `text/markdown`
/// (case-insensitive, ignoring parameters such as `; charset=utf-8`).
#[must_use]
pub fn is_markdown_content_type(content_type: &str) -> bool {
    content_type
        .split(';')
        .next()
        .is_some_and(|media| media.trim().eq_ignore_ascii_case("text/markdown"))
}

/// Parses a `Content-Signal` header value such as `ai-train=no, search=yes, ai-input=yes`.
#[must_use]
pub fn parse_content_signal(value: &str) -> ContentSignal {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return ContentSignal::default();
    }

    let mut signal = ContentSignal {
        raw: Some(trimmed.to_owned()),
        ..ContentSignal::default()
    };

    for part in trimmed.split(',') {
        let entry = part.trim();
        let Some((key, val)) = entry.split_once('=') else {
            continue;
        };
        let parsed = parse_signal_bool(val.trim());
        let Some(flag) = parsed else {
            continue;
        };
        let k = key.trim();
        if k.eq_ignore_ascii_case("search") {
            signal.search = Some(flag);
        } else if k.eq_ignore_ascii_case("ai-train") {
            signal.ai_train = Some(flag);
        } else if k.eq_ignore_ascii_case("ai-input") {
            signal.ai_input = Some(flag);
        }
    }

    signal
}

fn parse_signal_bool(raw: &str) -> Option<bool> {
    if raw.eq_ignore_ascii_case("yes") || raw.eq_ignore_ascii_case("true") || raw == "1" {
        Some(true)
    } else if raw.eq_ignore_ascii_case("no") || raw.eq_ignore_ascii_case("false") || raw == "0" {
        Some(false)
    } else {
        None
    }
}

/// Parses HTTP response headers (case-insensitive names) into [`MarkdownNegotiation`].
#[must_use]
pub fn parse_markdown_headers<I, K, V>(headers: I) -> MarkdownNegotiation
where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<str>,
{
    let mut meta = MarkdownNegotiation::default();

    for (name, value) in headers {
        let k = name.as_ref().trim();
        let v = value.as_ref().trim();

        if k.eq_ignore_ascii_case("content-type") {
            if is_markdown_content_type(v) {
                meta.is_markdown = true;
            }
        } else if k.eq_ignore_ascii_case("x-markdown-tokens") {
            if let Ok(tokens) = v.parse::<u64>() {
                meta.markdown_tokens = Some(tokens);
            }
        } else if k.eq_ignore_ascii_case("content-signal") {
            let parsed = parse_content_signal(v);
            if parsed.search.is_some() {
                meta.content_signal.search = parsed.search;
            }
            if parsed.ai_train.is_some() {
                meta.content_signal.ai_train = parsed.ai_train;
            }
            if parsed.ai_input.is_some() {
                meta.content_signal.ai_input = parsed.ai_input;
            }
            if let Some(raw) = parsed.raw {
                meta.content_signal.raw = match meta.content_signal.raw {
                    Some(existing) => Some(format!("{existing}, {raw}")),
                    None => Some(raw),
                };
            }
        } else if k.eq_ignore_ascii_case("vary")
            && v.split(',').any(|tok| {
                let t = tok.trim();
                t.eq_ignore_ascii_case("accept") || t == "*"
            })
        {
            meta.vary_accept = true;
        }
    }

    meta
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_edge_markdown_headers_and_signals() {
        let headers = [
            ("Content-Type", "text/markdown; charset=utf-8"),
            ("X-Markdown-Tokens", "412"),
            ("Content-Signal", "ai-train=no, search=yes, ai-input=yes"),
            ("Vary", "Accept-Encoding, Accept"),
        ];

        let meta = parse_markdown_headers(headers);
        assert!(meta.is_markdown);
        assert_eq!(meta.markdown_tokens, Some(412));
        assert!(meta.vary_accept);
        assert_eq!(meta.content_signal.search, Some(true));
        assert_eq!(meta.content_signal.ai_train, Some(false));
        assert_eq!(meta.content_signal.ai_input, Some(true));
        assert!(meta.allows_search());
        assert!(meta.allows_ai_input());
        assert!(!meta.allows_ai_train());
    }

    #[test]
    fn handles_html_fallback_and_invalid_tokens() {
        let headers = [
            ("content-type", "text/html; charset=utf-8"),
            ("x-markdown-tokens", "not-a-number"),
            ("content-signal", "search=no, unknown=maybe"),
        ];

        let meta = parse_markdown_headers(headers);
        assert!(!meta.is_markdown);
        assert_eq!(meta.markdown_tokens, None);
        assert!(!meta.vary_accept);
        assert!(!meta.allows_search());
        assert!(meta.allows_ai_train());
    }

    #[test]
    fn content_type_check_is_case_insensitive() {
        assert!(is_markdown_content_type("Text/Markdown; charset=UTF-8"));
        assert!(is_markdown_content_type("text/markdown"));
        assert!(!is_markdown_content_type("text/markdown-extra"));
        assert!(!is_markdown_content_type("text/html"));
    }
}

#![forbid(unsafe_code)]
//! Search query validation and plain-text output formatting.

use bs_core::{
    BeastError, Result,
    traits::{SearchInfobox, SearchResult},
};

/// Default maximum number of search hits returned when unspecified.
pub const DEFAULT_LIMIT: usize = 8;

/// Hard upper bound on search hits returned per query.
pub const MAX_LIMIT: usize = 20;

/// Maximum Unicode character length of a formatted snippet or answer before `"…"`.
pub const MAX_SNIPPET: usize = 500;

/// Validates and normalizes a raw search query.
///
/// Trims surrounding whitespace, rejects empty queries with
/// [`BeastError::SearchEmptyQuery`], and rejects `"!!"` bang shortcuts with
/// [`BeastError::SearchBangUnsupported`].
///
/// # Errors
///
/// Returns [`BeastError::SearchEmptyQuery`] or [`BeastError::SearchBangUnsupported`].
///
/// # Examples
///
/// ```
/// use bs_search::validate_query;
///
/// assert_eq!(validate_query("  rust lang  ").unwrap(), "rust lang");
/// assert!(validate_query("   ").is_err());
/// assert!(validate_query("!! rust").is_err());
/// ```
pub fn validate_query(query: &str) -> Result<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(BeastError::SearchEmptyQuery);
    }
    if trimmed.contains("!!") {
        return Err(BeastError::SearchBangUnsupported);
    }
    Ok(trimmed.to_string())
}

/// Collapses whitespace runs and truncates to [`MAX_SNIPPET`] characters with `"…"`.
///
/// # Examples
///
/// ```
/// use bs_search::clean_snippet;
///
/// assert_eq!(clean_snippet("  hello \n  world  "), "hello world");
/// ```
#[must_use]
pub fn clean_snippet(text: &str) -> String {
    let mut collapsed = String::new();
    for word in text.split_whitespace() {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }

    if let Some((cutoff_byte, _)) = collapsed.char_indices().nth(MAX_SNIPPET) {
        let mut out = String::with_capacity(cutoff_byte + '…'.len_utf8());
        out.push_str(&collapsed[..cutoff_byte]);
        out.push('…');
        out
    } else {
        collapsed
    }
}

/// Formats a [`SearchResult`] into compact plain-text presentation.
///
/// Clamps `limit` to `1..=MAX_LIMIT`, emits `answers`, `infoboxes`, and numbered
/// `1. Title\n   URL\n   Snippet` blocks separated by `\n\n`, or falls back to
/// `"No results found"` (with failed engine diagnostics when present).
///
/// # Examples
///
/// ```
/// use bs_core::traits::{SearchHit, SearchResult};
/// use bs_search::format_search_result;
///
/// let res = SearchResult {
///     query: "rust".to_string(),
///     hits: vec![SearchHit {
///         title: "Rust".to_string(),
///         url: "https://www.rust-lang.org/".to_string(),
///         snippet: "Systems programming.".to_string(),
///         engine: "duckduckgo".to_string(),
///         score: 1.0,
///     }],
///     ..SearchResult::default()
/// };
/// let text = format_search_result(&res, 8);
/// assert!(text.starts_with("1. Rust\n   https://www.rust-lang.org/"));
/// ```
#[must_use]
pub fn format_search_result(res: &SearchResult, limit: usize) -> String {
    let clamped_limit = limit.clamp(1, MAX_LIMIT);
    let mut blocks: Vec<String> = Vec::new();

    for answer in &res.answers {
        let cleaned = clean_snippet(answer);
        if !cleaned.is_empty() {
            blocks.push(cleaned);
        }
    }

    for box_item in &res.infoboxes {
        if let Some(formatted) = format_infobox(box_item) {
            blocks.push(formatted);
        }
    }

    let valid_hits = res.hits.iter().filter(|h| !h.url.is_empty());
    for (idx, hit) in valid_hits.take(clamped_limit).enumerate() {
        let rank = idx + 1;
        let title = clean_snippet(&hit.title);
        let display_title = if title.is_empty() {
            hit.url.as_str()
        } else {
            title.as_str()
        };
        let snippet = clean_snippet(&hit.snippet);
        let mut entry = format!("{rank}. {display_title}\n   {}", hit.url);
        if !snippet.is_empty() {
            entry.push_str("\n   ");
            entry.push_str(&snippet);
        }
        blocks.push(entry);
    }

    if !blocks.is_empty() {
        return blocks.join("\n\n");
    }

    if res.unresponsive_engines.is_empty() {
        "No results found".to_string()
    } else {
        let failures: Vec<String> = res
            .unresponsive_engines
            .iter()
            .filter(|(engine, reason)| !engine.is_empty() || !reason.is_empty())
            .map(|(engine, reason)| {
                if engine.is_empty() {
                    reason.clone()
                } else if reason.is_empty() {
                    engine.clone()
                } else {
                    format!("{engine}: {reason}")
                }
            })
            .collect();
        if failures.is_empty() {
            "No results found".to_string()
        } else {
            format!(
                "No results found. Engines that failed: {}",
                failures.join("; ")
            )
        }
    }
}

fn format_infobox(box_item: &SearchInfobox) -> Option<String> {
    let content = clean_snippet(&box_item.content);
    if content.is_empty() {
        return None;
    }
    let title = clean_snippet(&box_item.title);
    if title.is_empty() {
        Some(content)
    } else {
        Some(format!("{title}: {content}"))
    }
}

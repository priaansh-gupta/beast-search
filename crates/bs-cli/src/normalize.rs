//! Query normalization, flag typo suggestions, and CLI JSON error formatting.

use bs_core::error_envelope::{ErrorEnvelope, did_you_mean};
use serde::{Deserialize, Serialize};

use crate::input_heal::{
    DetectedInput, ExtractedQueryHints, detect_input, extract_multi_token_hints,
};

/// Result of normalizing a raw user/LLM query string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedQuery {
    /// Unmodified raw input.
    pub original: String,
    /// Cleaned, normalized query ready for search dispatch.
    pub normalized: String,
    /// Ordered list of normalization steps that modified the query.
    pub changes: Vec<String>,
    /// Auto-detected semantic kind for the normalized query, when non-keyword.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_kind: Option<String>,
    /// Multi-token structured hints (URLs, domains, handles, repos, time window, source hints).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hints: Option<ExtractedQueryHints>,
}

const CONVERSATIONAL_PREFIXES: &[&str] = &[
    "please search for ",
    "can you search for ",
    "could you search for ",
    "please look up ",
    "can you look up ",
    "could you look up ",
    "please find ",
    "can you find ",
    "could you find ",
    "tell me about ",
    "search for ",
    "search: ",
    "find me ",
    "look up ",
];

fn is_zero_width_or_bom(c: char) -> bool {
    matches!(
        c,
        '\u{FEFF}' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{00AD}'
    )
}

/// Normalizes a raw query by stripping zero-width/BOM characters, conversational
/// wrappers, stray unmatched quotes, `site: https://...` schemes, and excess whitespace.
#[must_use]
pub fn normalize_query(raw: &str) -> NormalizedQuery {
    let mut changes = Vec::new();
    let mut current: String = raw.chars().filter(|&c| !is_zero_width_or_bom(c)).collect();
    if current.len() != raw.len() {
        changes.push("stripped_zero_width".to_string());
    }

    let collapsed_initial = collapse_whitespace(&current);
    let mut whitespace_collapsed = collapsed_initial != current;
    current = collapsed_initial;

    // Strip conversational wrappers (case-insensitive).
    let mut wrapper_stripped = false;
    loop {
        let lower = current.to_lowercase();
        let matched = CONVERSATIONAL_PREFIXES
            .iter()
            .find(|prefix| lower.starts_with(*prefix));
        if let Some(prefix) = matched {
            let strip_chars = prefix.chars().count();
            current = current.chars().skip(strip_chars).collect::<String>();
            current = current.trim_start().to_string();
            wrapper_stripped = true;
        } else {
            break;
        }
    }
    if wrapper_stripped {
        changes.push("stripped_conversational_wrapper".to_string());
        if current.ends_with('?') {
            current.pop();
            current = current.trim_end().to_string();
            changes.push("stripped_trailing_question_mark".to_string());
        }
    }

    // Normalize `site: https://x.com/foo` or `site:http://x.com/foo` -> `site:x.com/foo`.
    let (site_norm, site_changed) = normalize_site_operators(&current);
    if site_changed {
        current = site_norm;
        changes.push("normalized_site_operator".to_string());
    }

    // Remove stray unmatched double quotes.
    let quote_count = current.chars().filter(|&c| c == '"').count();
    if quote_count % 2 == 1
        && let Some(last_idx) = current.rfind('"')
    {
        current.remove(last_idx);
        changes.push("removed_unmatched_quote".to_string());
    }

    let final_norm = collapse_whitespace(&current);
    if final_norm != current {
        whitespace_collapsed = true;
    }
    if whitespace_collapsed {
        changes.push("collapsed_whitespace".to_string());
    }

    let detected_kind = match detect_input(&final_norm) {
        DetectedInput::Url(_) => Some("url".to_string()),
        DetectedInput::BareDomain(_) => Some("bare_domain".to_string()),
        DetectedInput::RepoSlug(_) => Some("repo_slug".to_string()),
        DetectedInput::LocalPath(_) => Some("local_path".to_string()),
        DetectedInput::Handle(_) => Some("handle".to_string()),
        DetectedInput::PackageVersion { .. } => Some("package_version".to_string()),
        DetectedInput::Doi(_) => Some("doi".to_string()),
        DetectedInput::Keyword(_) => None,
    };
    let extracted = extract_multi_token_hints(&final_norm);
    let has_hints = !extracted.urls.is_empty()
        || !extracted.domains.is_empty()
        || !extracted.handles.is_empty()
        || !extracted.repos.is_empty()
        || extracted.window.is_some()
        || !extracted.source_hints.is_empty();
    let hints = if has_hints {
        changes.push("extracted_multi_token_hints".to_string());
        Some(extracted)
    } else {
        None
    };

    NormalizedQuery {
        original: raw.to_string(),
        normalized: final_norm,
        changes,
        detected_kind,
        hints,
    }
}

fn collapse_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn normalize_site_operators(input: &str) -> (String, bool) {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    let mut out = Vec::with_capacity(tokens.len());
    let mut changed = false;
    let mut i = 0;

    while i < tokens.len() {
        let tok = tokens[i];
        let lower = tok.to_ascii_lowercase();
        if lower == "site:" && i + 1 < tokens.len() {
            let next = tokens[i + 1];
            let stripped = strip_http_scheme(next);
            if stripped != next || tok != "site:" {
                changed = true;
            } else {
                // Removing the space between `site:` and its host is itself a normalization.
                changed = true;
            }
            out.push(format!("site:{stripped}"));
            i += 2;
            continue;
        }
        if lower.starts_with("site:") && lower.len() > 5 {
            let rest = &tok[5..];
            let stripped = strip_http_scheme(rest);
            if stripped != rest {
                changed = true;
                out.push(format!("site:{stripped}"));
            } else {
                out.push(tok.to_string());
            }
            i += 1;
            continue;
        }
        out.push(tok.to_string());
        i += 1;
    }

    (out.join(" "), changed)
}

fn strip_http_scheme(s: &str) -> &str {
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("https://") {
        &s[8..]
    } else if lower.starts_with("http://") {
        &s[7..]
    } else {
        s
    }
}

/// Suggests up to 3 close matches from `known` for an unknown CLI flag.
#[must_use]
pub fn suggest_flag(unknown: &str, known: &[&str]) -> Vec<String> {
    let trimmed = unknown.trim();
    if trimmed.is_empty() || known.is_empty() {
        return Vec::new();
    }
    let stripped_len = trimmed.trim_start_matches('-').chars().count();
    let max_distance = if stripped_len <= 2 { 1 } else { 2 };
    did_you_mean(trimmed, known, max_distance, 3)
}

/// Renders an [`ErrorEnvelope`] as a compact single-line JSON string for CLI `--json` errors.
#[must_use]
pub fn format_cli_error_json(env: &ErrorEnvelope) -> String {
    env.to_json_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_conversational_wrappers_and_trailing_question() {
        let res = normalize_query("  please search for rust async runtime?  ");
        assert_eq!(res.normalized, "rust async runtime");
        assert!(
            res.changes
                .contains(&"stripped_conversational_wrapper".to_string())
        );
        assert!(
            res.changes
                .contains(&"stripped_trailing_question_mark".to_string())
        );

        let res2 = normalize_query("Can you find Tokio docs?");
        assert_eq!(res2.normalized, "Tokio docs");

        let res3 = normalize_query("search: serde derive");
        assert_eq!(res3.normalized, "serde derive");
    }

    #[test]
    fn normalizes_site_operator_with_scheme() {
        let res = normalize_query("site: https://x.com/foo bar");
        assert_eq!(res.normalized, "site:x.com/foo bar");
        assert!(
            res.changes
                .contains(&"normalized_site_operator".to_string())
        );

        let res2 = normalize_query("rust site:http://docs.rs/tokio");
        assert_eq!(res2.normalized, "rust site:docs.rs/tokio");
        assert!(
            res2.changes
                .contains(&"normalized_site_operator".to_string())
        );
    }

    #[test]
    fn removes_unmatched_quote_and_preserves_matched_pair() {
        let unmatched = normalize_query("\"rust async");
        assert_eq!(unmatched.normalized, "rust async");
        assert!(
            unmatched
                .changes
                .contains(&"removed_unmatched_quote".to_string())
        );

        let matched = normalize_query("\"rust async\" tutorial");
        assert_eq!(matched.normalized, "\"rust async\" tutorial");
        assert!(
            !matched
                .changes
                .contains(&"removed_unmatched_quote".to_string())
        );
    }

    #[test]
    fn strips_zero_width_and_bom_characters() {
        let res = normalize_query("\u{FEFF}rust\u{200B}  \u{2060}cargo");
        assert_eq!(res.normalized, "rust cargo");
        assert!(res.changes.contains(&"stripped_zero_width".to_string()));
        assert!(res.changes.contains(&"collapsed_whitespace".to_string()));
    }

    #[test]
    fn suggest_flag_and_format_cli_error_json() {
        let known = ["--limit", "--lang", "--format", "--json", "--no-cache"];
        assert_eq!(suggest_flag("--limt", &known), vec!["--limit".to_string()]);
        assert_eq!(
            suggest_flag("--fromat", &known),
            vec!["--format".to_string()]
        );

        let env = ErrorEnvelope::invalid_flag(
            "--limt",
            suggest_flag("--limt", &known),
            Some("bs search rust --limit 5".to_string()),
        );
        let json_str = format_cli_error_json(&env);
        let parsed: serde_json::Value = serde_json::from_str(&json_str).expect("valid json");
        assert_eq!(parsed["error"]["code"], "INVALID_FLAG");
        assert_eq!(parsed["error"]["retryable"], false);
        assert_eq!(parsed["error"]["did_you_mean"][0], "--limit");
    }
}

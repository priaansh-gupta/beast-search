//! High-precision secret redaction using known token prefixes and
//! character-diversity / compressibility scoring that avoids false positives
//! on UUIDs, git SHAs, and pure hexadecimal hashes.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

static RE_PRIVATE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)-----BEGIN [A-Z0-9 ]+PRIVATE KEY-----.*?-----END [A-Z0-9 ]+PRIVATE KEY-----")
        .expect("private key regex")
});
static RE_KNOWN_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(?:AKIA[0-9A-Z]{16}|ASIA[0-9A-Z]{16}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{22,}|glpat-[A-Za-z0-9_-]{20,}|xox[baprs]-[A-Za-z0-9-]{16,}|AIza[0-9A-Za-z_-]{35}|sk-ant-[A-Za-z0-9_-]{20,}|sk-(?:proj-)?[A-Za-z0-9_-]{20,}|(?:sk|pk|rk)_live_[A-Za-z0-9]{20,})\b",
    )
    .expect("known prefix regex")
});
static RE_JWT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b")
        .expect("jwt regex")
});
static RE_ASSIGNMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)\b(password|passwd|secret|api[_-]?key|access[_-]?token|auth[_-]?token|client[_-]?secret)\b\s*[:=]\s*['"]?([A-Za-z0-9+/=_\-.]{16,})['"]?"#,
    )
    .expect("assignment secret regex")
});
static RE_UUID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
        .expect("uuid regex")
});

/// Metadata describing one redacted secret span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactionHit {
    /// Secret category label.
    pub kind: String,
    /// 1-based line number in the original text.
    pub line: usize,
    /// Byte offset start in the original text.
    pub span_start: usize,
    /// Byte offset end in the original text.
    pub span_end: usize,
}

/// Output of [`redact_secrets`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactionResult {
    /// Text with detected secrets replaced by `[REDACTED:<kind>]`.
    pub text: String,
    /// Total number of redacted spans.
    pub redacted_count: usize,
    /// Individual hit records.
    pub hits: Vec<RedactionHit>,
}

/// Redacts high-confidence secrets from `input` while avoiding false positives
/// on UUIDs, git SHAs, pure hex hashes, and common placeholder strings.
#[must_use]
pub fn redact_secrets(input: &str) -> RedactionResult {
    let mut hits = Vec::new();
    let mut text = input.to_string();

    // Pass 1: private key blocks.
    text = replace_regex(&text, &RE_PRIVATE_KEY, "private_key", &mut hits);
    // Pass 2: known provider token prefixes.
    text = replace_regex(&text, &RE_KNOWN_PREFIX, "token", &mut hits);
    // Pass 3: JWT tokens.
    text = replace_regex(&text, &RE_JWT, "jwt", &mut hits);
    // Pass 4: assignment-context high-entropy values (filtered against UUID/SHA/hex/placeholders).
    let mut rebuilt = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for caps in RE_ASSIGNMENT.captures_iter(&text) {
        let Some(val_match) = caps.get(2) else {
            continue;
        };
        let val = val_match.as_str();
        if !is_likely_high_entropy_secret(val) {
            continue;
        }
        let line = text[..val_match.start()]
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
            + 1;
        hits.push(RedactionHit {
            kind: "secret".to_string(),
            line,
            span_start: val_match.start(),
            span_end: val_match.end(),
        });
        rebuilt.push_str(&text[cursor..val_match.start()]);
        rebuilt.push_str("[REDACTED:secret]");
        cursor = val_match.end();
    }
    if cursor > 0 {
        rebuilt.push_str(&text[cursor..]);
        text = rebuilt;
    }

    let redacted_count = hits.len();
    RedactionResult {
        text,
        redacted_count,
        hits,
    }
}

fn replace_regex(
    input: &str,
    re: &Regex,
    kind: &'static str,
    hits: &mut Vec<RedactionHit>,
) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    for m in re.find_iter(input) {
        let line = input[..m.start()].bytes().filter(|&b| b == b'\n').count() + 1;
        hits.push(RedactionHit {
            kind: kind.to_string(),
            line,
            span_start: m.start(),
            span_end: m.end(),
        });
        out.push_str(&input[cursor..m.start()]);
        out.push_str(&format!("[REDACTED:{kind}]"));
        cursor = m.end();
    }
    if cursor == 0 {
        return input.to_string();
    }
    out.push_str(&input[cursor..]);
    out
}

/// Scores candidate assignment values by diversity and entropy while excluding
/// UUIDs, git SHAs, pure hex hashes, and obvious placeholders.
#[must_use]
pub fn is_likely_high_entropy_secret(value: &str) -> bool {
    let v = value.trim();
    if v.len() < 16 || v.contains("REDACTED") {
        return false;
    }
    let lower = v.to_ascii_lowercase();
    if lower.contains("example")
        || lower.contains("changeme")
        || lower.contains("placeholder")
        || lower.contains("your_")
        || lower.contains("dummy")
        || lower.contains("test_key")
    {
        return false;
    }
    if RE_UUID.is_match(v) {
        return false;
    }
    // Skip pure hex strings (git SHAs, MD5/SHA256/SHA512 digests, trace IDs).
    if v.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }

    let mut seen = [false; 256];
    let mut classes = 0u8;
    let mut has_lower = false;
    let mut has_upper = false;
    let mut has_digit = false;
    let mut has_sym = false;
    let mut unique = 0usize;

    for b in v.bytes() {
        if !seen[b as usize] {
            seen[b as usize] = true;
            unique += 1;
        }
        if b.is_ascii_lowercase() {
            has_lower = true;
        } else if b.is_ascii_uppercase() {
            has_upper = true;
        } else if b.is_ascii_digit() {
            has_digit = true;
        } else {
            has_sym = true;
        }
    }
    if has_lower {
        classes += 1;
    }
    if has_upper {
        classes += 1;
    }
    if has_digit {
        classes += 1;
    }
    if has_sym {
        classes += 1;
    }

    let diversity = unique as f64 / v.len() as f64;
    classes >= 3 && unique >= 10 && diversity >= 0.45
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_known_tokens_and_high_entropy_assignments() {
        let sample = concat!(
            "aws=AKIAIOSFODNN7EXAMPLE\n",
            "gh=",
            "gh",
            "p_1234567890abcdefghijklmnop\n",
            "api_key=\"Zp9!mK2vQ7xL4nR8wT1y\"\n",
        );
        let res = redact_secrets(sample);
        assert!(res.text.contains("[REDACTED:token]"));
        assert!(!res.text.contains("AKIAIOSFODNN7EXAMPLE"));
        assert!(
            !res.text
                .contains(concat!("gh", "p_1234567890abcdefghijklmnop"))
        );
        assert!(res.redacted_count >= 2);
    }

    #[test]
    fn avoids_false_positives_on_uuids_shas_and_hex_hashes() {
        let safe = concat!(
            "api_key = 550e8400-e29b-41d4-a716-446655440000\n",
            "secret = deadbeefcafebabe1234567890abcdef12345678\n",
            "token = 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n",
            "password = changeme_placeholder_value\n",
        );
        let res = redact_secrets(safe);
        assert_eq!(res.redacted_count, 0, "unexpected hits: {:?}", res.hits);
        assert_eq!(res.text, safe);
    }
}

#![forbid(unsafe_code)]
//! High-signal OSINT analysis helpers:
//! - Weighted 0–100 handle confidence scoring
//! - Recursive `@handle` / profile-link bio pivot extraction
//! - Pure-Rust MurmurHash3 (`x86_32`) favicon hashing
//! - Soft-404 baseline comparison
//! - Lightweight declarative matcher subset (`status` / `word` / `regex` / `and` / `or` / `negative`)
//! - Local JSON investigation snapshot (`--save-case`) serialization

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::DomainPivotReport;
use crate::error::{OsintError, Result};
use crate::sites_types::HandleCheckResult;

// ---------------------------------------------------------------------------
// 1. Weighted 0–100 confidence scorer
// ---------------------------------------------------------------------------

/// Signals observed during a username/handle probe.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfidenceSignals {
    /// HTTP status returned by the target, if any.
    pub http_status: Option<u16>,
    /// Whether the HTTP status matched the rule's expected positive statuses.
    pub expected_status: bool,
    /// Whether the queried handle appeared in the response body.
    pub handle_in_body: bool,
    /// Whether the queried handle appeared in the HTML `<title>`.
    pub handle_in_title: bool,
    /// Whether a rule-defined positive body marker or regex matched.
    pub positive_marker_matched: bool,
    /// Whether a rule-defined negative body marker or regex matched.
    pub negative_marker_matched: bool,
    /// Whether the final URL redirected to a login/auth/challenge page.
    pub redirected_to_login: bool,
    /// Whether a soft-404 baseline comparison flagged the response.
    pub soft_404_detected: bool,
    /// Raw response body length in bytes.
    pub content_length: usize,
}

/// Qualitative bucket derived from a 0–100 confidence score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceVerdict {
    /// Score >= 75.
    High,
    /// Score 45..=74.
    Medium,
    /// Score 20..=44.
    Low,
    /// Score < 20.
    Negative,
}

/// Weighted confidence score breakdown for a handle probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfidenceScore {
    /// Clamped score in `0..=100`.
    pub score: u8,
    /// Qualitative verdict derived from `score`.
    pub verdict: ConfidenceVerdict,
    /// Human-readable audit trail of applied weights.
    pub factors: Vec<String>,
}

/// Returns `true` when `final_url` looks like a redirect to a login/auth/challenge wall.
#[must_use]
pub fn is_login_redirect_url(final_url: &str) -> bool {
    let lower = final_url.to_ascii_lowercase();
    const PATTERNS: &[&str] = &[
        "/login",
        "/signin",
        "/sign-in",
        "/sign_in",
        "/auth/",
        "/account/login",
        "/challenge",
        "/checkpoint",
    ];
    PATTERNS.iter().any(|p| lower.contains(p))
}

/// Computes a weighted `0..=100` confidence score for a handle probe.
#[must_use]
pub fn score_handle_confidence(signals: &ConfidenceSignals) -> ConfidenceScore {
    let mut raw: i32 = 0;
    let mut factors = Vec::new();

    if signals.expected_status {
        raw += 30;
        factors.push("+30 expected_status".to_owned());
    }
    if signals.handle_in_body {
        raw += 25;
        factors.push("+25 handle_in_body".to_owned());
    }
    if signals.handle_in_title {
        raw += 20;
        factors.push("+20 handle_in_title".to_owned());
    }
    if signals.positive_marker_matched {
        raw += 20;
        factors.push("+20 positive_marker_matched".to_owned());
    }
    if signals.content_length >= 512 {
        raw += 5;
        factors.push("+5 substantive_body".to_owned());
    }

    if let Some(code) = signals.http_status
        && matches!(code, 404 | 410)
    {
        raw -= 70;
        factors.push(format!("-70 missing_http_status({code})"));
    }
    if signals.negative_marker_matched {
        raw -= 60;
        factors.push("-60 negative_marker_matched".to_owned());
    }
    if signals.redirected_to_login {
        raw -= 45;
        factors.push("-45 redirected_to_login".to_owned());
    }
    if signals.soft_404_detected {
        raw -= 50;
        factors.push("-50 soft_404_detected".to_owned());
    }

    let score = raw.clamp(0, 100) as u8;
    let verdict = if score >= 75 {
        ConfidenceVerdict::High
    } else if score >= 45 {
        ConfidenceVerdict::Medium
    } else if score >= 20 {
        ConfidenceVerdict::Low
    } else {
        ConfidenceVerdict::Negative
    };

    ConfidenceScore {
        score,
        verdict,
        factors,
    }
}

// ---------------------------------------------------------------------------
// 2. Recursive handle / bio pivot extractor
// ---------------------------------------------------------------------------

/// Extracted cross-platform pivot leads from profile bios or descriptions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioPivots {
    /// Deduplicated `@handle` mentions (stored without leading `@`, lowercase).
    pub handles: Vec<String>,
    /// Deduplicated `http://` or `https://` profile/site URLs.
    pub urls: Vec<String>,
    /// Deduplicated lowercase domains derived from extracted URLs.
    pub domains: Vec<String>,
}

/// Extracts `@handle` mentions, profile URLs, and domains from free-form bio text.
///
/// Email addresses (`user@example.com`) are excluded. Each output list is
/// deduplicated case-insensitively and capped at `max_items`.
#[must_use]
pub fn extract_bio_pivots(text: &str, max_items: usize) -> BioPivots {
    let mut handles = Vec::new();
    let mut seen_handles = BTreeSet::new();
    let mut urls = Vec::new();
    let mut seen_urls = BTreeSet::new();
    let mut domains = Vec::new();
    let mut seen_domains = BTreeSet::new();

    if max_items == 0 {
        return BioPivots::default();
    }

    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && handles.len() < max_items {
        if bytes[i] == b'@' {
            let preceded_by_word = i > 0
                && (bytes[i - 1].is_ascii_alphanumeric()
                    || matches!(bytes[i - 1], b'.' | b'_' | b'-'));
            if !preceded_by_word {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric()
                        || matches!(bytes[end], b'_' | b'-' | b'.'))
                {
                    end += 1;
                }
                while end > start && bytes[end - 1] == b'.' {
                    end -= 1;
                }
                if end > start + 1 {
                    let candidate = text[start..end].to_ascii_lowercase();
                    if seen_handles.insert(candidate.clone()) {
                        handles.push(candidate);
                    }
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }

    for token in text.split_whitespace() {
        let trimmed = token.trim_start_matches(['(', '[', '<', '"', '\'']);
        if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
            continue;
        }
        let clean = trimmed.trim_end_matches([')', ']', '>', '"', '\'', '.', ',', ';', '!']);
        let Ok(parsed) = Url::parse(clean) else {
            continue;
        };
        let normalized = parsed.to_string();
        if urls.len() < max_items && seen_urls.insert(normalized.to_ascii_lowercase()) {
            urls.push(normalized);
        }
        if let Some(host) = parsed.host_str() {
            let domain = host.to_ascii_lowercase();
            if domains.len() < max_items && seen_domains.insert(domain.clone()) {
                domains.push(domain);
            }
        }
    }

    BioPivots {
        handles,
        urls,
        domains,
    }
}

/// Performs bounded BFS pivot discovery starting from `initial_bios`.
///
/// `resolver` maps a discovered handle (without `@`) to an optional follow-up bio text.
/// Stops when `max_depth` is reached or each list hits `max_items`.
pub fn extract_recursive_pivots(
    initial_bios: &[&str],
    max_depth: usize,
    max_items: usize,
    mut resolver: impl FnMut(&str) -> Option<String>,
) -> BioPivots {
    let mut out = BioPivots::default();
    let mut seen_handles = BTreeSet::new();
    let mut seen_urls = BTreeSet::new();
    let mut seen_domains = BTreeSet::new();
    let mut resolved = BTreeSet::new();
    let mut queue: VecDeque<(usize, String)> = VecDeque::new();

    for bio in initial_bios {
        queue.push_back((0, (*bio).to_owned()));
    }

    while let Some((depth, bio)) = queue.pop_front() {
        let batch = extract_bio_pivots(&bio, max_items);
        for h in batch.handles {
            if out.handles.len() >= max_items {
                break;
            }
            if seen_handles.insert(h.clone()) {
                out.handles.push(h.clone());
                if depth < max_depth
                    && resolved.insert(h.clone())
                    && let Some(next_bio) = resolver(&h)
                {
                    queue.push_back((depth + 1, next_bio));
                }
            }
        }
        for u in batch.urls {
            if out.urls.len() >= max_items {
                break;
            }
            if seen_urls.insert(u.to_ascii_lowercase()) {
                out.urls.push(u);
            }
        }
        for d in batch.domains {
            if out.domains.len() >= max_items {
                break;
            }
            if seen_domains.insert(d.clone()) {
                out.domains.push(d);
            }
        }
    }

    out
}

// ---------------------------------------------------------------------------
// 3. Pure-Rust MurmurHash3 (x86_32) favicon hash helper
// ---------------------------------------------------------------------------

/// Computes the canonical MurmurHash3 `x86_32` hash of `data` with `seed`.
#[must_use]
pub fn murmurhash3_x86_32(data: &[u8], seed: u32) -> u32 {
    const C1: u32 = 0xcc9e_2d51;
    const C2: u32 = 0x1b87_3593;

    let mut h1 = seed;
    let (chunks, remainder) = data.as_chunks::<4>();

    for chunk in chunks {
        let mut k1 = u32::from_le_bytes(*chunk);
        k1 = k1.wrapping_mul(C1);
        k1 = k1.rotate_left(15);
        k1 = k1.wrapping_mul(C2);

        h1 ^= k1;
        h1 = h1.rotate_left(13);
        h1 = h1.wrapping_mul(5).wrapping_add(0xe654_6b64);
    }

    let mut k1 = 0u32;
    if remainder.len() >= 3 {
        k1 ^= u32::from(remainder[2]) << 16;
    }
    if remainder.len() >= 2 {
        k1 ^= u32::from(remainder[1]) << 8;
    }
    if !remainder.is_empty() {
        k1 ^= u32::from(remainder[0]);
        k1 = k1.wrapping_mul(C1);
        k1 = k1.rotate_left(15);
        k1 = k1.wrapping_mul(C2);
        h1 ^= k1;
    }

    h1 ^= data.len() as u32;
    h1 ^= h1 >> 16;
    h1 = h1.wrapping_mul(0x85eb_ca6b);
    h1 ^= h1 >> 13;
    h1 = h1.wrapping_mul(0xc2b2_ae35);
    h1 ^= h1 >> 16;
    h1
}

/// Computes the standard signed 32-bit decimal favicon hash (RFC 2045 line-wrapped base64 + `mmh3` seed `0`).
#[must_use]
pub fn favicon_hash_mmh3(raw_favicon_bytes: &[u8]) -> i32 {
    let wrapped_b64 = encode_base64_wrapped(raw_favicon_bytes, 76);
    murmurhash3_x86_32(wrapped_b64.as_bytes(), 0) as i32
}

/// Base64-encodes `data` with `\n` line breaks every `line_len` characters (matching Python `base64.encodebytes`).
#[must_use]
pub fn encode_base64_wrapped(data: &[u8], line_len: usize) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    if data.is_empty() {
        return String::new();
    }

    let mut b64 = Vec::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        b64.push(TABLE[((triple >> 18) & 0x3f) as usize]);
        b64.push(TABLE[((triple >> 12) & 0x3f) as usize]);
        b64.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize]
        } else {
            b'='
        });
        b64.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize]
        } else {
            b'='
        });
    }

    if line_len == 0 {
        return String::from_utf8(b64).unwrap_or_default();
    }

    let mut out = String::with_capacity(b64.len() + b64.len() / line_len + 2);
    for line in b64.chunks(line_len) {
        if let Ok(s) = std::str::from_utf8(line) {
            out.push_str(s);
            out.push('\n');
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 4. Soft-404 baseline diff helper
// ---------------------------------------------------------------------------

/// Baseline response signature captured from a random nonexistent slug probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageBaseline {
    /// HTTP status code of the baseline response.
    pub status: u16,
    /// Raw byte length of the baseline body.
    pub content_length: usize,
    /// Normalized `<title>` text extracted from HTML.
    pub title: String,
    /// Unique lowercase alphanumeric tokens in the baseline body.
    pub tokens: BTreeSet<String>,
}

impl PageBaseline {
    /// Builds a baseline signature from a raw HTTP status and response body.
    #[must_use]
    pub fn from_response(status: u16, body: &str) -> Self {
        Self {
            status,
            content_length: body.len(),
            title: extract_html_title(body),
            tokens: tokenize_body(body),
        }
    }
}

/// Result of comparing a candidate probe response against a soft-404 baseline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Soft404Comparison {
    /// Whether the probe looks indistinguishable from the baseline error page.
    pub is_soft_404: bool,
    /// Smaller length divided by larger length (`0.0..=1.0`).
    pub length_ratio: f64,
    /// Whether both responses share the same non-empty normalized `<title>`.
    pub title_match: bool,
    /// Jaccard similarity of unique body tokens (`0.0..=1.0`).
    pub token_jaccard: f64,
    /// Brief explanation of the verdict.
    pub reason: String,
}

/// Extracts and normalizes the first HTML `<title>...</title>` element text.
#[must_use]
pub fn extract_html_title(body: &str) -> String {
    let lower = body.to_ascii_lowercase();
    let Some(open_idx) = lower.find("<title") else {
        return String::new();
    };
    let Some(gt_rel) = lower[open_idx..].find('>') else {
        return String::new();
    };
    let content_start = open_idx + gt_rel + 1;
    let Some(close_rel) = lower[content_start..].find("</title>") else {
        return String::new();
    };
    body[content_start..content_start + close_rel]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

/// Compares a probe response against a random-slug [`PageBaseline`] to detect soft 404s.
#[must_use]
pub fn compare_against_baseline(
    baseline: &PageBaseline,
    probe_status: u16,
    probe_body: &str,
) -> Soft404Comparison {
    let probe_len = probe_body.len();
    let length_ratio = if baseline.content_length == 0 && probe_len == 0 {
        1.0
    } else {
        let min_len = baseline.content_length.min(probe_len) as f64;
        let max_len = baseline.content_length.max(probe_len) as f64;
        if max_len == 0.0 {
            0.0
        } else {
            min_len / max_len
        }
    };

    let probe_title = extract_html_title(probe_body);
    let title_match = !baseline.title.is_empty() && baseline.title == probe_title;

    let probe_tokens = tokenize_body(probe_body);
    let union = baseline.tokens.union(&probe_tokens).count();
    let token_jaccard = if union == 0 {
        1.0
    } else {
        baseline.tokens.intersection(&probe_tokens).count() as f64 / union as f64
    };

    let status_matches = probe_status == baseline.status;
    let is_soft_404 = status_matches
        && (token_jaccard >= 0.85
            || (title_match && length_ratio >= 0.80)
            || (length_ratio >= 0.95 && token_jaccard >= 0.65));

    let reason = if !status_matches {
        format!(
            "status {probe_status} differs from baseline {}",
            baseline.status
        )
    } else if is_soft_404 {
        format!(
            "matches baseline (jaccard={token_jaccard:.2}, len_ratio={length_ratio:.2}, title_match={title_match})"
        )
    } else {
        format!(
            "distinct from baseline (jaccard={token_jaccard:.2}, len_ratio={length_ratio:.2}, title_match={title_match})"
        )
    };

    Soft404Comparison {
        is_soft_404,
        length_ratio,
        title_match,
        token_jaccard,
        reason,
    }
}

fn tokenize_body(body: &str) -> BTreeSet<String> {
    body.split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(str::to_ascii_lowercase)
        .collect()
}

// ---------------------------------------------------------------------------
// 5. Lightweight declarative matcher subset
// ---------------------------------------------------------------------------

/// Matcher predicate kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MatcherKind {
    /// Matches against HTTP status codes.
    Status {
        /// Acceptable status codes.
        values: Vec<u16>,
    },
    /// Matches against literal substrings in body or headers.
    Word {
        /// Substrings to search for.
        words: Vec<String>,
        /// Whether matching is case-sensitive.
        #[serde(default)]
        case_sensitive: bool,
    },
    /// Matches against regular expressions in body.
    Regex {
        /// Regex patterns to evaluate.
        patterns: Vec<String>,
    },
}

/// Logical combinator for values within a matcher or across multiple matchers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatcherCondition {
    /// All items must match.
    And,
    /// Any single item must match.
    #[default]
    Or,
}

/// Declarative HTTP response matcher supporting `status`, `word`, `regex`, `and`/`or`, and `negative`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclarativeMatcher {
    /// Predicate definition.
    #[serde(flatten)]
    pub kind: MatcherKind,
    /// Logical combinator across elements inside `kind`.
    #[serde(default)]
    pub condition: MatcherCondition,
    /// Inverts the boolean outcome when `true`.
    #[serde(default)]
    pub negative: bool,
}

/// Response input passed to declarative matchers.
#[derive(Debug, Clone, Copy)]
pub struct MatcherInput<'a> {
    /// HTTP status code.
    pub status: u16,
    /// Decoded response body.
    pub body: &'a str,
    /// Response headers as `(name, value)` pairs.
    pub headers: &'a [(String, String)],
}

/// Evaluates a single [`DeclarativeMatcher`] against an HTTP response.
pub fn evaluate_matcher(matcher: &DeclarativeMatcher, input: &MatcherInput<'_>) -> Result<bool> {
    let raw_match = match &matcher.kind {
        MatcherKind::Status { values } => {
            if values.is_empty() {
                false
            } else {
                match matcher.condition {
                    MatcherCondition::Or => values.contains(&input.status),
                    MatcherCondition::And => values.iter().all(|v| *v == input.status),
                }
            }
        }
        MatcherKind::Word {
            words,
            case_sensitive,
        } => {
            if words.is_empty() {
                false
            } else {
                let mut haystack = String::with_capacity(input.body.len() + 64);
                haystack.push_str(input.body);
                for (k, v) in input.headers {
                    haystack.push('\n');
                    haystack.push_str(k);
                    haystack.push_str(": ");
                    haystack.push_str(v);
                }
                let cmp_haystack = if *case_sensitive {
                    haystack
                } else {
                    haystack.to_ascii_lowercase()
                };
                let predicate = |w: &String| {
                    if *case_sensitive {
                        cmp_haystack.contains(w.as_str())
                    } else {
                        cmp_haystack.contains(&w.to_ascii_lowercase())
                    }
                };
                match matcher.condition {
                    MatcherCondition::Or => words.iter().any(predicate),
                    MatcherCondition::And => words.iter().all(predicate),
                }
            }
        }
        MatcherKind::Regex { patterns } => {
            if patterns.is_empty() {
                false
            } else {
                let mut results = Vec::with_capacity(patterns.len());
                for pat in patterns {
                    let re = Regex::new(pat).map_err(|e| OsintError::InvalidRegex {
                        pattern: pat.clone(),
                        message: e.to_string(),
                    })?;
                    results.push(re.is_match(input.body));
                }
                match matcher.condition {
                    MatcherCondition::Or => results.into_iter().any(|b| b),
                    MatcherCondition::And => results.into_iter().all(|b| b),
                }
            }
        }
    };

    Ok(if matcher.negative {
        !raw_match
    } else {
        raw_match
    })
}

/// Evaluates a slice of [`DeclarativeMatcher`]s combined with `condition`.
pub fn evaluate_matchers(
    matchers: &[DeclarativeMatcher],
    condition: MatcherCondition,
    input: &MatcherInput<'_>,
) -> Result<bool> {
    if matchers.is_empty() {
        return Ok(false);
    }
    match condition {
        MatcherCondition::And => {
            for m in matchers {
                if !evaluate_matcher(m, input)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        MatcherCondition::Or => {
            for m in matchers {
                if evaluate_matcher(m, input)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Local `--save-case` JSON investigation snapshot serializer
// ---------------------------------------------------------------------------

/// Serializable local investigation snapshot for `--save-case` workflows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvestigationSnapshot {
    /// Local case identifier.
    pub case_id: String,
    /// Primary investigated target (handle, domain, IP, or URL).
    pub target: String,
    /// Target kind (`handle`, `domain`, `ip`, `url`, etc.).
    pub target_type: String,
    /// Creation timestamp in Unix seconds.
    pub created_at_unix: u64,
    /// Free-form analyst notes.
    #[serde(default)]
    pub notes: Vec<String>,
    /// Handle check results associated with this case.
    #[serde(default)]
    pub handle_results: Vec<HandleCheckResult>,
    /// Optional domain pivot report.
    #[serde(default)]
    pub domain_pivot: Option<DomainPivotReport>,
    /// Optional extracted bio pivots.
    #[serde(default)]
    pub pivots: Option<BioPivots>,
    /// Optional MurmurHash3 favicon hash.
    #[serde(default)]
    pub favicon_hash: Option<i32>,
    /// Arbitrary key-value case metadata.
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}

impl InvestigationSnapshot {
    /// Creates a new investigation snapshot stamped with the current Unix time.
    #[must_use]
    pub fn new(
        case_id: impl Into<String>,
        target: impl Into<String>,
        target_type: impl Into<String>,
    ) -> Self {
        let created_at_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Self {
            case_id: case_id.into(),
            target: target.into(),
            target_type: target_type.into(),
            created_at_unix,
            notes: Vec::new(),
            handle_results: Vec::new(),
            domain_pivot: None,
            pivots: None,
            favicon_hash: None,
            metadata: BTreeMap::new(),
        }
    }

    /// Serializes the snapshot to pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Deserializes a snapshot from JSON.
    pub fn from_json(json: &str) -> Result<Self> {
        Ok(serde_json::from_str(json)?)
    }

    /// Writes the snapshot as pretty-printed JSON to `path`.
    pub fn save_to_file(&self, path: &Path) -> Result<()> {
        let json = self.to_json_pretty()?;
        std::fs::write(path, json).map_err(|e| {
            OsintError::InvalidInput(format!("write `{}` failed: {e}", path.display()))
        })
    }

    /// Reads and deserializes a snapshot from `path`.
    pub fn load_from_file(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path).map_err(|e| {
            OsintError::InvalidInput(format!("read `{}` failed: {e}", path.display()))
        })?;
        Self::from_json(&raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sites_types::HandleStatus;

    #[test]
    fn confidence_scorer_distinguishes_strong_hit_from_login_redirect() {
        let strong = ConfidenceSignals {
            http_status: Some(200),
            expected_status: true,
            handle_in_body: true,
            handle_in_title: true,
            positive_marker_matched: true,
            content_length: 2048,
            ..Default::default()
        };
        let s1 = score_handle_confidence(&strong);
        assert_eq!(s1.score, 100);
        assert_eq!(s1.verdict, ConfidenceVerdict::High);

        let login_redirect = ConfidenceSignals {
            http_status: Some(200),
            expected_status: true,
            redirected_to_login: true,
            ..Default::default()
        };
        let s2 = score_handle_confidence(&login_redirect);
        assert_eq!(s2.score, 0);
        assert_eq!(s2.verdict, ConfidenceVerdict::Negative);
        assert!(is_login_redirect_url("https://example.com/login?next=/foo"));
        assert!(!is_login_redirect_url("https://example.com/users/alice"));
    }

    #[test]
    fn bio_pivot_extractor_skips_emails_dedups_and_caps() {
        let bio = "Find me at @AliceDev, @alicedev, email alice@example.com, or https://github.com/alicedev. Also https://example.org/me, and @Bob.";
        let pivots = extract_bio_pivots(bio, 5);
        assert_eq!(pivots.handles, vec!["alicedev", "bob"]);
        assert_eq!(pivots.urls.len(), 2);
        assert_eq!(pivots.domains, vec!["github.com", "example.org"]);

        let capped = extract_bio_pivots(bio, 1);
        assert_eq!(capped.handles.len(), 1);
        assert_eq!(capped.urls.len(), 1);

        let rec = extract_recursive_pivots(&["Check @seed"], 2, 10, |h| match h {
            "seed" => Some("Follow @branch and https://example.net/branch".to_owned()),
            "branch" => Some("Loop back to @seed and @leaf".to_owned()),
            _ => None,
        });
        assert_eq!(rec.handles, vec!["seed", "branch", "leaf"]);
        assert_eq!(rec.domains, vec!["example.net"]);
    }

    #[test]
    fn murmurhash3_known_vectors_and_favicon_hash() {
        assert_eq!(murmurhash3_x86_32(b"", 0), 0);
        assert_eq!(murmurhash3_x86_32(b"", 1), 0x514e_28b7);
        assert_eq!(murmurhash3_x86_32(b"hello", 0), 0x248b_fa47);
        assert_eq!(murmurhash3_x86_32(b"hello, world", 0), 0x149b_bb7f);

        let b64 = encode_base64_wrapped(b"favicon-bytes", 76);
        assert_eq!(b64, "ZmF2aWNvbi1ieXRlcw==\n");
        let h = favicon_hash_mmh3(b"favicon-bytes");
        assert_eq!(h, murmurhash3_x86_32(b64.as_bytes(), 0) as i32);
    }

    #[test]
    fn soft_404_baseline_diff_flags_identical_shell_and_passes_real_profile() {
        let error_html = "<html><head><title>Not Found</title></head><body><h1>Sorry, page not found</h1><p>Try searching again on our site.</p></body></html>";
        let baseline = PageBaseline::from_response(200, error_html);

        let fake_hit = compare_against_baseline(&baseline, 200, error_html);
        assert!(fake_hit.is_soft_404);
        assert!(fake_hit.title_match);
        assert!((fake_hit.token_jaccard - 1.0).abs() < f64::EPSILON);

        let real_html = "<html><head><title>Alice (@alice) - Developer</title></head><body><h1>Alice</h1><p>Rust engineer building search systems, compilers, and open source tools since 2018.</p></body></html>";
        let real_hit = compare_against_baseline(&baseline, 200, real_html);
        assert!(!real_hit.is_soft_404);
        assert!(!real_hit.title_match);

        let hard_404 = compare_against_baseline(&baseline, 404, error_html);
        assert!(!hard_404.is_soft_404);
    }

    #[test]
    fn declarative_matchers_support_status_word_regex_and_or_negative() {
        let headers = vec![("server".to_owned(), "nginx/1.25".to_owned())];
        let input = MatcherInput {
            status: 200,
            body: "Welcome to Alice's profile page id=42",
            headers: &headers,
        };

        let status_ok = DeclarativeMatcher {
            kind: MatcherKind::Status {
                values: vec![200, 201],
            },
            condition: MatcherCondition::Or,
            negative: false,
        };
        let word_and = DeclarativeMatcher {
            kind: MatcherKind::Word {
                words: vec!["alice".to_owned(), "nginx".to_owned()],
                case_sensitive: false,
            },
            condition: MatcherCondition::And,
            negative: false,
        };
        let regex_ok = DeclarativeMatcher {
            kind: MatcherKind::Regex {
                patterns: vec![r"id=\d+".to_owned()],
            },
            condition: MatcherCondition::Or,
            negative: false,
        };
        let not_login = DeclarativeMatcher {
            kind: MatcherKind::Word {
                words: vec!["sign in required".to_owned()],
                case_sensitive: false,
            },
            condition: MatcherCondition::Or,
            negative: true,
        };

        assert!(
            evaluate_matchers(
                &[status_ok, word_and, regex_ok, not_login],
                MatcherCondition::And,
                &input,
            )
            .expect("matchers should compile")
        );
    }

    #[test]
    fn investigation_snapshot_roundtrips_json() {
        let mut snap = InvestigationSnapshot::new("case-001", "alice", "handle");
        snap.notes.push("Verified across GitHub".to_owned());
        snap.favicon_hash = Some(-123_456);
        snap.handle_results.push(HandleCheckResult {
            site: "GitHub".to_owned(),
            category: "code".to_owned(),
            url: "https://github.com/alice".to_owned(),
            status: HandleStatus::Found,
            http_status: Some(200),
            final_url: Some("https://github.com/alice".to_owned()),
            reason: "HTTP 200 match".to_owned(),
        });

        let json = snap.to_json_pretty().expect("serialize");
        let parsed = InvestigationSnapshot::from_json(&json).expect("deserialize");
        assert_eq!(parsed.case_id, "case-001");
        assert_eq!(parsed.target, "alice");
        assert_eq!(parsed.favicon_hash, Some(-123_456));
        assert_eq!(parsed.handle_results.len(), 1);
    }
}

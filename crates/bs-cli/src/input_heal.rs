#![forbid(unsafe_code)]
//! Self-healing CLI input hygiene, fuzzy typo suggestions, auto-detection,
//! tolerant time/window parsing, and structured human/`--json` error envelopes.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use bs_core::error::{BeastError, Result};
use serde::{Deserialize, Serialize};

use crate::resolve::{is_bare_domain, is_github_slug};

/// All top-level `bs` subcommands and visible aliases for fuzzy suggestions.
pub const KNOWN_SUBCOMMANDS: &[&str] = &[
    "search",
    "search-batch",
    "fetch",
    "extract",
    "crawl",
    "map",
    "mcp",
    "install",
    "install-mcp",
    "uninstall",
    "uninstall-mcp",
    "config",
    "bench",
    "update",
    "upgrade",
    "shell",
    "news",
    "reddit",
    "youtube",
    "doomscroll",
    "intent",
    "media",
    "papers",
    "patents",
    "startups",
    "maps",
    "x",
    "linkedin",
    "insta",
    "tiktok",
    "facebook",
    "git",
    "design",
    "audit",
    "seo",
    "local",
    "batch",
    "jobs",
    "research",
    "docs",
    "dataset",
    "pkg",
    "hunter",
    "osint",
    "books",
    "ui",
    "fonts",
    "colors",
    "apis",
    "free",
];

/// Common global and shared `bs` CLI flags for fuzzy suggestions.
pub const KNOWN_GLOBAL_FLAGS: &[&str] = &[
    "--text-only",
    "--max-chars",
    "--budget-tokens",
    "--json",
    "--limit",
    "--format",
    "--timeout",
    "--raw",
    "--outline",
    "--no-links",
    "--no-fallbacks",
    "--no-challenges",
    "--css",
    "--css-selector",
    "--impersonate",
    "--source",
    "--time",
    "--sort",
    "--days",
    "--depth",
    "--out",
    "--mode",
    "--tools",
    "--client",
    "--dry-run",
    "--yes",
    "--show",
    "--reset",
    "--version",
    "--help",
];

/// Optimal string alignment / Damerau-Levenshtein distance between two strings
/// (handles insertion, deletion, substitution, and adjacent transposition).
#[must_use]
pub fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let m = a_chars.len();
    let n = b_chars.len();

    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }

    let cols = n + 1;
    let mut dp = vec![0usize; (m + 1) * cols];
    for i in 0..=m {
        dp[i * cols] = i;
    }
    for (j, cell) in dp.iter_mut().enumerate().take(n + 1) {
        *cell = j;
    }

    for i in 1..=m {
        for j in 1..=n {
            let cost = usize::from(a_chars[i - 1] != b_chars[j - 1]);
            let del = dp[(i - 1) * cols + j] + 1;
            let ins = dp[i * cols + (j - 1)] + 1;
            let sub = dp[(i - 1) * cols + (j - 1)] + cost;
            let mut best = del.min(ins).min(sub);

            if i > 1
                && j > 1
                && a_chars[i - 1] == b_chars[j - 2]
                && a_chars[i - 2] == b_chars[j - 1]
            {
                let trans = dp[(i - 2) * cols + (j - 2)] + 1;
                if trans < best {
                    best = trans;
                }
            }
            dp[i * cols + j] = best;
        }
    }

    dp[m * cols + n]
}

/// Default conservative max edit distance based on input length.
#[must_use]
pub fn default_max_distance(len: usize) -> usize {
    match len {
        0..=2 => 0,
        3..=5 => 2,
        _ => 3,
    }
}

/// Returns the closest candidate to `input` within `max_distance` using
/// case-insensitive Damerau-Levenshtein distance.
#[must_use]
pub fn suggest_closest<'a>(
    input: &str,
    candidates: &'a [&'a str],
    max_distance: usize,
) -> Option<&'a str> {
    let needle = input.trim().to_ascii_lowercase();
    if needle.is_empty() || max_distance == 0 {
        return None;
    }

    let mut best: Option<(usize, usize, &'a str)> = None;
    for &cand in candidates {
        let dist = damerau_levenshtein(&needle, &cand.to_ascii_lowercase());
        if dist == 0 || dist > max_distance {
            continue;
        }
        let key = (dist, cand.len(), cand);
        match best {
            None => best = Some(key),
            Some((bd, bl, bc)) if (dist, cand.len(), cand) < (bd, bl, bc) => best = Some(key),
            _ => {}
        }
    }
    best.map(|(_, _, c)| c)
}

/// Suggests the closest `bs` top-level subcommand for a typo.
#[must_use]
pub fn suggest_subcommand(typo: &str) -> Option<&'static str> {
    let cleaned = typo.trim();
    let max_dist = default_max_distance(cleaned.chars().count());
    suggest_closest(cleaned, KNOWN_SUBCOMMANDS, max_dist)
}

/// Suggests the closest CLI flag for a typo against global flags plus optional extras.
#[must_use]
pub fn suggest_flag(typo: &str, extra_flags: &[&str]) -> Option<String> {
    let cleaned = typo.trim();
    let normalized = if cleaned.starts_with('-') {
        cleaned.to_string()
    } else {
        format!("--{cleaned}")
    };
    let max_dist = default_max_distance(normalized.trim_start_matches('-').chars().count());
    let mut pool: Vec<&str> = KNOWN_GLOBAL_FLAGS.to_vec();
    pool.extend_from_slice(extra_flags);
    suggest_closest(&normalized, &pool, max_dist).map(ToString::to_string)
}

/// Formats a `did you mean bs <cmd>?` hint when a close subcommand exists.
#[must_use]
pub fn format_did_you_mean_subcommand(typo: &str) -> Option<String> {
    suggest_subcommand(typo).map(|s| format!("did you mean 'bs {s}'?"))
}

/// Formats a `did you mean --flag?` hint when a close flag exists.
#[must_use]
pub fn format_did_you_mean_flag(typo: &str, extra_flags: &[&str]) -> Option<String> {
    suggest_flag(typo, extra_flags).map(|s| format!("did you mean '{s}'?"))
}

/// Inspects a `clap::Error` string and extracts a fuzzy `did you mean ...?` hint.
#[must_use]
pub fn suggest_from_clap_error(err: &clap::Error) -> Option<String> {
    let rendered = err.to_string();
    for line in rendered.lines() {
        let mut trimmed = line.trim();
        while let Some(stripped) = trimmed.strip_prefix("error:") {
            trimmed = stripped.trim_start();
        }
        if let Some(rest) = trimmed.strip_prefix("unrecognized subcommand '")
            && let Some((tok, _)) = rest.split_once('\'')
        {
            return format_did_you_mean_subcommand(tok);
        }
        if let Some(rest) = trimmed.strip_prefix("unexpected argument '")
            && let Some((tok, _)) = rest.split_once('\'')
            && tok.starts_with('-')
        {
            return format_did_you_mean_flag(tok, &[]);
        }
    }
    None
}

/// Strips zero-width/BiDi/RTL control characters and normalizes Unicode whitespace.
#[must_use]
pub fn strip_invisible_and_controls(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_ws = false;

    for ch in s.chars() {
        let cp = ch as u32;
        let is_invisible = matches!(
            cp,
            0x00AD
                | 0x061C
                | 0x180E
                | 0x200B..=0x200F
                | 0x202A..=0x202E
                | 0x2060..=0x206F
                | 0xFEFF
                | 0xFFF9..=0xFFFB
        );
        if is_invisible {
            continue;
        }
        if ch == '\t' || ch == '\n' || ch == '\r' || ch.is_whitespace() {
            if !out.is_empty() && !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
            continue;
        }
        if ch.is_control() {
            continue;
        }
        out.push(ch);
        prev_ws = false;
    }

    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Repeatedly strips matching surrounding straight, curly, backtick, or guillemet quotes.
#[must_use]
pub fn strip_surrounding_quotes(s: &str) -> &str {
    let mut cur = s.trim();
    loop {
        let mut chars = cur.chars();
        let (Some(first), Some(last)) = (chars.next(), chars.next_back()) else {
            break;
        };
        let is_pair = matches!(
            (first, last),
            ('"', '"')
                | ('\'', '\'')
                | ('`', '`')
                | ('\u{201C}', '\u{201D}')
                | ('\u{2018}', '\u{2019}')
                | ('\u{00AB}', '\u{00BB}')
        );
        if is_pair && cur.len() >= first.len_utf8() + last.len_utf8() {
            let end = cur.len() - last.len_utf8();
            cur = cur[first.len_utf8()..end].trim();
        } else {
            break;
        }
    }
    cur
}

/// Pure-Rust percent decoder returning `None` if an invalid `%` escape is encountered.
fn percent_decode_once(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let mut changed = false;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
            changed = true;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    if !changed {
        return Some(input.to_string());
    }
    String::from_utf8(out).ok()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Unwraps single- or double-encoded `http://` / `https://` URLs up to 3 passes.
#[must_use]
pub fn decode_double_encoded_url(input: &str) -> String {
    let mut cur = input.trim().to_string();
    for _ in 0..3 {
        let lower = cur.to_ascii_lowercase();
        let looks_encoded_url = lower.starts_with("http%3a")
            || lower.starts_with("https%3a")
            || lower.starts_with("http%253a")
            || lower.starts_with("https%253a")
            || lower.starts_with("file%3a")
            || lower.starts_with("file%253a");
        if looks_encoded_url {
            if let Some(decoded) = percent_decode_once(&cur)
                && decoded != cur
            {
                cur = decoded;
                continue;
            }
        } else if (lower.starts_with("http://") || lower.starts_with("https://"))
            && lower.contains("%25")
        {
            // Double-encoded characters inside an already-decoded URL scheme.
            let un_double = cur.replace("%25", "%");
            if un_double != cur {
                cur = un_double;
                continue;
            }
        }
        break;
    }
    cur
}

/// Strips stray sentence-ending punctuation from URL/identifier-like inputs while
/// preserving balanced parentheses (e.g. Wikipedia URLs) and `.` / `..` paths.
#[must_use]
pub fn strip_trailing_punctuation(s: &str) -> &str {
    let mut cur = s.trim();
    if cur == "." || cur == ".." || cur.is_empty() {
        return cur;
    }
    while let Some(last) = cur.chars().next_back() {
        let strip = match last {
            ',' | ';' | '!' | '?' | '>' | '}' | ']' | '\u{3002}' | '\u{FF0C}' => true,
            '.' => cur.len() > 1 && !cur.ends_with(".."),
            ')' => {
                let open = cur.chars().filter(|&c| c == '(').count();
                let close = cur.chars().filter(|&c| c == ')').count();
                close > open
            }
            _ => false,
        };
        if strip {
            cur = cur[..cur.len() - last.len_utf8()].trim_end();
        } else {
            break;
        }
    }
    cur
}

/// Cleans a raw CLI input string: strips invisible/RTL/control chars, normalizes
/// Unicode whitespace, unwraps quotes, decodes double-encoded URLs, and trims
/// stray trailing punctuation when the result looks URL/path/identifier-like.
#[must_use]
pub fn clean_input(raw: &str) -> String {
    let hygiene = strip_invisible_and_controls(raw);
    let unquoted = strip_surrounding_quotes(&hygiene);
    let decoded = decode_double_encoded_url(unquoted);
    let unquoted_again = strip_surrounding_quotes(&decoded);
    let looks_structured = !unquoted_again.chars().any(char::is_whitespace)
        && (unquoted_again.contains("://")
            || unquoted_again.contains('/')
            || unquoted_again.contains('\\')
            || unquoted_again.starts_with('@')
            || is_bare_domain(unquoted_again));
    if looks_structured {
        strip_trailing_punctuation(unquoted_again).to_string()
    } else {
        unquoted_again.to_string()
    }
}

/// Normalizes Windows and POSIX filesystem paths to a canonical forward-slash form,
/// collapsing redundant separators and handling `file://` URIs.
#[must_use]
pub fn normalize_path(raw: &str) -> String {
    let hygiene = strip_invisible_and_controls(raw);
    let cleaned = strip_surrounding_quotes(&hygiene);
    let without_scheme = if let Some(rest) = cleaned.strip_prefix("file:///") {
        let decoded = percent_decode_once(rest).unwrap_or_else(|| rest.to_string());
        if decoded.len() >= 2 && decoded.as_bytes()[1] == b':' {
            decoded
        } else {
            format!("/{decoded}")
        }
    } else if let Some(rest) = cleaned.strip_prefix("file://") {
        percent_decode_once(rest).unwrap_or_else(|| rest.to_string())
    } else {
        cleaned.to_string()
    };

    let slashed = without_scheme.replace('\\', "/");
    let is_unc = slashed.starts_with("//") && !slashed.starts_with("///");
    let is_abs_unix = !is_unc && slashed.starts_with('/');

    let mut parts: Vec<&str> = Vec::new();
    for seg in slashed.split('/') {
        if seg.is_empty() {
            continue;
        }
        if seg == "." && (!parts.is_empty() || is_abs_unix || is_unc) {
            continue;
        }
        parts.push(seg);
    }

    if is_unc {
        format!("//{}", parts.join("/"))
    } else if is_abs_unix {
        if parts.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", parts.join("/"))
        }
    } else if parts.is_empty() {
        if slashed.is_empty() {
            String::new()
        } else {
            ".".to_string()
        }
    } else if parts.len() == 1
        && parts[0].len() == 2
        && parts[0].as_bytes()[1] == b':'
        && parts[0].as_bytes()[0].is_ascii_alphabetic()
        && slashed.ends_with('/')
    {
        format!("{}/", parts[0])
    } else {
        parts.join("/")
    }
}

/// Auto-detected semantic kind for a user-supplied CLI target/query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetectedInput {
    /// Full `http://` or `https://` URL.
    Url(String),
    /// Bare domain name with optional port/path (e.g. `docs.rs/tokio`).
    BareDomain(String),
    /// GitHub-style `owner/repo` slug.
    RepoSlug(String),
    /// Local filesystem path (Windows, POSIX, relative, `~/`, or `file://`).
    LocalPath(String),
    /// Social/username handle (e.g. `@rustlang`).
    Handle(String),
    /// Package with version pin (e.g. `serde@1.0.210`, `@scope/pkg@2.0.0`).
    PackageVersion { name: String, version: String },
    /// Digital Object Identifier (e.g. `10.1145/1234567`).
    Doi(String),
    /// Bare keyword or multi-word search query.
    Keyword(String),
}

fn is_windows_drive_path(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

fn is_doi(s: &str) -> Option<String> {
    let candidate = s
        .strip_prefix("doi:")
        .or_else(|| s.strip_prefix("DOI:"))
        .unwrap_or(s)
        .trim();
    if let Some(rest) = candidate.strip_prefix("10.")
        && let Some((registrant, suffix)) = rest.split_once('/')
        && registrant.len() >= 4
        && registrant.chars().all(|c| c.is_ascii_digit() || c == '.')
        && !suffix.is_empty()
        && !suffix.chars().any(char::is_whitespace)
    {
        return Some(format!("10.{registrant}/{suffix}"));
    }
    None
}

fn parse_pkg_version(s: &str) -> Option<(String, String)> {
    if s.chars().any(char::is_whitespace) || s.contains("://") {
        return None;
    }
    let (name, version) = s.rsplit_once('@')?;
    if name.is_empty() || version.is_empty() {
        return None;
    }
    // Plain `@handle` has empty `name`, already excluded.
    let v_lower = version.to_ascii_lowercase();
    let valid_ver = version.chars().next().is_some_and(|c| {
        c.is_ascii_digit()
            || (c == 'v' && version.chars().nth(1).is_some_and(|d| d.is_ascii_digit()))
    }) || matches!(
        v_lower.as_str(),
        "latest" | "next" | "canary" | "beta" | "alpha" | "rc" | "nightly"
    );
    if !valid_ver {
        return None;
    }
    // Scoped package `@scope/name@ver` or unscoped `name@ver`.
    let valid_name = if let Some(scoped) = name.strip_prefix('@') {
        scoped
            .split_once('/')
            .is_some_and(|(sc, pkg)| !sc.is_empty() && !pkg.is_empty())
    } else {
        !name.contains('/') && !name.contains('\\')
    };
    valid_name.then(|| (name.to_string(), version.to_string()))
}

/// Auto-detects the intent/type of a raw CLI input after applying input hygiene.
#[must_use]
pub fn detect_input(raw: &str) -> DetectedInput {
    let cleaned = clean_input(raw);
    if cleaned.is_empty() {
        return DetectedInput::Keyword(String::new());
    }

    let lower = cleaned.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return DetectedInput::Url(cleaned);
    }

    if let Some(doi) = is_doi(&cleaned) {
        return DetectedInput::Doi(doi);
    }

    if lower.starts_with("file://")
        || is_windows_drive_path(&cleaned)
        || cleaned.starts_with("\\\\")
        || cleaned == "."
        || cleaned == ".."
        || cleaned.starts_with("./")
        || cleaned.starts_with(".\\")
        || cleaned.starts_with("../")
        || cleaned.starts_with("..\\")
        || cleaned.starts_with("~/")
        || cleaned.starts_with("~\\")
        || (cleaned.starts_with('/') && !cleaned.starts_with("/r/"))
    {
        return DetectedInput::LocalPath(normalize_path(&cleaned));
    }

    if let Some((name, version)) = parse_pkg_version(&cleaned) {
        return DetectedInput::PackageVersion { name, version };
    }

    if let Some(handle) = cleaned.strip_prefix('@')
        && !handle.is_empty()
        && !handle.chars().any(char::is_whitespace)
        && !handle.contains('/')
    {
        return DetectedInput::Handle(format!("@{handle}"));
    }

    if is_bare_domain(&cleaned) {
        return DetectedInput::BareDomain(cleaned);
    }

    if is_github_slug(&cleaned) {
        return DetectedInput::RepoSlug(cleaned.trim_matches('/').to_string());
    }

    if !cleaned.chars().any(char::is_whitespace) && Path::new(&cleaned).exists() {
        return DetectedInput::LocalPath(normalize_path(&cleaned));
    }

    DetectedInput::Keyword(cleaned)
}

/// Canonical time/date window produced by [`parse_window`] / [`parse_window_at`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedWindow {
    /// Canonical window label (e.g. `"day"`, `"week"`, `"month"`, `"year"`, `"all"`, `"24h"`, `"2024"`).
    pub window: String,
    /// Inclusive ISO-8601 start date (`YYYY-MM-DD`), if bounded.
    pub from: Option<String>,
    /// Inclusive ISO-8601 end date (`YYYY-MM-DD`), if bounded.
    pub to: Option<String>,
    /// Approximate span in whole days, when bounded.
    pub days: Option<u64>,
}

/// Converts a civil date `(year, month, day)` to days since Unix epoch (1970-01-01).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from(m);
    let dp = i64::from(d);
    let doy = (153 * (mp + if mp > 2 { -3 } else { 9 }) + 2) / 5 + dp - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Converts days since Unix epoch to civil date `(year, month, day)`.
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    (y as i32, m as u32, d as u32)
}

fn fmt_ymd(y: i32, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

fn parse_iso_date(s: &str) -> Option<(i32, u32, u32)> {
    let mut parts = s.trim().split('-');
    let y: i32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let round_trip = civil_from_days(days_from_civil(y, m, d));
    (round_trip == (y, m, d)).then_some((y, m, d))
}

fn current_utc_ymd() -> (i32, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    civil_from_days(secs.div_euclid(86_400))
}

/// Parses tolerant human window/date strings relative to the current UTC date.
pub fn parse_window(raw: &str) -> Result<ParsedWindow> {
    parse_window_at(raw, current_utc_ymd())
}

/// Parses tolerant human window/date strings relative to an explicit `(year, month, day)`.
pub fn parse_window_at(raw: &str, today: (i32, u32, u32)) -> Result<ParsedWindow> {
    let cleaned = strip_surrounding_quotes(&strip_invisible_and_controls(raw))
        .to_ascii_lowercase()
        .replace('_', " ");
    let norm = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if norm.is_empty() {
        return Err(BeastError::Config(
            "empty time window (expected e.g. '24h', 'last week', '3 mo', '1y', '2024', or '2024-01-01..2024-06-30')"
                .to_string(),
        ));
    }

    let today_days = days_from_civil(today.0, today.1, today.2);
    let to_iso = fmt_ymd(today.0, today.1, today.2);

    // Date range: "2024-01-01..2024-06-30" or "2024-01-01 to 2024-06-30"
    let range_pair = norm.split_once("..").or_else(|| norm.split_once(" to "));
    if let Some((a, b)) = range_pair
        && let (Some(da), Some(db)) = (parse_iso_date(a), parse_iso_date(b))
    {
        let start_days = days_from_civil(da.0, da.1, da.2);
        let end_days = days_from_civil(db.0, db.1, db.2);
        if start_days > end_days {
            return Err(BeastError::Config(format!(
                "invalid date range '{norm}': start date is after end date"
            )));
        }
        let span = (end_days - start_days + 1) as u64;
        return Ok(ParsedWindow {
            window: format!(
                "{}..{}",
                fmt_ymd(da.0, da.1, da.2),
                fmt_ymd(db.0, db.1, db.2)
            ),
            from: Some(fmt_ymd(da.0, da.1, da.2)),
            to: Some(fmt_ymd(db.0, db.1, db.2)),
            days: Some(span),
        });
    }

    // Bare 4-digit year: "2024"
    if norm.len() == 4
        && norm.chars().all(|c| c.is_ascii_digit())
        && let Ok(year) = norm.parse::<i32>()
        && (1970..=2100).contains(&year)
    {
        let span = (days_from_civil(year, 12, 31) - days_from_civil(year, 1, 1) + 1) as u64;
        return Ok(ParsedWindow {
            window: norm,
            from: Some(fmt_ymd(year, 1, 1)),
            to: Some(fmt_ymd(year, 12, 31)),
            days: Some(span),
        });
    }

    // Single ISO date: "2024-06-15"
    if let Some((y, m, d)) = parse_iso_date(&norm) {
        let iso = fmt_ymd(y, m, d);
        return Ok(ParsedWindow {
            window: iso.clone(),
            from: Some(iso.clone()),
            to: Some(iso),
            days: Some(1),
        });
    }

    // Named presets
    match norm.as_str() {
        "all" | "all time" | "all-time" | "any" | "anytime" | "ever" => {
            return Ok(ParsedWindow {
                window: "all".to_string(),
                from: None,
                to: None,
                days: None,
            });
        }
        "hour" | "last hour" | "past hour" | "this hour" => {
            return Ok(ParsedWindow {
                window: "hour".to_string(),
                from: Some(to_iso.clone()),
                to: Some(to_iso),
                days: Some(1),
            });
        }
        "today" | "day" | "last day" | "past day" | "this day" => {
            return Ok(ParsedWindow {
                window: "day".to_string(),
                from: Some(to_iso.clone()),
                to: Some(to_iso),
                days: Some(1),
            });
        }
        "yesterday" => {
            let yday = civil_from_days(today_days - 1);
            let iso = fmt_ymd(yday.0, yday.1, yday.2);
            return Ok(ParsedWindow {
                window: "yesterday".to_string(),
                from: Some(iso.clone()),
                to: Some(iso),
                days: Some(1),
            });
        }
        "week" | "last week" | "past week" | "this week" => {
            let start = civil_from_days(today_days - 7);
            return Ok(ParsedWindow {
                window: "week".to_string(),
                from: Some(fmt_ymd(start.0, start.1, start.2)),
                to: Some(to_iso),
                days: Some(7),
            });
        }
        "month" | "last month" | "past month" | "this month" => {
            let start = civil_from_days(today_days - 30);
            return Ok(ParsedWindow {
                window: "month".to_string(),
                from: Some(fmt_ymd(start.0, start.1, start.2)),
                to: Some(to_iso),
                days: Some(30),
            });
        }
        "year" | "last year" | "past year" | "this year" => {
            let start = civil_from_days(today_days - 365);
            return Ok(ParsedWindow {
                window: "year".to_string(),
                from: Some(fmt_ymd(start.0, start.1, start.2)),
                to: Some(to_iso),
                days: Some(365),
            });
        }
        _ => {}
    }

    // Strip leading "last "/"past " for relative numeric expressions ("last 3 months").
    let rel = norm
        .strip_prefix("last ")
        .or_else(|| norm.strip_prefix("past "))
        .unwrap_or(&norm);

    let split_idx = rel.find(|c: char| !c.is_ascii_digit()).unwrap_or(rel.len());
    if split_idx > 0 {
        let num_str = &rel[..split_idx];
        let unit = rel[split_idx..].trim();
        if let Ok(n) = num_str.parse::<u64>()
            && n > 0
        {
            let days = match unit {
                "m" | "min" | "mins" | "minute" | "minutes" => Some(n.div_ceil(1440)),
                "h" | "hr" | "hrs" | "hour" | "hours" => Some(n.div_ceil(24)),
                "d" | "day" | "days" => Some(n),
                "w" | "wk" | "wks" | "week" | "weeks" => Some(n.saturating_mul(7)),
                "mo" | "mos" | "month" | "months" => Some(n.saturating_mul(30)),
                "y" | "yr" | "yrs" | "year" | "years" => Some(n.saturating_mul(365)),
                _ => None,
            };
            if let Some(d) = days {
                let canonical_unit = match unit {
                    "m" | "min" | "mins" | "minute" | "minutes" => "min",
                    "h" | "hr" | "hrs" | "hour" | "hours" => "h",
                    "d" | "day" | "days" => "d",
                    "w" | "wk" | "wks" | "week" | "weeks" => "w",
                    "mo" | "mos" | "month" | "months" => "mo",
                    _ => "y",
                };
                let start = civil_from_days(today_days - (d as i64));
                return Ok(ParsedWindow {
                    window: format!("{n}{canonical_unit}"),
                    from: Some(fmt_ymd(start.0, start.1, start.2)),
                    to: Some(to_iso),
                    days: Some(d.max(1)),
                });
            }
        }
    }

    Err(BeastError::Config(format!(
        "unrecognized time window '{raw}' (try '24h', 'last week', '3 mo', '1y', '2024', or '2024-01-01..2024-06-30')"
    )))
}

/// Maps a [`ParsedWindow`] onto Reddit's supported `--time` buckets.
#[must_use]
pub fn to_reddit_time(pw: &ParsedWindow) -> &'static str {
    match pw.window.as_str() {
        "all" => "all",
        "hour" => "hour",
        _ => match pw.days {
            Some(d) if d <= 1 => "day",
            Some(d) if d <= 7 => "week",
            Some(d) if d <= 31 => "month",
            Some(d) if d <= 366 => "year",
            _ => "all",
        },
    }
}

/// Maps a [`ParsedWindow`] onto OSINT `--ioc-window` buckets.
#[must_use]
pub fn to_ioc_window(pw: &ParsedWindow) -> &'static str {
    match pw.days {
        Some(d) if d <= 1 => "today",
        Some(d) if d <= 7 => "week",
        Some(d) if d <= 31 => "month",
        _ => "year",
    }
}

/// Structured, user-friendly CLI error envelope for both human and `--json` output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorEnvelope {
    /// Short error headline.
    pub error: String,
    /// Clear explanation of why the command failed.
    pub why: String,
    /// Exact actionable fix suggestion.
    pub suggestion: String,
    /// Copy-pasteable working command example.
    pub example: String,
}

impl ErrorEnvelope {
    /// Builds a new [`ErrorEnvelope`].
    #[must_use]
    pub fn new(
        error: impl Into<String>,
        why: impl Into<String>,
        suggestion: impl Into<String>,
        example: impl Into<String>,
    ) -> Self {
        Self {
            error: error.into(),
            why: why.into(),
            suggestion: suggestion.into(),
            example: example.into(),
        }
    }

    /// Converts a [`BeastError`] into an actionable [`ErrorEnvelope`] with zero panics.
    #[must_use]
    pub fn from_beast_error(err: &BeastError) -> Self {
        let msg = err.to_string();
        let lower = msg.to_ascii_lowercase();

        if matches!(err, BeastError::InvalidUrl(_)) {
            return Self::new(
                "invalid URL scheme",
                msg,
                "Use an http:// or https:// URL, a bare domain (example.com), or a plain search keyword.",
                "bs fetch https://example.com",
            );
        }
        if lower.contains("must not be empty") {
            return Self::new(
                "missing target or query",
                msg,
                "Pass a non-empty keyword, domain, URL, or owner/repo slug.",
                "bs search \"rust async\"",
            );
        }
        if lower.contains("0 search hits") || lower.contains("0 matching hits") {
            return Self::new(
                "no matching target found",
                msg,
                "Try a broader keyword or pass a full URL (https://...) or owner/repo slug directly.",
                "bs fetch https://docs.rs/tokio",
            );
        }
        if lower.contains("unrecognized time window") || lower.contains("invalid date range") {
            return Self::new(
                "invalid time window",
                msg,
                "Use a relative span (24h, 7d, 3 mo, 1y), preset (last week), year (2024), or YYYY-MM-DD..YYYY-MM-DD.",
                "bs reddit \"rust\" --time week",
            );
        }
        if lower.contains("unknown config key") {
            return Self::new(
                "unknown config key",
                msg,
                "Use one of: mode, tools, allow_local_roots.",
                "bs config set mode lean",
            );
        }
        if lower.contains("unknown config action") {
            return Self::new(
                "unknown config action",
                msg,
                "Use 'show' to inspect or 'set <key> <value>' to update configuration.",
                "bs config show",
            );
        }
        if lower.contains("unknown client") {
            return Self::new(
                "unknown MCP client",
                msg,
                "Use a supported client name (claude, cursor, codex, gemini, vscode, windsurf, cline, zed, opencode) or 'all'.",
                "bs uninstall --client cursor --dry-run",
            );
        }
        if lower.contains("timeout") || lower.contains("timed out") {
            return Self::new(
                "request timed out",
                msg,
                "Increase --timeout (in ms for fetch) or retry if the remote host is slow.",
                "bs fetch https://example.com --timeout 60000",
            );
        }
        if lower.contains("reddit")
            && (lower.contains("403")
                || lower.contains("401")
                || lower.contains("auth")
                || lower.contains("blocked"))
        {
            return Self::new(
                "reddit access blocked or requires auth",
                msg,
                "Reddit returned HTTP 403/auth required. Supply --oauth-token / BS_REDDIT_OAUTH or --cookie-file for live API access, or retry later.",
                "bs reddit rust --limit 5",
            );
        }

        Self::new(
            "command failed",
            msg,
            "Run 'bs --help' or '<subcommand> --help' to verify arguments and flags.",
            "bs --help",
        )
    }

    /// Converts a `clap::Error` into an actionable [`ErrorEnvelope`] with fuzzy typo hints.
    #[must_use]
    pub fn from_clap_error(err: &clap::Error) -> Self {
        let raw = err.to_string();
        let why = raw
            .lines()
            .next()
            .unwrap_or("invalid command-line arguments")
            .trim()
            .trim_start_matches("error: ")
            .to_string();

        if let Some(hint) = suggest_from_clap_error(err) {
            let example = if let Some(cmd) = hint
                .strip_prefix("did you mean 'bs ")
                .and_then(|r| r.strip_suffix("'?"))
            {
                format!("bs {cmd} --help")
            } else {
                "bs --help".to_string()
            };
            return Self::new("invalid CLI argument", why, hint, example);
        }

        Self::new(
            "invalid CLI argument",
            why,
            "Check the command syntax and flags with '--help'.",
            "bs --help",
        )
    }

    /// Renders a concise, human-readable error block.
    #[must_use]
    pub fn format_human(&self) -> String {
        format!(
            "error: {}\n  why: {}\n  suggestion: {}\n  example: {}",
            self.error, self.why, self.suggestion, self.example
        )
    }

    /// Renders a valid JSON error envelope (`{ error, why, suggestion, example }`).
    #[must_use]
    pub fn format_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| {
            format!(
                "{{\"error\":\"{}\",\"why\":\"{}\",\"suggestion\":\"{}\",\"example\":\"{}\"}}",
                self.error.replace('"', "\\\""),
                self.why.replace('"', "\\\""),
                self.suggestion.replace('"', "\\\""),
                self.example.replace('"', "\\\""),
            )
        })
    }

    /// Renders either JSON or human-readable output depending on `json`.
    #[must_use]
    pub fn format(&self, json: bool) -> String {
        if json {
            self.format_json()
        } else {
            self.format_human()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn damerau_levenshtein_handles_edits_and_transpositions() {
        assert_eq!(damerau_levenshtein("search", "search"), 0);
        assert_eq!(damerau_levenshtein("serach", "search"), 1);
        assert_eq!(damerau_levenshtein("saerch", "search"), 1);
        assert_eq!(damerau_levenshtein("fethc", "fetch"), 1);
        assert_eq!(damerau_levenshtein("rdedit", "reddit"), 1);
        assert_eq!(damerau_levenshtein("", "abc"), 3);
        assert_eq!(damerau_levenshtein("abc", ""), 3);
    }

    #[test]
    fn fuzzy_subcommand_and_flag_suggestions() {
        assert_eq!(suggest_subcommand("serach"), Some("search"));
        assert_eq!(suggest_subcommand("saerch"), Some("search"));
        assert_eq!(suggest_subcommand("reddt"), Some("reddit"));
        assert_eq!(suggest_subcommand("confg"), Some("config"));
        assert_eq!(
            format_did_you_mean_subcommand("serach").as_deref(),
            Some("did you mean 'bs search'?")
        );
        assert_eq!(suggest_subcommand("zzzzzzzz"), None);

        assert_eq!(suggest_flag("--lmit", &[]).as_deref(), Some("--limit"));
        assert_eq!(suggest_flag("--jsno", &[]).as_deref(), Some("--json"));
        assert_eq!(
            format_did_you_mean_flag("--formt", &[]).as_deref(),
            Some("did you mean '--format'?")
        );
        assert_eq!(
            suggest_flag("--subreddt", &["--subreddit"]).as_deref(),
            Some("--subreddit")
        );
    }

    #[test]
    fn input_cleanup_hygiene_strips_quotes_punct_invisible_and_double_encoding() {
        assert_eq!(strip_surrounding_quotes("\"hello\""), "hello");
        assert_eq!(strip_surrounding_quotes("'\"nested\"'"), "nested");
        assert_eq!(strip_surrounding_quotes("\u{201C}curly\u{201D}"), "curly");
        assert_eq!(strip_surrounding_quotes("`code`"), "code");

        assert_eq!(
            strip_invisible_and_controls("  \u{200B}rust\u{202E}\u{00A0}\u{00A0}async\u{0007}  "),
            "rust async"
        );
        assert_eq!(
            clean_input("\"https://example.com/path),\""),
            "https://example.com/path"
        );
        assert_eq!(
            clean_input("https://en.wikipedia.org/wiki/Rust_(programming_language)."),
            "https://en.wikipedia.org/wiki/Rust_(programming_language)"
        );
        assert_eq!(
            decode_double_encoded_url("https%253A%252F%252Fexample.com%252Ffoo"),
            "https://example.com/foo"
        );
        assert_eq!(
            decode_double_encoded_url("https%3A%2F%2Fdocs.rs%2Fserde"),
            "https://docs.rs/serde"
        );
        assert_eq!(
            decode_double_encoded_url("https://example.com/search?q=a%2520b"),
            "https://example.com/search?q=a%20b"
        );
    }

    #[test]
    fn path_normalization_handles_windows_posix_and_file_uri() {
        assert_eq!(
            normalize_path(r"C:\Users\dev\\project\.\src\"),
            "C:/Users/dev/project/src"
        );
        assert_eq!(normalize_path("C:\\"), "C:/");
        assert_eq!(normalize_path("/var//log/./app/"), "/var/log/app");
        assert_eq!(
            normalize_path("file:///C:/Users/dev/readme.md"),
            "C:/Users/dev/readme.md"
        );
        assert_eq!(
            normalize_path("file:///tmp/test%20file.txt"),
            "/tmp/test file.txt"
        );
        assert_eq!(normalize_path(r"\\server\share\dir"), "//server/share/dir");
    }

    #[test]
    fn smart_input_auto_detector_classifies_all_variants() {
        assert_eq!(
            detect_input("\"https%253A%252F%252Fexample.com/a.\""),
            DetectedInput::Url("https://example.com/a".to_string())
        );
        assert_eq!(
            detect_input("docs.rs/tokio"),
            DetectedInput::BareDomain("docs.rs/tokio".to_string())
        );
        assert_eq!(
            detect_input("rust-lang/rust"),
            DetectedInput::RepoSlug("rust-lang/rust".to_string())
        );
        assert_eq!(
            detect_input(r"C:\repo\src\main.rs"),
            DetectedInput::LocalPath("C:/repo/src/main.rs".to_string())
        );
        assert_eq!(
            detect_input("./src/lib.rs"),
            DetectedInput::LocalPath("./src/lib.rs".to_string())
        );
        assert_eq!(
            detect_input("@rustlang"),
            DetectedInput::Handle("@rustlang".to_string())
        );
        assert_eq!(
            detect_input("serde@1.0.210"),
            DetectedInput::PackageVersion {
                name: "serde".to_string(),
                version: "1.0.210".to_string(),
            }
        );
        assert_eq!(
            detect_input("@scope/pkg@2.0.0"),
            DetectedInput::PackageVersion {
                name: "@scope/pkg".to_string(),
                version: "2.0.0".to_string(),
            }
        );
        assert_eq!(
            detect_input("doi:10.1145/1234567.89"),
            DetectedInput::Doi("10.1145/1234567.89".to_string())
        );
        assert_eq!(
            detect_input("rust async runtime"),
            DetectedInput::Keyword("rust async runtime".to_string())
        );
    }

    #[test]
    fn tolerant_window_parser_handles_relative_named_year_and_ranges() {
        let today = (2025, 3, 15);

        let w = parse_window_at("last week", today).unwrap();
        assert_eq!(w.window, "week");
        assert_eq!(w.from.as_deref(), Some("2025-03-08"));
        assert_eq!(w.to.as_deref(), Some("2025-03-15"));
        assert_eq!(w.days, Some(7));
        assert_eq!(to_reddit_time(&w), "week");
        assert_eq!(to_ioc_window(&w), "week");

        let h = parse_window_at("24h", today).unwrap();
        assert_eq!(h.window, "24h");
        assert_eq!(h.days, Some(1));
        assert_eq!(to_reddit_time(&h), "day");
        assert_eq!(to_ioc_window(&h), "today");

        let mo = parse_window_at("3 mo", today).unwrap();
        assert_eq!(mo.window, "3mo");
        assert_eq!(mo.days, Some(90));
        assert_eq!(to_reddit_time(&mo), "year");

        let y = parse_window_at("1y", today).unwrap();
        assert_eq!(y.window, "1y");
        assert_eq!(y.days, Some(365));

        let yr = parse_window_at("2024", today).unwrap();
        assert_eq!(yr.from.as_deref(), Some("2024-01-01"));
        assert_eq!(yr.to.as_deref(), Some("2024-12-31"));
        assert_eq!(yr.days, Some(366)); // leap year

        let rng = parse_window_at("2024-01-01..2024-01-10", today).unwrap();
        assert_eq!(rng.days, Some(10));

        assert!(parse_window_at("2024-02-30", today).is_err());
        assert!(parse_window_at("2024-05-01..2024-04-01", today).is_err());
        assert!(parse_window_at("banana", today).is_err());
    }

    #[test]
    fn error_envelopes_render_human_and_valid_json() {
        let env = ErrorEnvelope::from_beast_error(&BeastError::Config(
            "target URL or keyword must not be empty".to_string(),
        ));
        let human = env.format_human();
        assert!(human.contains("error:"));
        assert!(human.contains("why:"));
        assert!(human.contains("suggestion:"));
        assert!(human.contains("example:"));

        let json_str = env.format_json();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert!(parsed.get("error").is_some());
        assert!(parsed.get("why").is_some());
        assert!(parsed.get("suggestion").is_some());
        assert!(parsed.get("example").is_some());

        let clap_err = clap::Error::raw(
            ErrorKind::InvalidSubcommand,
            "error: unrecognized subcommand 'serach'\n\nUsage: bs <COMMAND>\n",
        );
        let clap_env = ErrorEnvelope::from_clap_error(&clap_err);
        assert!(
            clap_env.suggestion.contains("did you mean 'bs search'?"),
            "suggestion={}",
            clap_env.suggestion
        );
        assert_eq!(clap_env.example, "bs search --help");
    }
}

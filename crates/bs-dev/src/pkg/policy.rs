//! SPDX license policy evaluation and typosquat detection for supply-chain checks.

use serde::{Deserialize, Serialize};

use super::PkgEcosystem;

/// Broad license compatibility category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseCategory {
    /// Permissive licenses (e.g. MIT, Apache-2.0, BSD).
    Permissive,
    /// Weak / file-level copyleft licenses (e.g. LGPL, MPL-2.0, EPL).
    WeakCopyleft,
    /// Strong / network copyleft licenses (e.g. GPL, AGPL, SSPL).
    StrongCopyleft,
    /// Explicitly denied by policy.
    Denied,
    /// Missing or unrecognized SPDX identifier.
    Unknown,
}

/// Outcome of evaluating a license expression against a [`LicensePolicy`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseDecision {
    /// Permitted by policy.
    Allow,
    /// Requires manual review or warning.
    Warn,
    /// Rejected by policy.
    Deny,
}

/// Configurable SPDX license policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicensePolicy {
    /// SPDX identifiers always allowed (case-insensitive).
    pub allow: Vec<String>,
    /// SPDX identifiers always denied (case-insensitive).
    pub deny: Vec<String>,
    /// Whether weak copyleft licenses (LGPL, MPL-2.0, EPL) are allowed.
    pub allow_weak_copyleft: bool,
    /// Whether strong copyleft licenses (GPL, AGPL, SSPL) are allowed.
    pub allow_strong_copyleft: bool,
    /// Whether unknown/missing licenses emit a warning instead of being allowed.
    pub warn_on_unknown: bool,
}

impl Default for LicensePolicy {
    fn default() -> Self {
        Self {
            allow: Vec::new(),
            deny: Vec::new(),
            allow_weak_copyleft: true,
            allow_strong_copyleft: false,
            warn_on_unknown: true,
        }
    }
}

/// Evaluation result for a single SPDX license expression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseEvaluation {
    /// Original expression evaluated.
    pub expression: String,
    /// Detected license category.
    pub category: LicenseCategory,
    /// Policy decision.
    pub decision: LicenseDecision,
    /// Human-readable explanation.
    pub reason: String,
}

const PERMISSIVE_LICENSES: &[&str] = &[
    "MIT",
    "APACHE-2.0",
    "BSD-2-CLAUSE",
    "BSD-3-CLAUSE",
    "BSD-0-CLAUSE",
    "0BSD",
    "ISC",
    "UNLICENSE",
    "CC0-1.0",
    "ZLIB",
    "BSL-1.0",
    "BLUEOAK-1.0.0",
    "MIT-0",
    "UNICODE-DFS-2016",
    "UNICODE-3.0",
    "WTFPL",
    "ARTISTIC-2.0",
];

const WEAK_COPYLEFT_LICENSES: &[&str] = &[
    "LGPL-2.0",
    "LGPL-2.0-ONLY",
    "LGPL-2.0-OR-LATER",
    "LGPL-2.1",
    "LGPL-2.1-ONLY",
    "LGPL-2.1-OR-LATER",
    "LGPL-3.0",
    "LGPL-3.0-ONLY",
    "LGPL-3.0-OR-LATER",
    "MPL-2.0",
    "EPL-1.0",
    "EPL-2.0",
    "CDDL-1.0",
    "CDDL-1.1",
];

const STRONG_COPYLEFT_LICENSES: &[&str] = &[
    "GPL-2.0",
    "GPL-2.0-ONLY",
    "GPL-2.0-OR-LATER",
    "GPL-3.0",
    "GPL-3.0-ONLY",
    "GPL-3.0-OR-LATER",
    "AGPL-3.0",
    "AGPL-3.0-ONLY",
    "AGPL-3.0-OR-LATER",
    "SSPL-1.0",
    "EUPL-1.2",
    "CPAL-1.0",
    "OSL-3.0",
];

/// Evaluates an SPDX license expression (`MIT`, `MIT OR Apache-2.0`, `MIT AND GPL-3.0-only`, etc.)
/// against the supplied [`LicensePolicy`].
#[must_use]
pub fn evaluate_license(expr: &str, policy: &LicensePolicy) -> LicenseEvaluation {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        let decision = if policy.warn_on_unknown {
            LicenseDecision::Warn
        } else {
            LicenseDecision::Allow
        };
        return LicenseEvaluation {
            expression: String::new(),
            category: LicenseCategory::Unknown,
            decision,
            reason: "missing license expression".to_string(),
        };
    }

    let (category, decision, reason) = eval_expr(trimmed, policy);
    LicenseEvaluation {
        expression: trimmed.to_string(),
        category,
        decision,
        reason,
    }
}

fn eval_expr(expr: &str, policy: &LicensePolicy) -> (LicenseCategory, LicenseDecision, String) {
    let s = strip_outer_parens(expr.trim());

    // Lowest precedence: OR (least restrictive option wins).
    if let Some(parts) = split_top_level_op(s, "OR") {
        let mut best: Option<(LicenseCategory, LicenseDecision, String)> = None;
        for part in parts {
            let res = eval_expr(part, policy);
            if best
                .as_ref()
                .is_none_or(|b| decision_rank(res.1) < decision_rank(b.1))
            {
                best = Some(res);
            }
        }
        if let Some(b) = best {
            return b;
        }
    }

    // Higher precedence: AND (most restrictive option wins).
    if let Some(parts) = split_top_level_op(s, "AND") {
        let mut worst: Option<(LicenseCategory, LicenseDecision, String)> = None;
        for part in parts {
            let res = eval_expr(part, policy);
            if worst
                .as_ref()
                .is_none_or(|w| decision_rank(res.1) > decision_rank(w.1))
            {
                worst = Some(res);
            }
        }
        if let Some(w) = worst {
            return w;
        }
    }

    eval_single_id(s, policy)
}

fn eval_single_id(id: &str, policy: &LicensePolicy) -> (LicenseCategory, LicenseDecision, String) {
    let upper = id.trim().to_ascii_uppercase();

    if policy
        .deny
        .iter()
        .any(|d| d.trim().eq_ignore_ascii_case(&upper))
    {
        return (
            LicenseCategory::Denied,
            LicenseDecision::Deny,
            format!("explicitly denied by policy: {id}"),
        );
    }

    if policy
        .allow
        .iter()
        .any(|a| a.trim().eq_ignore_ascii_case(&upper))
    {
        return (
            classify_known_id(&upper),
            LicenseDecision::Allow,
            format!("explicitly allowed by policy: {id}"),
        );
    }

    let category = classify_known_id(&upper);
    match category {
        LicenseCategory::Permissive => (
            category,
            LicenseDecision::Allow,
            format!("permissive license: {id}"),
        ),
        LicenseCategory::WeakCopyleft => {
            if policy.allow_weak_copyleft {
                (
                    category,
                    LicenseDecision::Allow,
                    format!("weak copyleft allowed by policy: {id}"),
                )
            } else {
                (
                    category,
                    LicenseDecision::Warn,
                    format!("weak copyleft requires review: {id}"),
                )
            }
        }
        LicenseCategory::StrongCopyleft => {
            if policy.allow_strong_copyleft {
                (
                    category,
                    LicenseDecision::Allow,
                    format!("strong copyleft allowed by policy: {id}"),
                )
            } else {
                (
                    category,
                    LicenseDecision::Deny,
                    format!("strong copyleft blocked by policy: {id}"),
                )
            }
        }
        LicenseCategory::Denied => (
            category,
            LicenseDecision::Deny,
            format!("denied license: {id}"),
        ),
        LicenseCategory::Unknown => {
            if policy.warn_on_unknown {
                (
                    category,
                    LicenseDecision::Warn,
                    format!("unknown SPDX license identifier: {id}"),
                )
            } else {
                (
                    category,
                    LicenseDecision::Allow,
                    format!("unknown SPDX license permitted by policy: {id}"),
                )
            }
        }
    }
}

fn classify_known_id(upper: &str) -> LicenseCategory {
    if PERMISSIVE_LICENSES.contains(&upper) {
        LicenseCategory::Permissive
    } else if WEAK_COPYLEFT_LICENSES.contains(&upper) {
        LicenseCategory::WeakCopyleft
    } else if STRONG_COPYLEFT_LICENSES.contains(&upper) {
        LicenseCategory::StrongCopyleft
    } else {
        LicenseCategory::Unknown
    }
}

const fn decision_rank(d: LicenseDecision) -> u8 {
    match d {
        LicenseDecision::Allow => 0,
        LicenseDecision::Warn => 1,
        LicenseDecision::Deny => 2,
    }
}

fn strip_outer_parens(mut s: &str) -> &str {
    loop {
        if !(s.starts_with('(') && s.ends_with(')')) {
            return s;
        }
        let mut depth = 0usize;
        let mut wraps_all = true;
        for (idx, ch) in s.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 && idx + ch.len_utf8() < s.len() {
                        wraps_all = false;
                        break;
                    }
                }
                _ => {}
            }
        }
        if wraps_all && depth == 0 {
            s = s[1..s.len() - 1].trim();
        } else {
            return s;
        }
    }
}

fn split_top_level_op<'a>(s: &'a str, op: &str) -> Option<Vec<&'a str>> {
    let bytes = s.as_bytes();
    let op_len = op.len();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut parts = Vec::new();
    let mut i = 0usize;

    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' if depth == 0 => {
                let mut j = i;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j + op_len < bytes.len()
                    && bytes[j..j + op_len].eq_ignore_ascii_case(op.as_bytes())
                    && bytes[j + op_len].is_ascii_whitespace()
                {
                    let piece = s[start..i].trim();
                    if !piece.is_empty() {
                        parts.push(piece);
                    }
                    let mut after = j + op_len;
                    while after < bytes.len() && bytes[after].is_ascii_whitespace() {
                        after += 1;
                    }
                    start = after;
                    i = after;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }

    if parts.is_empty() {
        None
    } else {
        let tail = s[start..].trim();
        if !tail.is_empty() {
            parts.push(tail);
        }
        Some(parts)
    }
}

/// Potential typosquat match against a popular package in the same ecosystem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TyposquatMatch {
    /// Suspicious candidate package name.
    pub candidate: String,
    /// Popular package name it resembles.
    pub similar_to: String,
    /// Damerau-Levenshtein (optimal string alignment) edit distance.
    pub distance: usize,
    /// Ecosystem checked.
    pub ecosystem: PkgEcosystem,
}

const POPULAR_CRATES: &[&str] = &[
    "serde",
    "serde_json",
    "tokio",
    "clap",
    "reqwest",
    "anyhow",
    "thiserror",
    "tracing",
    "regex",
    "chrono",
    "rand",
    "hyper",
    "axum",
    "futures",
    "itertools",
    "syn",
    "quote",
    "uuid",
    "url",
    "log",
];

const POPULAR_NPM: &[&str] = &[
    "lodash",
    "express",
    "react",
    "react-dom",
    "axios",
    "typescript",
    "chalk",
    "commander",
    "moment",
    "webpack",
    "eslint",
    "prettier",
    "next",
    "zod",
    "dotenv",
    "uuid",
    "debug",
    "semver",
    "yargs",
    "undici",
];

const POPULAR_PYPI: &[&str] = &[
    "requests",
    "numpy",
    "pandas",
    "urllib3",
    "certifi",
    "boto3",
    "pydantic",
    "fastapi",
    "flask",
    "django",
    "pytest",
    "scipy",
    "matplotlib",
    "sqlalchemy",
    "cryptography",
    "httpx",
    "click",
    "pyyaml",
    "pillow",
    "scikit-learn",
];

const POPULAR_GO: &[&str] = &[
    "github.com/gin-gonic/gin",
    "github.com/stretchr/testify",
    "github.com/spf13/cobra",
    "github.com/sirupsen/logrus",
    "go.uber.org/zap",
    "golang.org/x/sync",
    "golang.org/x/net",
    "github.com/gorilla/mux",
    "gorm.io/gorm",
    "github.com/google/uuid",
];

/// Computes bounded optimal string alignment (Damerau-Levenshtein) distance between two strings.
#[must_use]
pub fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let m = ac.len();
    let n = bc.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }

    let mut d = vec![vec![0usize; n + 1]; m + 1];
    for (i, row) in d.iter_mut().enumerate().take(m + 1) {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate().take(n + 1) {
        *cell = j;
    }

    for i in 1..=m {
        for j in 1..=n {
            let cost = usize::from(ac[i - 1] != bc[j - 1]);
            let mut val = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && ac[i - 1] == bc[j - 2] && ac[i - 2] == bc[j - 1] {
                val = val.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = val;
        }
    }
    d[m][n]
}

/// Checks whether `name` closely resembles a popular package in `ecosystem`
/// within `max_distance` Damerau-Levenshtein edits (excluding exact matches).
#[must_use]
pub fn check_typosquat(
    ecosystem: PkgEcosystem,
    name: &str,
    max_distance: usize,
) -> Option<TyposquatMatch> {
    if max_distance == 0 {
        return None;
    }
    let normalized = name.trim().to_ascii_lowercase();
    if normalized.len() < 3 {
        return None;
    }

    let popular = match ecosystem {
        PkgEcosystem::CratesIo => POPULAR_CRATES,
        PkgEcosystem::Npm => POPULAR_NPM,
        PkgEcosystem::Pypi => POPULAR_PYPI,
        PkgEcosystem::Go => POPULAR_GO,
        _ => return None,
    };

    let mut best: Option<TyposquatMatch> = None;
    for &target in popular {
        if normalized == target {
            return None;
        }
        let len_diff = normalized.len().abs_diff(target.len());
        if len_diff > max_distance {
            continue;
        }
        let dist = damerau_levenshtein(&normalized, target);
        if dist >= 1 && dist <= max_distance && best.as_ref().is_none_or(|b| dist < b.distance) {
            best = Some(TyposquatMatch {
                candidate: name.trim().to_string(),
                similar_to: target.to_string(),
                distance: dist,
                ecosystem,
            });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_spdx_expressions_and_policies() {
        let policy = LicensePolicy::default();

        let mit = evaluate_license("MIT", &policy);
        assert_eq!(mit.category, LicenseCategory::Permissive);
        assert_eq!(mit.decision, LicenseDecision::Allow);

        let dual = evaluate_license("MIT OR GPL-3.0-only", &policy);
        assert_eq!(dual.decision, LicenseDecision::Allow);

        let both = evaluate_license("MIT AND GPL-3.0-only", &policy);
        assert_eq!(both.category, LicenseCategory::StrongCopyleft);
        assert_eq!(both.decision, LicenseDecision::Deny);

        let unknown = evaluate_license("Custom-Proprietary-99", &policy);
        assert_eq!(unknown.category, LicenseCategory::Unknown);
        assert_eq!(unknown.decision, LicenseDecision::Warn);

        let mut strict = policy.clone();
        strict.allow_weak_copyleft = false;
        strict.deny.push("BSD-3-Clause".to_string());
        assert_eq!(
            evaluate_license("MPL-2.0", &strict).decision,
            LicenseDecision::Warn
        );
        assert_eq!(
            evaluate_license("BSD-3-Clause", &strict).decision,
            LicenseDecision::Deny
        );

        assert!(!policy.allow_strong_copyleft);
        assert_eq!(
            evaluate_license("GPL-3.0-only", &policy).decision,
            LicenseDecision::Deny
        );
        let mut allow_copyleft = policy;
        allow_copyleft.allow_strong_copyleft = true;
        assert_eq!(
            evaluate_license("GPL-3.0-only", &allow_copyleft).decision,
            LicenseDecision::Allow
        );
        assert_eq!(
            evaluate_license("AGPL-3.0-only", &allow_copyleft).decision,
            LicenseDecision::Allow
        );
    }

    #[test]
    fn detects_typosquats_with_damerau_levenshtein() {
        assert_eq!(damerau_levenshtein("reqeusts", "requests"), 1);
        assert_eq!(damerau_levenshtein("serd", "serde"), 1);
        assert_eq!(damerau_levenshtein("requests", "requests"), 0);

        let hit = check_typosquat(PkgEcosystem::Pypi, "reqeusts", 2).expect("should match");
        assert_eq!(hit.similar_to, "requests");
        assert_eq!(hit.distance, 1);

        assert!(check_typosquat(PkgEcosystem::Pypi, "requests", 2).is_none());
        assert!(check_typosquat(PkgEcosystem::CratesIo, "srede", 1).is_some());
        assert!(check_typosquat(PkgEcosystem::Npm, "totally-unrelated-package-xyz", 2).is_none());
    }
}

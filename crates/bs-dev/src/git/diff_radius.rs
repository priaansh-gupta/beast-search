//! Unified diff blast-radius analyzer: summarizes changed files, hunks,
//! impacted modules, sensitive paths, and a deterministic risk score (0-100).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Coarse risk band derived from a blast-radius score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    /// Small, localized change.
    Low,
    /// Moderate multi-file or multi-hunk change.
    Medium,
    /// Broad cross-module or sensitive-path change.
    High,
    /// Very large or high-risk security/infrastructure change.
    Critical,
}

/// Per-file statistics extracted from a unified diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiffStat {
    /// Repository-relative file path.
    pub path: String,
    /// Logical module path derived from parent directories.
    pub module: String,
    /// Number of added lines.
    pub additions: usize,
    /// Number of deleted lines.
    pub deletions: usize,
    /// Number of `@@ ... @@` hunks.
    pub hunks: usize,
    /// Whether the path matches security, auth, dependency, or CI sensitivity heuristics.
    pub is_sensitive: bool,
}

/// Summary report returned by [`analyze_diff_blast_radius`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlastRadiusReport {
    /// Total files modified.
    pub files_changed: usize,
    /// Total added lines across all files.
    pub total_additions: usize,
    /// Total deleted lines across all files.
    pub total_deletions: usize,
    /// Total diff hunks across all files.
    pub total_hunks: usize,
    /// Sorted list of impacted logical modules.
    pub impacted_modules: Vec<String>,
    /// Sorted list of sensitive files touched.
    pub sensitive_files: Vec<String>,
    /// Per-file breakdown.
    pub files: Vec<FileDiffStat>,
    /// Deterministic risk score (`0..=100`).
    pub risk_score: u8,
    /// Coarse risk level.
    pub risk_level: RiskLevel,
    /// Concise one-line human-readable summary.
    pub summary: String,
}

const SENSITIVE_MARKERS: &[&str] = &[
    "auth",
    "security",
    "crypto",
    "secret",
    "token",
    "permission",
    ".github/workflows",
    "cargo.toml",
    "cargo.lock",
    "package.json",
    "package-lock.json",
    "go.mod",
    "requirements.txt",
    "dockerfile",
    "migrations/",
    ".env",
];

/// Parses a unified diff string into a [`BlastRadiusReport`].
#[must_use]
pub fn analyze_diff_blast_radius(diff: &str) -> BlastRadiusReport {
    let mut files: Vec<FileDiffStat> = Vec::new();
    let mut current: Option<FileDiffStat> = None;

    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            if let Some(done) = current.take() {
                files.push(done);
            }
            let path = parse_diff_git_path(rest);
            current = Some(new_stat(path));
            continue;
        }
        if let Some(rest) = line.strip_prefix("+++ b/") {
            if let Some(ref mut stat) = current {
                stat.path = rest.trim().to_string();
                stat.module = derive_module(&stat.path);
                stat.is_sensitive = is_sensitive_path(&stat.path);
            } else {
                current = Some(new_stat(rest.trim().to_string()));
            }
            continue;
        }
        if line.starts_with("--- ") || line.starts_with("+++ ") {
            continue;
        }
        if line.starts_with("@@ ") {
            if let Some(ref mut stat) = current {
                stat.hunks += 1;
            }
            continue;
        }
        if let Some(ref mut stat) = current {
            if line.starts_with('+') {
                stat.additions += 1;
            } else if line.starts_with('-') {
                stat.deletions += 1;
            }
        }
    }
    if let Some(done) = current.take() {
        files.push(done);
    }

    let files_changed = files.len();
    let total_additions: usize = files.iter().map(|f| f.additions).sum();
    let total_deletions: usize = files.iter().map(|f| f.deletions).sum();
    let total_hunks: usize = files.iter().map(|f| f.hunks).sum();

    let mut modules_set = BTreeSet::new();
    let mut sensitive_set = BTreeSet::new();
    for f in &files {
        modules_set.insert(f.module.clone());
        if f.is_sensitive {
            sensitive_set.insert(f.path.clone());
        }
    }
    let impacted_modules: Vec<String> = modules_set.into_iter().collect();
    let sensitive_files: Vec<String> = sensitive_set.into_iter().collect();

    let churn = total_additions + total_deletions;
    let raw_score = (files_changed * 6)
        + (impacted_modules.len() * 10)
        + (total_hunks * 2)
        + (churn / 15)
        + (sensitive_files.len() * 15);
    let risk_score = u8::try_from(raw_score.min(100)).unwrap_or(100);
    let risk_level = match risk_score {
        0..=24 => RiskLevel::Low,
        25..=49 => RiskLevel::Medium,
        50..=74 => RiskLevel::High,
        _ => RiskLevel::Critical,
    };

    let summary = format!(
        "{files_changed} file(s), {} module(s), {total_hunks} hunk(s), +{total_additions}/-{total_deletions}, risk {risk_score}/100 ({risk_level:?})",
        impacted_modules.len()
    );

    BlastRadiusReport {
        files_changed,
        total_additions,
        total_deletions,
        total_hunks,
        impacted_modules,
        sensitive_files,
        files,
        risk_score,
        risk_level,
        summary,
    }
}

fn new_stat(path: String) -> FileDiffStat {
    let module = derive_module(&path);
    let is_sensitive = is_sensitive_path(&path);
    FileDiffStat {
        path,
        module,
        additions: 0,
        deletions: 0,
        hunks: 0,
        is_sensitive,
    }
}

fn parse_diff_git_path(rest: &str) -> String {
    if let Some((_, b_part)) = rest.split_once(" b/") {
        b_part.trim().to_string()
    } else {
        rest.trim().to_string()
    }
}

fn derive_module(path: &str) -> String {
    let norm = path.replace('\\', "/");
    if let Some((parent, _)) = norm.rsplit_once('/') {
        parent.to_string()
    } else {
        "root".to_string()
    }
}

fn is_sensitive_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    SENSITIVE_MARKERS.iter().any(|m| lower.contains(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_unified_diff_modules_and_risk_score() {
        let diff = r#"diff --git a/crates/app/src/auth/token.rs b/crates/app/src/auth/token.rs
index 1111111..2222222 100644
--- a/crates/app/src/auth/token.rs
+++ b/crates/app/src/auth/token.rs
@@ -1,3 +1,5 @@
 fn verify() {
-    old();
+    new_a();
+    new_b();
 }
diff --git a/crates/app/src/ui/view.rs b/crates/app/src/ui/view.rs
--- a/crates/app/src/ui/view.rs
+++ b/crates/app/src/ui/view.rs
@@ -10,1 +10,2 @@
+let ok = true;
"#;
        let report = analyze_diff_blast_radius(diff);
        assert_eq!(report.files_changed, 2);
        assert_eq!(report.total_hunks, 2);
        assert_eq!(report.total_additions, 3);
        assert_eq!(report.total_deletions, 1);
        assert_eq!(
            report.impacted_modules,
            vec!["crates/app/src/auth", "crates/app/src/ui"]
        );
        assert_eq!(report.sensitive_files, vec!["crates/app/src/auth/token.rs"]);
        assert!(report.risk_score >= 40);
        assert_ne!(report.risk_level, RiskLevel::Low);
    }
}

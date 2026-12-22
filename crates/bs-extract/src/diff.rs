//! Snapshot diffing helper for change tracking across repeated extractions.
//!
//! Classifies transitions as `new`, `same`, `changed`, or `removed` and
//! produces a compact unified diff summary with zero external dependencies.

use serde::{Deserialize, Serialize};

/// Classification of a snapshot transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiffStatus {
    /// No previous snapshot existed; current content is new.
    New,
    /// Previous and current snapshots are identical.
    Same,
    /// Both snapshots existed and differ.
    Changed,
    /// Previous snapshot existed; current content is missing/removed.
    Removed,
}

impl DiffStatus {
    /// Returns the lowercase label (`"new"`, `"same"`, `"changed"`, `"removed"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Same => "same",
            Self::Changed => "changed",
            Self::Removed => "removed",
        }
    }
}

/// Compact diff result comparing a previous and current extracted snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotDiff {
    /// Overall status classification.
    pub status: DiffStatus,
    /// Number of added lines in `next`.
    pub added_lines: usize,
    /// Number of removed lines from `prev`.
    pub removed_lines: usize,
    /// Number of unchanged lines shared between `prev` and `next`.
    pub unchanged_lines: usize,
    /// Compact unified-diff summary string.
    pub summary: String,
}

const MAX_LCS_CELLS: usize = 250_000;

/// Compares two optional text snapshots and returns a structured [`SnapshotDiff`].
#[must_use]
pub fn diff_snapshots(prev: Option<&str>, next: Option<&str>) -> SnapshotDiff {
    match (prev, next) {
        (None, None) => SnapshotDiff {
            status: DiffStatus::Same,
            added_lines: 0,
            removed_lines: 0,
            unchanged_lines: 0,
            summary: String::new(),
        },
        (None, Some(n)) => {
            let lines: Vec<&str> = split_lines(n);
            let mut summary = String::from("--- prev\n+++ next\n");
            for line in &lines {
                summary.push('+');
                summary.push_str(line);
                summary.push('\n');
            }
            SnapshotDiff {
                status: DiffStatus::New,
                added_lines: lines.len(),
                removed_lines: 0,
                unchanged_lines: 0,
                summary,
            }
        }
        (Some(p), None) => {
            let lines: Vec<&str> = split_lines(p);
            let mut summary = String::from("--- prev\n+++ next\n");
            for line in &lines {
                summary.push('-');
                summary.push_str(line);
                summary.push('\n');
            }
            SnapshotDiff {
                status: DiffStatus::Removed,
                added_lines: 0,
                removed_lines: lines.len(),
                unchanged_lines: 0,
                summary,
            }
        }
        (Some(p), Some(n)) => {
            if p == n {
                let count = split_lines(p).len();
                return SnapshotDiff {
                    status: DiffStatus::Same,
                    added_lines: 0,
                    removed_lines: 0,
                    unchanged_lines: count,
                    summary: String::new(),
                };
            }
            compute_line_diff(&split_lines(p), &split_lines(n))
        }
    }
}

fn split_lines(s: &str) -> Vec<&str> {
    if s.is_empty() {
        Vec::new()
    } else {
        s.lines().collect()
    }
}

#[derive(Clone, Copy)]
enum Edit<'a> {
    Same(&'a str),
    Remove(&'a str),
    Add(&'a str),
}

fn compute_line_diff<'a>(a: &[&'a str], b: &[&'a str]) -> SnapshotDiff {
    // Trim common prefix and suffix to shrink DP table size.
    let mut prefix = 0;
    while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < (a.len() - prefix)
        && suffix < (b.len() - prefix)
        && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let mid_a = &a[prefix..a.len() - suffix];
    let mid_b = &b[prefix..b.len() - suffix];

    let mut edits = Vec::with_capacity(a.len() + b.len());
    for &line in &a[..prefix] {
        edits.push(Edit::Same(line));
    }

    if mid_a.len().saturating_mul(mid_b.len()) <= MAX_LCS_CELLS {
        push_lcs_edits(mid_a, mid_b, &mut edits);
    } else {
        for &line in mid_a {
            edits.push(Edit::Remove(line));
        }
        for &line in mid_b {
            edits.push(Edit::Add(line));
        }
    }

    for &line in &a[a.len() - suffix..] {
        edits.push(Edit::Same(line));
    }

    let mut added = 0usize;
    let mut removed = 0usize;
    let mut unchanged = 0usize;
    let mut summary = String::from("--- prev\n+++ next\n");

    let mut i = 0;
    while i < edits.len() {
        match edits[i] {
            Edit::Same(_) => {
                unchanged += 1;
                i += 1;
            }
            Edit::Remove(_) | Edit::Add(_) => {
                let start = i.saturating_sub(1);
                let mut end = i;
                while end < edits.len() && !matches!(edits[end], Edit::Same(_)) {
                    end += 1;
                }
                let ctx_end = (end + 1).min(edits.len());
                summary.push_str(&format!("@@ -{} +{} @@\n", start + 1, start + 1));
                for &e in &edits[start..ctx_end] {
                    match e {
                        Edit::Same(line) => {
                            summary.push(' ');
                            summary.push_str(line);
                            summary.push('\n');
                        }
                        Edit::Remove(line) => {
                            removed += 1;
                            summary.push('-');
                            summary.push_str(line);
                            summary.push('\n');
                        }
                        Edit::Add(line) => {
                            added += 1;
                            summary.push('+');
                            summary.push_str(line);
                            summary.push('\n');
                        }
                    }
                }
                if ctx_end > end {
                    unchanged += 1;
                }
                i = ctx_end;
            }
        }
    }

    SnapshotDiff {
        status: DiffStatus::Changed,
        added_lines: added,
        removed_lines: removed,
        unchanged_lines: unchanged,
        summary,
    }
}

fn push_lcs_edits<'a>(a: &[&'a str], b: &[&'a str], out: &mut Vec<Edit<'a>>) {
    let n = a.len();
    let m = b.len();
    let stride = m + 1;
    let mut dp = vec![0u32; (n + 1) * stride];

    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * stride + j] = if a[i] == b[j] {
                dp[(i + 1) * stride + j + 1] + 1
            } else {
                dp[(i + 1) * stride + j].max(dp[i * stride + j + 1])
            };
        }
    }

    let mut i = 0;
    let mut j = 0;
    while i < n && j < m {
        if a[i] == b[j] {
            out.push(Edit::Same(a[i]));
            i += 1;
            j += 1;
        } else if dp[(i + 1) * stride + j] >= dp[i * stride + j + 1] {
            out.push(Edit::Remove(a[i]));
            i += 1;
        } else {
            out.push(Edit::Add(b[j]));
            j += 1;
        }
    }
    while i < n {
        out.push(Edit::Remove(a[i]));
        i += 1;
    }
    while j < m {
        out.push(Edit::Add(b[j]));
        j += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_new_same_changed_removed() {
        let d_new = diff_snapshots(None, Some("alpha\nbeta"));
        assert_eq!(d_new.status, DiffStatus::New);
        assert_eq!(d_new.added_lines, 2);
        assert!(d_new.summary.contains("+alpha"));

        let d_same = diff_snapshots(Some("alpha\nbeta"), Some("alpha\nbeta"));
        assert_eq!(d_same.status, DiffStatus::Same);
        assert_eq!(d_same.unchanged_lines, 2);
        assert!(d_same.summary.is_empty());

        let d_changed = diff_snapshots(Some("line1\nold\nline3"), Some("line1\nnew\nline3"));
        assert_eq!(d_changed.status, DiffStatus::Changed);
        assert_eq!(d_changed.removed_lines, 1);
        assert_eq!(d_changed.added_lines, 1);
        assert!(d_changed.summary.contains("-old"));
        assert!(d_changed.summary.contains("+new"));

        let d_removed = diff_snapshots(Some("gone"), None);
        assert_eq!(d_removed.status, DiffStatus::Removed);
        assert_eq!(d_removed.removed_lines, 1);
        assert!(d_removed.summary.contains("-gone"));
    }
}

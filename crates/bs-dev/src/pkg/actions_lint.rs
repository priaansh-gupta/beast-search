//! Pure-Rust static security linter for GitHub Actions workflow YAML files.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

static RE_USES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r##"uses:\s*['"]?([^\s'"#]+)['"]?"##).expect("uses regex"));
static RE_UNTRUSTED_EXPR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\$\{\{\s*(github\.event\.[^\s}]+)\s*\}\}").expect("untrusted expr regex")
});

/// Finding severity level for workflow static linting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LintSeverity {
    /// High-risk privilege escalation or code injection pattern.
    High,
    /// Medium-risk supply-chain hardening gap.
    Medium,
    /// Informational or low-risk issue.
    Low,
}

/// A single static security finding in a GitHub Actions workflow file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowFinding {
    /// Stable rule identifier (e.g. `GHA001`).
    pub rule_id: String,
    /// Severity level.
    pub severity: LintSeverity,
    /// 1-based line number where the finding occurred.
    pub line: usize,
    /// Human-readable description of the issue.
    pub message: String,
    /// Trimmed offending line snippet.
    pub snippet: String,
}

/// Performs static security checks on a GitHub Actions workflow YAML document.
///
/// Rules implemented:
/// - `GHA001` (`High`): `pull_request_target` combined with checkout of untrusted PR head ref/SHA.
/// - `GHA002` (`Medium`): Remote `uses:` action not pinned to a full 40-character hex commit SHA.
/// - `GHA003` (`High`): Overly broad `permissions: write-all`.
/// - `GHA004` (`High`): Untrusted `${{ github.event.* }}` interpolation inside `run:` blocks.
#[must_use]
pub fn lint_github_workflow(yaml: &str) -> Vec<WorkflowFinding> {
    let mut findings = Vec::new();
    let has_pr_target = has_pull_request_target_trigger(yaml);

    let mut in_run_block = false;
    let mut run_indent = 0usize;
    let mut in_checkout_step = false;
    let mut checkout_indent = 0usize;

    for (idx, raw_line) in yaml.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw_line.len() - raw_line.trim_start().len();

        // Exit multiline `run:` block when indentation drops back to or below key indent.
        if in_run_block && indent <= run_indent {
            in_run_block = false;
        }
        if in_checkout_step
            && (indent < checkout_indent
                || (indent == checkout_indent && trimmed.starts_with("- ")))
        {
            in_checkout_step = false;
        }

        // GHA003: permissions: write-all
        if trimmed == "permissions: write-all"
            || trimmed == "permissions: 'write-all'"
            || trimmed == "permissions: \"write-all\""
        {
            findings.push(WorkflowFinding {
                rule_id: "GHA003".to_string(),
                severity: LintSeverity::High,
                line: line_no,
                message: "Overly broad `permissions: write-all`; grant least-privilege scopes."
                    .to_string(),
                snippet: trimmed.to_string(),
            });
        }

        // GHA002: unpinned `uses:` actions
        if let Some(caps) = RE_USES.captures(trimmed)
            && let Some(action_ref) = caps.get(1).map(|m| m.as_str())
        {
            if has_pr_target {
                if action_ref.starts_with("actions/checkout@") || action_ref == "actions/checkout" {
                    in_checkout_step = true;
                    checkout_indent = indent;
                } else {
                    in_checkout_step = false;
                }
            }
            if is_unpinned_remote_action(action_ref) {
                findings.push(WorkflowFinding {
                    rule_id: "GHA002".to_string(),
                    severity: LintSeverity::Medium,
                    line: line_no,
                    message: format!(
                        "Action `{action_ref}` is not pinned to a 40-char commit SHA."
                    ),
                    snippet: trimmed.to_string(),
                });
            }
        }

        // GHA001: pull_request_target + checkout of untrusted PR head
        if has_pr_target
            && in_checkout_step
            && trimmed.starts_with("ref:")
            && (trimmed.contains("github.event.pull_request.head")
                || trimmed.contains("refs/pull/"))
        {
            findings.push(WorkflowFinding {
                rule_id: "GHA001".to_string(),
                severity: LintSeverity::High,
                line: line_no,
                message: "`pull_request_target` checks out untrusted PR head ref/SHA.".to_string(),
                snippet: trimmed.to_string(),
            });
        }

        // Track `run:` (and `- run:`) single-line and multiline blocks for GHA004
        let step_body = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        if let Some(after_run_raw) = step_body.strip_prefix("run:") {
            let after_run = after_run_raw.trim();
            if after_run == "|"
                || after_run == "|-"
                || after_run == "|+"
                || after_run == ">"
                || after_run == ">-"
                || after_run == ">+"
            {
                in_run_block = true;
                run_indent = indent;
            } else {
                check_untrusted_interpolation(after_run, line_no, trimmed, &mut findings);
            }
        } else if in_run_block {
            check_untrusted_interpolation(trimmed, line_no, trimmed, &mut findings);
        }
    }

    findings
}

fn has_pull_request_target_trigger(yaml: &str) -> bool {
    yaml.lines().any(|raw_line| {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return false;
        }
        let code = trimmed.split('#').next().unwrap_or("").trim();
        if code == "pull_request_target"
            || code.starts_with("pull_request_target:")
            || code.starts_with("- pull_request_target")
        {
            return true;
        }
        if let Some(after_on) = code.strip_prefix("on:") {
            let val = after_on.trim();
            if val == "pull_request_target" {
                return true;
            }
            if let Some(inner) = val.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                return inner
                    .split(',')
                    .any(|item| item.trim().trim_matches(['\'', '"']) == "pull_request_target");
            }
        }
        false
    })
}

fn check_untrusted_interpolation(
    text: &str,
    line_no: usize,
    snippet: &str,
    findings: &mut Vec<WorkflowFinding>,
) {
    for caps in RE_UNTRUSTED_EXPR.captures_iter(text) {
        if let Some(expr) = caps.get(1).map(|m| m.as_str()) {
            findings.push(WorkflowFinding {
                rule_id: "GHA004".to_string(),
                severity: LintSeverity::High,
                line: line_no,
                message: format!(
                    "Untrusted `${{{{ {expr} }}}}` interpolation in `run:` risks script injection."
                ),
                snippet: snippet.to_string(),
            });
        }
    }
}

fn is_unpinned_remote_action(action_ref: &str) -> bool {
    if action_ref.starts_with("./") || action_ref.starts_with("docker://") {
        return false;
    }
    let Some((_, version)) = action_ref.rsplit_once('@') else {
        return true;
    };
    !(version.len() == 40 && version.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_high_signal_workflow_vulnerabilities() {
        let workflow = r#"
name: CI
on:
  pull_request_target:
permissions: write-all
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          ref: ${{ github.event.pull_request.head.sha }}
      - uses: actions/setup-node@1111111111111111111111111111111111111111
      - uses: ./local-action
      - run: echo "${{ github.event.issue.title }}"
      - run: |
          echo "${{ github.event.comment.body }}"
"#;
        let findings = lint_github_workflow(workflow);
        let rules: Vec<&str> = findings.iter().map(|f| f.rule_id.as_str()).collect();
        assert!(rules.contains(&"GHA001"), "expected GHA001 in {rules:?}");
        assert!(rules.contains(&"GHA002"), "expected GHA002 in {rules:?}");
        assert!(rules.contains(&"GHA003"), "expected GHA003 in {rules:?}");
        assert_eq!(rules.iter().filter(|&&r| r == "GHA004").count(), 2);
        // SHA-pinned and local actions must not trigger GHA002.
        assert_eq!(rules.iter().filter(|&&r| r == "GHA002").count(), 1);
    }

    #[test]
    fn clean_pinned_workflow_has_zero_findings() {
        let workflow = r#"
name: CI
on: [push]
permissions:
  contents: read
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
      - run: cargo test
"#;
        assert!(lint_github_workflow(workflow).is_empty());
    }

    #[test]
    fn gha001_detects_inline_trigger_and_avoids_cross_job_false_positive() {
        let inline_trigger = r#"
name: PR Target Inline
on: [push, pull_request_target]
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        with:
          ref: ${{ github.event.pull_request.head.sha }}
"#;
        let findings = lint_github_workflow(inline_trigger);
        assert!(
            findings.iter().any(|f| f.rule_id == "GHA001"),
            "expected GHA001 for inline pull_request_target trigger, got {findings:?}"
        );

        let cross_job_safe = r#"
name: PR Target Safe
on:
  pull_request_target:
permissions:
  contents: read
jobs:
  checkout_base:
    runs-on: ubuntu-latest
    steps:
      - name: Checkout base
        uses: actions/checkout@aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  other_job:
    runs-on: ubuntu-latest
    with:
      ref: ${{ github.event.pull_request.head.sha }}
"#;
        let safe_findings = lint_github_workflow(cross_job_safe);
        assert!(
            safe_findings.iter().all(|f| f.rule_id != "GHA001"),
            "must not leak checkout step state into subsequent job: {safe_findings:?}"
        );

        let next_step_other_action = r#"
name: PR Target Separate Step
on:
  pull_request_target:
permissions:
  contents: read
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - name: Checkout base
        uses: actions/checkout@aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
      - name: Other action
        uses: actions/setup-node@aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
        with:
          ref: ${{ github.event.pull_request.head.sha }}
"#;
        let step_findings = lint_github_workflow(next_step_other_action);
        assert!(
            step_findings.iter().all(|f| f.rule_id != "GHA001"),
            "must not fire GHA001 on a non-checkout step: {step_findings:?}"
        );
    }
}

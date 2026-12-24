// SPDX-License-Identifier: AGPL-3.0-only
//! Hybrid deterministic static security rules for local files and git diffs.
//!
//! Inspired by `alibaba/open-code-review` (Apache-2.0 License) delegation mode:
//! emits line-pinned JSON findings enriched with CWE, MITRE ATT&CK technique IDs,
//! and concrete defensive remediation steps.
//!
//! Strictly passive, read-only, zero-exploitation.

use regex::Regex;
use serde::{Deserialize, Serialize};

/// Severity classification for static security findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleSeverity {
    /// Immediate risk (e.g. exposed private key, command injection).
    Critical,
    /// High-impact vulnerability or secret exposure.
    High,
    /// Moderate risk requiring review.
    Medium,
    /// Low-severity hardening finding.
    Low,
    /// Informational note.
    Info,
}

/// High-level vulnerability category for a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleCategory {
    /// Hardcoded credentials, tokens, or private keys.
    HardcodedSecret,
    /// Unsafe deserialization or dynamic code execution sinks.
    UnsafeDeserialization,
    /// Potential Server-Side Request Forgery (SSRF) sinks.
    SsrfSink,
    /// Potential OS command injection sinks.
    CommandInjection,
}

/// Metadata definition for a single deterministic static rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleDefinition {
    /// Stable rule ID (e.g. `SEC-SECRET-001`).
    pub id: String,
    /// Short rule name.
    pub name: String,
    /// Vulnerability category.
    pub category: RuleCategory,
    /// Default finding severity.
    pub severity: RuleSeverity,
    /// CWE identifier (e.g. `CWE-798`).
    pub cwe: String,
    /// MITRE ATT&CK technique ID (e.g. `T1552.001`).
    pub attack_id: String,
    /// Explanation of the risk.
    pub description: String,
    /// Concrete defensive remediation guidance.
    pub remediation: String,
    /// Regular expression pattern matched line-by-line.
    pub pattern: String,
}

/// Line-pinned static security finding emitted as JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    /// Rule identifier that produced this finding.
    pub rule_id: String,
    /// Human-readable rule name.
    pub rule_name: String,
    /// Vulnerability category.
    pub category: RuleCategory,
    /// Finding severity.
    pub severity: RuleSeverity,
    /// Relative or logical file path.
    pub file: String,
    /// 1-indexed line number in the target file.
    pub line: usize,
    /// Trimmed matching line snippet.
    pub snippet: String,
    /// Contextual explanation of the finding.
    pub message: String,
    /// CWE identifier.
    pub cwe: String,
    /// MITRE ATT&CK technique ID.
    pub attack_id: String,
    /// Defensive remediation guidance.
    pub remediation: String,
}

/// Summary counts by severity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeverityCounts {
    /// Number of critical findings.
    pub critical: usize,
    /// Number of high findings.
    pub high: usize,
    /// Number of medium findings.
    pub medium: usize,
    /// Number of low findings.
    pub low: usize,
    /// Number of info findings.
    pub info: usize,
}

/// Aggregated report from scanning a file, text buffer, or unified git diff.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanReport {
    /// Line-pinned findings.
    pub findings: Vec<Finding>,
    /// Number of distinct files scanned.
    pub files_scanned: usize,
    /// Number of lines inspected.
    pub lines_scanned: usize,
    /// Breakdown of finding counts by severity.
    pub by_severity: SeverityCounts,
}

impl ScanReport {
    fn from_findings(findings: Vec<Finding>, files_scanned: usize, lines_scanned: usize) -> Self {
        let mut by_severity = SeverityCounts::default();
        for f in &findings {
            match f.severity {
                RuleSeverity::Critical => by_severity.critical += 1,
                RuleSeverity::High => by_severity.high += 1,
                RuleSeverity::Medium => by_severity.medium += 1,
                RuleSeverity::Low => by_severity.low += 1,
                RuleSeverity::Info => by_severity.info += 1,
            }
        }
        Self {
            findings,
            files_scanned,
            lines_scanned,
            by_severity,
        }
    }
}

struct CompiledRule {
    def: RuleDefinition,
    regex: Regex,
}

/// Deterministic static rule engine with built-in security rules.
pub struct StaticRuleEngine {
    rules: Vec<CompiledRule>,
}

impl StaticRuleEngine {
    /// Builds the engine with the built-in static security rule set.
    #[must_use]
    pub fn builtin() -> Self {
        let defs = builtin_rules();
        let rules = defs
            .into_iter()
            .filter_map(|def| {
                let regex = Regex::new(&def.pattern).ok()?;
                Some(CompiledRule { def, regex })
            })
            .collect();
        Self { rules }
    }

    /// Returns metadata for all loaded rules.
    #[must_use]
    pub fn definitions(&self) -> Vec<&RuleDefinition> {
        self.rules.iter().map(|r| &r.def).collect()
    }

    /// Scans a full file or text buffer and emits line-pinned findings (1-indexed).
    #[must_use]
    pub fn scan_text(&self, file: &str, content: &str) -> ScanReport {
        let mut findings = Vec::new();
        let mut lines_scanned = 0usize;

        for (idx, line) in content.lines().enumerate() {
            lines_scanned += 1;
            self.scan_line(file, idx + 1, line, &mut findings);
        }

        ScanReport::from_findings(findings, 1, lines_scanned)
    }

    /// Scans only added lines in a unified git diff, pinning exact target line numbers.
    #[must_use]
    pub fn scan_unified_diff(&self, diff: &str) -> ScanReport {
        let mut findings = Vec::new();
        let mut current_file = String::new();
        let mut next_line = 0usize;
        let mut files_seen = std::collections::BTreeSet::new();
        let mut lines_scanned = 0usize;

        for raw in diff.lines() {
            if let Some(rest) = raw.strip_prefix("+++ ") {
                let path = rest.trim();
                current_file = path.strip_prefix("b/").unwrap_or(path).to_string();
                if current_file != "/dev/null" {
                    files_seen.insert(current_file.clone());
                }
                continue;
            }

            if raw.starts_with("@@ ") {
                if let Some(start) = parse_hunk_new_start(raw) {
                    next_line = start;
                }
                continue;
            }

            if raw.starts_with('+') && !raw.starts_with("+++") {
                let added = &raw[1..];
                lines_scanned += 1;
                if !current_file.is_empty() && current_file != "/dev/null" {
                    self.scan_line(&current_file, next_line, added, &mut findings);
                }
                next_line = next_line.saturating_add(1);
            } else if raw.starts_with(' ') {
                next_line = next_line.saturating_add(1);
            }
        }

        ScanReport::from_findings(findings, files_seen.len(), lines_scanned)
    }

    fn scan_line(&self, file: &str, line_no: usize, line: &str, out: &mut Vec<Finding>) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        for rule in &self.rules {
            if rule.regex.is_match(line) {
                out.push(Finding {
                    rule_id: rule.def.id.clone(),
                    rule_name: rule.def.name.clone(),
                    category: rule.def.category,
                    severity: rule.def.severity,
                    file: file.to_string(),
                    line: line_no,
                    snippet: truncate_snippet(trimmed, 160),
                    message: rule.def.description.clone(),
                    cwe: rule.def.cwe.clone(),
                    attack_id: rule.def.attack_id.clone(),
                    remediation: rule.def.remediation.clone(),
                });
            }
        }
    }
}

fn parse_hunk_new_start(header: &str) -> Option<usize> {
    let plus_pos = header.find('+')?;
    let rest = &header[plus_pos + 1..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<usize>().ok()
}

fn truncate_snippet(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars).collect();
    out.push_str("...");
    out
}

/// Returns the built-in static security rule definitions.
#[must_use]
pub fn builtin_rules() -> Vec<RuleDefinition> {
    vec![
        RuleDefinition {
            id: "SEC-SECRET-001".into(),
            name: "AWS Access Key ID".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            description: "Hardcoded AWS Access Key ID detected.".into(),
            remediation: "Revoke the key in IAM, load credentials from environment or IAM role, and purge from git history.".into(),
            pattern: r"\bAKIA[0-9A-Z]{16}\b".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-002".into(),
            name: "GitHub Personal Access Token".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            description: "Hardcoded GitHub token detected.".into(),
            remediation: "Revoke the token immediately and inject secrets via environment variables or a secret manager.".into(),
            pattern: r"\b(ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-003".into(),
            name: "PEM Private Key Material".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-321".into(),
            attack_id: "T1552.004".into(),
            description: "Private key PEM header detected in source code.".into(),
            remediation: "Remove the private key from source control, rotate it, and store it in a KMS or secret store.".into(),
            pattern: r"-----BEGIN (RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----".into(),
        },
        RuleDefinition {
            id: "SEC-DESER-001".into(),
            name: "Unsafe Python Pickle Deserialization".into(),
            category: RuleCategory::UnsafeDeserialization,
            severity: RuleSeverity::High,
            cwe: "CWE-502".into(),
            attack_id: "T1059".into(),
            description: "Python `pickle.loads` / `pickle.load` can execute arbitrary code on untrusted input.".into(),
            remediation: "Replace pickle with JSON, MessagePack, or another data-only serialization format.".into(),
            pattern: r"\bpickle\.loads?\s*\(".into(),
        },
        RuleDefinition {
            id: "SEC-DESER-002".into(),
            name: "Unsafe YAML Load".into(),
            category: RuleCategory::UnsafeDeserialization,
            severity: RuleSeverity::High,
            cwe: "CWE-502".into(),
            attack_id: "T1059".into(),
            description: "`yaml.load()` without `SafeLoader` allows arbitrary object instantiation.".into(),
            remediation: "Use `yaml.safe_load()` or explicitly pass `Loader=yaml.SafeLoader`.".into(),
            pattern: r"\byaml\.load\s*\([^)]*\)".into(),
        },
        RuleDefinition {
            id: "SEC-SSRF-001".into(),
            name: "Dynamic Request URL (Potential SSRF)".into(),
            category: RuleCategory::SsrfSink,
            severity: RuleSeverity::High,
            cwe: "CWE-918".into(),
            attack_id: "T1190".into(),
            description: "HTTP request appears to use user-controlled input directly as a URL.".into(),
            remediation: "Validate scheme/host against an allowlist and block private/loopback/metadata IP ranges.".into(),
            pattern: r"(requests\.get|fetch|http\.Get)\s*\(\s*(req\.query|req\.body|r\.URL|user_url)".into(),
        },
        RuleDefinition {
            id: "SEC-CMDI-001".into(),
            name: "Subprocess Shell Invocation".into(),
            category: RuleCategory::CommandInjection,
            severity: RuleSeverity::High,
            cwe: "CWE-78".into(),
            attack_id: "T1059".into(),
            description: "Invoking subprocesses with `shell=True` risks command injection when arguments are untrusted.".into(),
            remediation: "Pass command arguments as a list/array with `shell=False` and avoid string interpolation.".into(),
            pattern: r"subprocess\.(run|Popen|call)\s*\(.*shell\s*=\s*True".into(),
        },
        RuleDefinition {
            id: "SEC-CMDI-002".into(),
            name: "OS System Command Execution".into(),
            category: RuleCategory::CommandInjection,
            severity: RuleSeverity::High,
            cwe: "CWE-78".into(),
            attack_id: "T1059".into(),
            description: "`os.system()` executes a string through the system shell.".into(),
            remediation: "Use structured subprocess APIs without a shell interpreter.".into(),
            pattern: r"\bos\.system\s*\(".into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_hardcoded_secrets_with_line_numbers() {
        let engine = StaticRuleEngine::builtin();
        let src = "let ok = 1;\nlet key = \"AKIAIOSFODNN7EXAMPLE\";\n";
        let report = engine.scan_text("src/config.rs", src);
        assert_eq!(report.findings.len(), 1);
        let f = &report.findings[0];
        assert_eq!(f.rule_id, "SEC-SECRET-001");
        assert_eq!(f.category, RuleCategory::HardcodedSecret);
        assert_eq!(f.severity, RuleSeverity::Critical);
        assert_eq!(f.line, 2);
        assert_eq!(f.cwe, "CWE-798");
        assert_eq!(f.attack_id, "T1552.001");
    }

    #[test]
    fn detects_deserialization_ssrf_and_cmdi() {
        let engine = StaticRuleEngine::builtin();
        let src = "\
data = pickle.loads(raw)
cfg = yaml.load(body)
requests.get(req.query.url)
subprocess.run(cmd, shell=True)
";
        let report = engine.scan_text("app.py", src);
        let ids: Vec<&str> = report.findings.iter().map(|f| f.rule_id.as_str()).collect();
        assert!(ids.contains(&"SEC-DESER-001"));
        assert!(ids.contains(&"SEC-DESER-002"));
        assert!(ids.contains(&"SEC-SSRF-001"));
        assert!(ids.contains(&"SEC-CMDI-001"));
        assert_eq!(report.by_severity.high, 4);
    }

    #[test]
    fn pins_exact_lines_in_unified_diff() {
        let engine = StaticRuleEngine::builtin();
        let diff = "\
diff --git a/app.py b/app.py
--- a/app.py
+++ b/app.py
@@ -10,2 +20,3 @@
 safe_line = True
+os.system(user_cmd)
 another_safe = False
";
        let report = engine.scan_unified_diff(diff);
        assert_eq!(report.files_scanned, 1);
        assert_eq!(report.lines_scanned, 1);
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].file, "app.py");
        assert_eq!(report.findings[0].line, 21);
        assert_eq!(report.findings[0].rule_id, "SEC-CMDI-002");
    }

    #[test]
    fn clean_code_emits_no_findings() {
        let engine = StaticRuleEngine::builtin();
        let report = engine.scan_text("src/main.rs", "fn main() { println!(\"hello\"); }\n");
        assert!(report.findings.is_empty());
        assert_eq!(report.lines_scanned, 1);
    }

    #[test]
    fn findings_serialize_to_json() {
        let engine = StaticRuleEngine::builtin();
        let report = engine.scan_text("k.pem", "-----BEGIN RSA PRIVATE KEY-----\n");
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("SEC-SECRET-003"));
        assert!(json.contains("CWE-321"));
    }
}

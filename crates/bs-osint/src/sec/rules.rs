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
    /// Potential injection sinks (SQLi, XSS, template injection).
    Injection,
    /// Potential broken access control / IDOR patterns.
    IdorAccessControl,
    /// Authentication, session, or token validation weaknesses.
    AuthWeakness,
    /// Cryptographic or TLS configuration misuse.
    CryptoMisuse,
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
    /// Optional OWASP Top 10 category (e.g. `A01:2021`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owasp_category: Option<String>,
    /// Explanation of the risk.
    pub description: String,
    /// Concrete defensive remediation guidance.
    pub remediation: String,
    /// Optional OWASP Cheat Sheet remediation link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation_url: Option<String>,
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
    /// Optional OWASP Top 10 category (e.g. `A01:2021`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owasp_category: Option<String>,
    /// Defensive remediation guidance.
    pub remediation: String,
    /// Optional OWASP Cheat Sheet remediation link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation_url: Option<String>,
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
                    owasp_category: rule.def.owasp_category.clone(),
                    remediation: rule.def.remediation.clone(),
                    remediation_url: rule.def.remediation_url.clone(),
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
    const OWASP_SECRETS: &str =
        "https://cheatsheetseries.owasp.org/cheatsheets/Secrets_Management_Cheat_Sheet.html";
    const OWASP_DESER: &str =
        "https://cheatsheetseries.owasp.org/cheatsheets/Deserialization_Cheat_Sheet.html";
    const OWASP_SSRF: &str = "https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html";
    const OWASP_CMDI: &str = "https://cheatsheetseries.owasp.org/cheatsheets/OS_Command_Injection_Defense_Cheat_Sheet.html";
    const OWASP_SQLI: &str =
        "https://cheatsheetseries.owasp.org/cheatsheets/SQL_Injection_Prevention_Cheat_Sheet.html";
    const OWASP_XSS: &str = "https://cheatsheetseries.owasp.org/cheatsheets/Cross_Site_Scripting_Prevention_Cheat_Sheet.html";
    const OWASP_IDOR: &str = "https://cheatsheetseries.owasp.org/cheatsheets/Insecure_Direct_Object_Reference_Prevention_Cheat_Sheet.html";
    const OWASP_JWT: &str =
        "https://cheatsheetseries.owasp.org/cheatsheets/JSON_Web_Token_for_Java_Cheat_Sheet.html";
    const OWASP_REST: &str =
        "https://cheatsheetseries.owasp.org/cheatsheets/REST_Security_Cheat_Sheet.html";
    const OWASP_TLS: &str =
        "https://cheatsheetseries.owasp.org/cheatsheets/Transport_Layer_Security_Cheat_Sheet.html";

    vec![
        RuleDefinition {
            id: "SEC-SECRET-001".into(),
            name: "AWS Access Key ID".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            owasp_category: Some("A07:2021".into()),
            description: "Hardcoded AWS Access Key ID detected.".into(),
            remediation: "Revoke the key in IAM, load credentials from environment or IAM role, and purge from git history.".into(),
            remediation_url: Some(OWASP_SECRETS.into()),
            pattern: r"\bAKIA[0-9A-Z]{16}\b".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-002".into(),
            name: "GitHub Personal Access Token".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            owasp_category: Some("A07:2021".into()),
            description: "Hardcoded GitHub token detected.".into(),
            remediation: "Revoke the token immediately and inject secrets via environment variables or a secret manager.".into(),
            remediation_url: Some(OWASP_SECRETS.into()),
            pattern: r"\b(?:ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-003".into(),
            name: "PEM Private Key Material".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-321".into(),
            attack_id: "T1552.004".into(),
            owasp_category: Some("A02:2021".into()),
            description: "Private key PEM header detected in source code.".into(),
            remediation: "Remove the private key from source control, rotate it, and store it in a KMS or secret store.".into(),
            remediation_url: Some(OWASP_SECRETS.into()),
            pattern: r"-----BEGIN (?:RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-004".into(),
            name: "Slack API Token".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            owasp_category: Some("A07:2021".into()),
            description: "Hardcoded Slack bot, user, or app token detected.".into(),
            remediation: "Revoke the token in the Slack API dashboard and load it from a secret manager.".into(),
            remediation_url: Some(OWASP_SECRETS.into()),
            pattern: r"\bxox[baprs]-[0-9A-Za-z-]{10,48}\b".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-005".into(),
            name: "Stripe Secret or Restricted Key".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            owasp_category: Some("A07:2021".into()),
            description: "Hardcoded Stripe secret or restricted API key detected.".into(),
            remediation: "Roll the key in the Stripe dashboard and inject it at runtime via environment variables.".into(),
            remediation_url: Some(OWASP_SECRETS.into()),
            pattern: r"\b[sr]k_(?:live|test)_[0-9A-Za-z]{20,64}\b".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-006".into(),
            name: "Google API Key".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::High,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            owasp_category: Some("A07:2021".into()),
            description: "Hardcoded Google Cloud/API key detected.".into(),
            remediation: "Rotate the API key, restrict it by referrer/API, and store it outside source control.".into(),
            remediation_url: Some(OWASP_SECRETS.into()),
            pattern: r"\bAIza[0-9A-Za-z_-]{35}\b".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-007".into(),
            name: "LLM Provider API Key".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            owasp_category: Some("A07:2021".into()),
            description: "Hardcoded OpenAI/Anthropic-style API key detected.".into(),
            remediation: "Revoke the key in your provider console and load it from environment or secret storage.".into(),
            remediation_url: Some(OWASP_SECRETS.into()),
            pattern: r"\bsk-(?:proj-|ant-api[0-9]{2}-)?[0-9A-Za-z_-]{20,80}\b".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-008".into(),
            name: "AWS Secret Access Key Assignment".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            owasp_category: Some("A07:2021".into()),
            description: "Hardcoded AWS secret access key literal detected.".into(),
            remediation: "Rotate the IAM secret key and switch to short-lived IAM role credentials.".into(),
            remediation_url: Some(OWASP_SECRETS.into()),
            pattern: r#"(?i)\baws_secret_access_key\s*[:=]\s*['"][A-Za-z0-9/+=]{40}['"]"#.into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-009".into(),
            name: "Hardcoded JWT Token".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::High,
            cwe: "CWE-798".into(),
            attack_id: "T1528".into(),
            owasp_category: Some("A07:2021".into()),
            description: "Embedded JSON Web Token literal detected in source code.".into(),
            remediation: "Remove static JWTs from code and issue short-lived tokens dynamically at runtime.".into(),
            remediation_url: Some(OWASP_JWT.into()),
            pattern: r"\beyJ[A-Za-z0-9_-]{10,128}\.eyJ[A-Za-z0-9_-]{10,512}\.[A-Za-z0-9_-]{10,128}\b".into(),
        },
        RuleDefinition {
            id: "SEC-SECRET-010".into(),
            name: "SendGrid API Key".into(),
            category: RuleCategory::HardcodedSecret,
            severity: RuleSeverity::Critical,
            cwe: "CWE-798".into(),
            attack_id: "T1552.001".into(),
            owasp_category: Some("A07:2021".into()),
            description: "Hardcoded SendGrid API key detected.".into(),
            remediation: "Revoke the key in SendGrid and inject credentials via environment variables.".into(),
            remediation_url: Some(OWASP_SECRETS.into()),
            pattern: r"\bSG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}\b".into(),
        },
        RuleDefinition {
            id: "SEC-DESER-001".into(),
            name: "Unsafe Python Pickle Deserialization".into(),
            category: RuleCategory::UnsafeDeserialization,
            severity: RuleSeverity::High,
            cwe: "CWE-502".into(),
            attack_id: "T1059".into(),
            owasp_category: Some("A08:2021".into()),
            description: "Python `pickle.loads` / `pickle.load` can execute arbitrary code on untrusted input.".into(),
            remediation: "Replace pickle with JSON, MessagePack, or another data-only serialization format.".into(),
            remediation_url: Some(OWASP_DESER.into()),
            pattern: r"\bpickle\.loads?\s*\(".into(),
        },
        RuleDefinition {
            id: "SEC-DESER-002".into(),
            name: "Unsafe YAML Load".into(),
            category: RuleCategory::UnsafeDeserialization,
            severity: RuleSeverity::High,
            cwe: "CWE-502".into(),
            attack_id: "T1059".into(),
            owasp_category: Some("A08:2021".into()),
            description: "`yaml.load()` without `SafeLoader` allows arbitrary object instantiation.".into(),
            remediation: "Use `yaml.safe_load()` or explicitly pass `Loader=yaml.SafeLoader`.".into(),
            remediation_url: Some(OWASP_DESER.into()),
            pattern: r"\byaml\.load\s*\([^)]*\)".into(),
        },
        RuleDefinition {
            id: "SEC-SSRF-001".into(),
            name: "Dynamic Request URL (Potential SSRF)".into(),
            category: RuleCategory::SsrfSink,
            severity: RuleSeverity::High,
            cwe: "CWE-918".into(),
            attack_id: "T1190".into(),
            owasp_category: Some("A10:2021".into()),
            description: "HTTP request appears to use user-controlled input directly as a URL.".into(),
            remediation: "Validate scheme/host against an allowlist and block private/loopback/metadata IP ranges.".into(),
            remediation_url: Some(OWASP_SSRF.into()),
            pattern: r"(?:requests\.get|fetch|http\.Get)\s*\(\s*(?:req\.query|req\.body|r\.URL|user_url)".into(),
        },
        RuleDefinition {
            id: "SEC-SSRF-002".into(),
            name: "Interpolated HTTP Client URL (Potential SSRF)".into(),
            category: RuleCategory::SsrfSink,
            severity: RuleSeverity::Medium,
            cwe: "CWE-918".into(),
            attack_id: "T1190".into(),
            owasp_category: Some("A10:2021".into()),
            description: "HTTP client call constructs a URL via string interpolation.".into(),
            remediation: "Parse and validate URL origin/host against an explicit allowlist before issuing requests.".into(),
            remediation_url: Some(OWASP_SSRF.into()),
            pattern: r"(?i)(?:reqwest::get|axios\.get|httpx\.get)\s*\(\s*(?:format!|`[^`]{0,120}\$\{)".into(),
        },
        RuleDefinition {
            id: "SEC-CMDI-001".into(),
            name: "Subprocess Shell Invocation".into(),
            category: RuleCategory::CommandInjection,
            severity: RuleSeverity::High,
            cwe: "CWE-78".into(),
            attack_id: "T1059".into(),
            owasp_category: Some("A03:2021".into()),
            description: "Invoking subprocesses with `shell=True` risks command injection when arguments are untrusted.".into(),
            remediation: "Pass command arguments as a list/array with `shell=False` and avoid string interpolation.".into(),
            remediation_url: Some(OWASP_CMDI.into()),
            pattern: r"subprocess\.(?:run|Popen|call)\s*\([^)]{0,200}shell\s*=\s*True".into(),
        },
        RuleDefinition {
            id: "SEC-CMDI-002".into(),
            name: "OS System Command Execution".into(),
            category: RuleCategory::CommandInjection,
            severity: RuleSeverity::High,
            cwe: "CWE-78".into(),
            attack_id: "T1059".into(),
            owasp_category: Some("A03:2021".into()),
            description: "`os.system()` executes a string through the system shell.".into(),
            remediation: "Use structured subprocess APIs without a shell interpreter.".into(),
            remediation_url: Some(OWASP_CMDI.into()),
            pattern: r"\bos\.system\s*\(".into(),
        },
        RuleDefinition {
            id: "SEC-INJ-001".into(),
            name: "Interpolated SQL Query".into(),
            category: RuleCategory::Injection,
            severity: RuleSeverity::High,
            cwe: "CWE-89".into(),
            attack_id: "T1190".into(),
            owasp_category: Some("A03:2021".into()),
            description: "SQL query string appears to be built with formatting or concatenation.".into(),
            remediation: "Use parameterized queries / prepared statements instead of interpolating variables into SQL.".into(),
            remediation_url: Some(OWASP_SQLI.into()),
            pattern: r#"(?i)\b(?:SELECT|INSERT|UPDATE|DELETE)\b[^;]{0,80}(?:format!\s*\(|\+\s*req\.|\$\{)"#.into(),
        },
        RuleDefinition {
            id: "SEC-INJ-002".into(),
            name: "Unsafe HTML Sink (Potential XSS)".into(),
            category: RuleCategory::Injection,
            severity: RuleSeverity::Medium,
            cwe: "CWE-79".into(),
            attack_id: "T1189".into(),
            owasp_category: Some("A03:2021".into()),
            description: "Direct HTML injection sink detected; untrusted data can cause XSS.".into(),
            remediation: "Use safe text rendering APIs or sanitize HTML with a strict allowlist sanitizer.".into(),
            remediation_url: Some(OWASP_XSS.into()),
            pattern: r"\b(?:dangerouslySetInnerHTML|innerHTML\s*=|document\.write\s*\()".into(),
        },
        RuleDefinition {
            id: "SEC-IDOR-001".into(),
            name: "Direct Object Lookup from Request Parameter".into(),
            category: RuleCategory::IdorAccessControl,
            severity: RuleSeverity::Medium,
            cwe: "CWE-639".into(),
            attack_id: "T1078".into(),
            owasp_category: Some("A01:2021".into()),
            description: "Object lookup directly uses request parameters; verify authorization/ownership checks.".into(),
            remediation: "Enforce server-side ownership and role checks scoped to the authenticated principal.".into(),
            remediation_url: Some(OWASP_IDOR.into()),
            pattern: r"(?i)\b(?:findById|find_by_id|get_object_or_404|objects\.get)\s*\(\s*(?:req\.(?:params|query|body)|request\.(?:GET|POST|args))".into(),
        },
        RuleDefinition {
            id: "SEC-AUTH-001".into(),
            name: "JWT Signature or Expiration Verification Disabled".into(),
            category: RuleCategory::AuthWeakness,
            severity: RuleSeverity::High,
            cwe: "CWE-347".into(),
            attack_id: "T1550".into(),
            owasp_category: Some("A07:2021".into()),
            description: "JWT verification or expiration enforcement appears disabled.".into(),
            remediation: "Always verify JWT signatures against an explicit algorithm allowlist and enforce expiration.".into(),
            remediation_url: Some(OWASP_JWT.into()),
            pattern: r#"(?i)(?:verify_signature["']?\s*[:=]\s*false|algorithms\s*[:=]\s*\[[^\]]{0,40}["']none["']|ignoreExpiration\s*:\s*true)"#.into(),
        },
        RuleDefinition {
            id: "SEC-AUTH-002".into(),
            name: "Wildcard CORS Allow-Origin".into(),
            category: RuleCategory::AuthWeakness,
            severity: RuleSeverity::Low,
            cwe: "CWE-942".into(),
            attack_id: "T1190".into(),
            owasp_category: Some("A05:2021".into()),
            description: "Permissive `Access-Control-Allow-Origin: *` header detected.".into(),
            remediation: "Restrict CORS origins to an explicit allowlist, especially for authenticated endpoints.".into(),
            remediation_url: Some(OWASP_REST.into()),
            pattern: r#"(?i)access-control-allow-origin['"]?\s*[:=]\s*['"]\*['"]"#.into(),
        },
        RuleDefinition {
            id: "SEC-CRYPTO-001".into(),
            name: "TLS Certificate Verification Disabled".into(),
            category: RuleCategory::CryptoMisuse,
            severity: RuleSeverity::High,
            cwe: "CWE-295".into(),
            attack_id: "T1557".into(),
            owasp_category: Some("A02:2021".into()),
            description: "TLS certificate validation appears disabled, enabling MITM attacks.".into(),
            remediation: "Keep TLS certificate verification enabled and configure a trusted CA bundle instead.".into(),
            remediation_url: Some(OWASP_TLS.into()),
            pattern: r"(?i)(?:danger_accept_invalid_certs\s*\(\s*true\s*\)|rejectUnauthorized\s*:\s*false|verify\s*=\s*False)".into(),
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
        assert!(json.contains("cheatsheetseries.owasp.org"));
    }

    #[test]
    fn detects_extended_gitleaks_secrets_and_ignores_safe_strings() {
        let engine = StaticRuleEngine::builtin();
        // Constructed via concat! so static secret scanners do not flag test fixtures.
        let risky = concat!(
            "slack = \"xo",
            "xb-1234567890-abcdef1234567890\"\n",
            "stripe = \"sk_",
            "live_51ExampleKeyABCDEF1234567890\"\n",
            "google = \"AI",
            "zaSyA1234567890abcdef1234567890_-abcd\"\n",
            "openai = \"sk-",
            "proj-1234567890abcdef1234567890\"\n",
            "sendgrid = \"S",
            "G.abcdefghijklmnopqrstuv.1234567890123456789012345678901234567890123\"\n",
        );
        let report = engine.scan_text(".env.example", risky);
        let ids: Vec<&str> = report.findings.iter().map(|f| f.rule_id.as_str()).collect();
        assert!(ids.contains(&"SEC-SECRET-004"));
        assert!(ids.contains(&"SEC-SECRET-005"));
        assert!(ids.contains(&"SEC-SECRET-006"));
        assert!(ids.contains(&"SEC-SECRET-007"));
        assert!(ids.contains(&"SEC-SECRET-010"));

        let safe = "\
slack = \"xoxb-short\"
stripe = \"pk_live_not_a_secret_key\"
google = \"AIza_too_short\"
openai = \"sk-short\"
sendgrid = \"SG.invalid\"
";
        let safe_report = engine.scan_text("safe.txt", safe);
        assert!(safe_report.findings.is_empty());
    }

    #[test]
    fn detects_owasp_idor_auth_and_crypto_rules() {
        let engine = StaticRuleEngine::builtin();
        let src = "\
const q = \"SELECT * FROM users WHERE id=\" + req.query.id;
el.innerHTML = userInput;
const item = await Model.findById(req.params.id);
jwt.verify(token, key, { algorithms: [\"none\"] });
client.danger_accept_invalid_certs(true);
";
        let report = engine.scan_text("server.ts", src);
        let ids: Vec<&str> = report.findings.iter().map(|f| f.rule_id.as_str()).collect();
        assert!(ids.contains(&"SEC-INJ-001"));
        assert!(ids.contains(&"SEC-INJ-002"));
        assert!(ids.contains(&"SEC-IDOR-001"));
        assert!(ids.contains(&"SEC-AUTH-001"));
        assert!(ids.contains(&"SEC-CRYPTO-001"));
    }
}

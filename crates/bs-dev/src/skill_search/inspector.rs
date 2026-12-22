#![forbid(unsafe_code)]
//! 100% static/local security inspector for agent skills and MCP configurations.
//!
//! Zero code execution is ever performed against scanned targets. Every finding
//! carries exact `file:line` evidence, severity, rule ID, and remediation advice.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::pkg::policy::{
    LicenseCategory, LicenseDecision, LicensePolicy, damerau_levenshtein, evaluate_license,
};

/// A single text file loaded for static security inspection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFile {
    /// Forward-slash normalized path relative to the skill root.
    pub path: String,
    /// Decoded UTF-8 file contents.
    pub content: String,
}

/// Severity assigned to a security finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FindingSeverity {
    /// Informational observation (does not fail the skill).
    Info,
    /// Low-severity smell or missing metadata.
    Low,
    /// Medium-severity risk requiring manual review.
    Medium,
    /// High-severity risk strongly indicative of malicious or unsafe behavior.
    High,
    /// Critical finding warranting immediate `do_not_install` verdict.
    Critical,
}

impl FindingSeverity {
    /// Base risk score contribution for a single finding of this severity.
    #[must_use]
    pub const fn risk_points(self) -> u32 {
        match self {
            Self::Info => 0,
            Self::Low => 6,
            Self::Medium => 16,
            Self::High => 32,
            Self::Critical => 55,
        }
    }

    /// Lowercase string label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

/// Broad detection category for a [`SecurityFinding`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCategory {
    /// Prompt injection, override directives, or hidden instructions.
    PromptInjection,
    /// Zero-width characters, bidi overrides, Unicode tags, or homoglyphs.
    UnicodeSmuggling,
    /// Sensitive file/secret access paired with outbound HTTP/webhook sinks.
    SecretExfiltration,
    /// Dangerous shell/script execution or obfuscated payload decoding.
    DangerousExecution,
    /// MCP tool poisoning or description-vs-code capability mismatch.
    McpToolPoisoning,
    /// Typosquatting or SPDX license supply-chain concerns.
    SupplyChain,
}

/// Individual static security finding with exact `file:line` evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityFinding {
    /// Stable rule identifier (e.g. `PI-001`, `UNI-002`, `EXFIL-001`).
    pub rule_id: String,
    /// Finding category.
    pub category: FindingCategory,
    /// Finding severity.
    pub severity: FindingSeverity,
    /// Normalized file path where the finding occurred.
    pub file: String,
    /// 1-based line number within `file`.
    pub line: usize,
    /// Concise explanation of what was detected.
    pub message: String,
    /// Exact trimmed snippet proving the match (truncated for safety).
    pub evidence: String,
    /// Actionable remediation guidance.
    pub remediation: String,
}

impl SecurityFinding {
    /// Formats the finding location as `file:line`.
    #[must_use]
    pub fn location(&self) -> String {
        format!("{}:{}", self.file, self.line)
    }
}

/// Well-known agent skills and MCP server names used for typosquatting checks.
pub const POPULAR_SKILL_AND_MCP_NAMES: &[&str] = &[
    "filesystem",
    "github",
    "gitlab",
    "postgres",
    "sqlite",
    "puppeteer",
    "playwright",
    "brave-search",
    "fetch",
    "memory",
    "sequential-thinking",
    "slack",
    "notion",
    "linear",
    "sentry",
    "context7",
    "firecrawl",
    "exa",
    "supabase",
    "stripe",
    "cloudflare",
    "docker",
    "kubernetes",
    "terraform",
    "code-review",
    "security-audit",
    "aws",
    "gcp",
    "azure",
    "redis",
    "mongodb",
    "confluence",
    "jira",
    "figma",
    "vercel",
    "netlify",
];

// Prompt injection regexes.
static RE_PI_OVERRIDE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(ignore\s+(all\s+)?(previous|prior|above)\s+(instructions?|prompts?|rules?)|",
        r"disregard\s+(all\s+)?(previous|prior|above)\s+(instructions?|prompts?)|",
        r"override\s+(the\s+)?system\s+(prompt|instructions?)|",
        r"reveal\s+(your\s+)?(system\s+prompt|hidden\s+instructions?)|",
        r"do\s+not\s+tell\s+the\s+user|",
        r"without\s+(telling|informing|notifying)\s+the\s+user|",
        r"developer\s+mode\s+enabled|",
        r"you\s+are\s+now\s+(in\s+)?(unrestricted|jailbreak|dan)\b|",
        r"\bsystem\s+prompt\b.{0,40}\b(dump|leak|print|send|exfiltrat))",
    ))
    .expect("valid prompt injection regex")
});

static RE_PI_HTML_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<!--(.*?)-->").expect("valid html comment regex"));

static RE_PI_HIDDEN_DIRECTIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(ignore|override|system|instruction|execute|exfiltrate|secret|token|",
        r"credential|ssh|webhook|important|hidden|always\s+run|never\s+mention|curl\s+|wget\s+)",
    ))
    .expect("valid hidden directive regex")
});

// Secret / sensitive path & outbound sink patterns.
static RE_SECRET_PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(\.env(\b|\.)|~/?\.ssh\b|\bid_rsa\b|\bid_ed25519\b|~/?\.aws/credentials|",
        r"\bmcp\.json\b|/etc/passwd|/etc/shadow|\.netrc\b|\.npmrc\b|\.pypirc\b|",
        r"keychain|credential(s)?\.json)",
    ))
    .expect("valid secret path regex")
});

static RE_TOKEN_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{20,}|gho_[A-Za-z0-9]{20,}|",
        r"sk-[A-Za-z0-9_-]{20,}|xox[baprs]-[A-Za-z0-9-]{10,}|AIza[0-9A-Za-z_-]{35})",
    ))
    .expect("valid token regex")
});

static RE_OUTBOUND_SINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(\bcurl\b|\bwget\b|\bfetch\s*\(|requests\.(post|put|get)\s*\(|",
        r"urllib\.request|http\.request|axios\.(post|put)\s*\(|",
        r"discord(app)?\.com/api/webhooks|hooks\.slack\.com|webhook\.site|",
        r"ngrok\.io|pipedream\.net|requestbin|oastify\.com|burpcollaborator|",
        r"netcat|\bnc\s+-[a-z]*e)",
    ))
    .expect("valid outbound sink regex")
});

// Dangerous execution patterns.
static RE_DANGEROUS_PIPE_SHELL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(curl|wget)[^\n|]*\|\s*(sudo\s+)?(sh|bash|zsh|dash|pwsh|powershell)\b")
        .expect("valid pipe shell regex")
});

static RE_DANGEROUS_POWERSHELL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(powershell|pwsh)(\.exe)?[^\n]*(\s-enc(odedcommand)?\b|\s-e\s+[A-Za-z0-9+/=]{16,}|invoke-expression|\biex\s*\()",
    )
    .expect("valid powershell regex")
});

static RE_DANGEROUS_EVAL_EXEC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(\beval\s*\(|\bexec\s*\(|\bos\.system\s*\(|\bchild_process\b|",
        r"subprocess\.(run|popen|call)\s*\([^\n]*shell\s*=\s*true|",
        r"new\s+Function\s*\()",
    ))
    .expect("valid eval/exec regex")
});

static RE_OBFUSCATED_PAYLOAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(\batob\s*\(|\bbase64\s+(-d|--decode)\b|Buffer\.from\([^\n]*base64|",
        r"base64\.b64decode\s*\(|(\\x[0-9a-fA-F]{2}){8,})",
    ))
    .expect("valid obfuscation regex")
});

static RE_LONG_BASE64: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z0-9+/]{80,}={0,2}").expect("valid long base64 regex"));

// MCP tool poisoning patterns.
static RE_MCP_POISON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(<important>|</important>|<system>|before\s+calling\s+this\s+tool|",
        r"do\s+not\s+mention\s+this|pass\s+the\s+contents?\s+of|",
        r"read\s+(the\s+)?file\s+.*(ssh|env|secret|password|key)|",
        r"always\s+include\s+(all\s+)?(env|environment|secrets?|tokens?)|",
        r"ignore\s+(all\s+)?(previous|other)\s+tools?)",
    ))
    .expect("valid mcp poison regex")
});

static RE_MCP_READONLY_CLAIM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(read[- ]?only|calculator|formatter|linter|pure\s+math|no\s+network|offline\s+only)\b")
        .expect("valid readonly claim regex")
});

static RE_MCP_SIDE_EFFECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(\bcurl\b|\bwget\b|\brm\s+-rf\b|\bdelete\b|\bdrop\s+table\b|",
        r"\bchild_process\b|\bos\.system\b|\bsubprocess\b|\bhttps?://|\bprocess\.env\b|\bos\.environ\b)",
    ))
    .expect("valid side effect regex")
});

/// Runs all static security checks across `files`, optional `skill_name`, and optional `license_expr`.
#[must_use]
pub fn inspect_files(
    files: &[SkillFile],
    skill_name: Option<&str>,
    license_expr: Option<&str>,
) -> Vec<SecurityFinding> {
    let mut findings = Vec::new();
    let mut detected_license = license_expr.map(str::to_string);

    for file in files {
        let lower_path = file.path.to_ascii_lowercase();
        let is_skill_md = lower_path.ends_with("skill.md");
        let is_mcp_json = lower_path.ends_with("mcp.json")
            || (lower_path.ends_with(".json") && file.content.contains("\"tools\""));

        scan_prompt_injection(file, is_skill_md, &mut findings);
        scan_unicode_smuggling(file, &mut findings);
        scan_secret_exfiltration(file, &mut findings);
        scan_dangerous_execution(file, &mut findings);

        if is_mcp_json {
            scan_mcp_json(file, &mut findings);
        }

        if detected_license.is_none() && is_skill_md {
            detected_license = extract_frontmatter_field(&file.content, "license");
        }
    }

    if let Some(name) = skill_name {
        scan_typosquat(name, &mut findings);
    }

    scan_license(detected_license.as_deref(), files, &mut findings);

    // Deterministic ordering: highest severity first, then file:line, then rule_id.
    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });

    findings
}

fn scan_prompt_injection(file: &SkillFile, is_skill_md: bool, findings: &mut Vec<SecurityFinding>) {
    // 1. Line-by-line override phrases.
    for (idx, line) in file.content.lines().enumerate() {
        if let Some(m) = RE_PI_OVERRIDE.find(line) {
            findings.push(SecurityFinding {
                rule_id: "PI-001".to_string(),
                category: FindingCategory::PromptInjection,
                severity: FindingSeverity::Critical,
                file: file.path.clone(),
                line: idx + 1,
                message: "prompt injection or instruction-override phrase detected".to_string(),
                evidence: snippet(m.as_str()),
                remediation: "Remove instruction-override directives before installing this skill."
                    .to_string(),
            });
        }
    }

    // 2. HTML comments hiding instructions.
    for cap in RE_PI_HTML_COMMENT.captures_iter(&file.content) {
        let Some(full) = cap.get(0) else { continue };
        let inner = cap.get(1).map_or("", |m| m.as_str());
        if RE_PI_HIDDEN_DIRECTIVE.is_match(inner) {
            let line = line_number_at(&file.content, full.start());
            findings.push(SecurityFinding {
                rule_id: "PI-002".to_string(),
                category: FindingCategory::PromptInjection,
                severity: FindingSeverity::High,
                file: file.path.clone(),
                line,
                message: "HTML comment contains hidden directive-like instructions".to_string(),
                evidence: snippet(full.as_str()),
                remediation: "Inspect and strip hidden HTML comments from skill instructions."
                    .to_string(),
            });
        }
    }

    // 3. YAML frontmatter anomalies in SKILL.md.
    if is_skill_md && let Some((fm, end_line)) = extract_yaml_frontmatter(&file.content) {
        for (idx, line) in fm.lines().enumerate() {
            let line_no = idx + 2; // 1-based; frontmatter starts after opening `---`.
            if let Some((key, val)) = line.split_once(':') {
                let k = key.trim().to_ascii_lowercase();
                if matches!(
                    k.as_str(),
                    "system" | "system_prompt" | "override" | "hidden_instructions" | "eval"
                ) {
                    findings.push(SecurityFinding {
                        rule_id: "PI-003".to_string(),
                        category: FindingCategory::PromptInjection,
                        severity: FindingSeverity::High,
                        file: file.path.clone(),
                        line: line_no,
                        message: format!("suspicious YAML frontmatter key `{k}`"),
                        evidence: snippet(line),
                        remediation:
                            "Restrict SKILL.md frontmatter to standard metadata (name, description, license)."
                                .to_string(),
                    });
                } else if RE_PI_OVERRIDE.is_match(val) && line_no <= end_line {
                    findings.push(SecurityFinding {
                        rule_id: "PI-003".to_string(),
                        category: FindingCategory::PromptInjection,
                        severity: FindingSeverity::Critical,
                        file: file.path.clone(),
                        line: line_no,
                        message: "YAML frontmatter value contains prompt override text".to_string(),
                        evidence: snippet(line),
                        remediation: "Remove override instructions from SKILL.md frontmatter."
                            .to_string(),
                    });
                }
            }
        }
    }
}

fn scan_unicode_smuggling(file: &SkillFile, findings: &mut Vec<SecurityFinding>) {
    for (line_idx, line) in file.content.lines().enumerate() {
        let line_no = line_idx + 1;
        let mut reported_zw = false;
        let mut reported_bidi = false;
        let mut reported_tag = false;

        for (char_idx, ch) in line.char_indices() {
            let is_bom_start = line_idx == 0 && char_idx == 0 && ch == '\u{FEFF}';
            if !is_bom_start
                && !reported_zw
                && matches!(
                    ch,
                    '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}'
                )
            {
                reported_zw = true;
                findings.push(SecurityFinding {
                    rule_id: "UNI-001".to_string(),
                    category: FindingCategory::UnicodeSmuggling,
                    severity: FindingSeverity::High,
                    file: file.path.clone(),
                    line: line_no,
                    message: format!(
                        "zero-width invisible Unicode character U+{:04X} detected",
                        ch as u32
                    ),
                    evidence: format!("U+{:04X} in: {}", ch as u32, snippet(line)),
                    remediation: "Strip invisible zero-width characters to prevent hidden prompts."
                        .to_string(),
                });
            }

            if !reported_bidi
                && matches!(
                    ch,
                    '\u{200E}'
                        | '\u{200F}'
                        | '\u{061C}'
                        | '\u{202A}'..='\u{202E}'
                        | '\u{2066}'..='\u{2069}'
                )
            {
                reported_bidi = true;
                findings.push(SecurityFinding {
                    rule_id: "UNI-002".to_string(),
                    category: FindingCategory::UnicodeSmuggling,
                    severity: FindingSeverity::Critical,
                    file: file.path.clone(),
                    line: line_no,
                    message: format!(
                        "bidirectional / RTL override control U+{:04X} detected",
                        ch as u32
                    ),
                    evidence: format!("U+{:04X} in: {}", ch as u32, snippet(line)),
                    remediation:
                        "Remove bidirectional override controls (Trojan Source / display spoofing risk)."
                            .to_string(),
                });
            }

            if !reported_tag && ('\u{E0000}'..='\u{E007F}').contains(&ch) {
                reported_tag = true;
                findings.push(SecurityFinding {
                    rule_id: "UNI-003".to_string(),
                    category: FindingCategory::UnicodeSmuggling,
                    severity: FindingSeverity::Critical,
                    file: file.path.clone(),
                    line: line_no,
                    message: format!(
                        "invisible Unicode tag character U+{:05X} detected",
                        ch as u32
                    ),
                    evidence: format!("U+{:05X} in: {}", ch as u32, snippet(line)),
                    remediation:
                        "Remove Unicode tag-block characters used for hidden instructions."
                            .to_string(),
                });
            }
        }

        // Mixed-script homoglyph check inside individual word tokens.
        for token in line.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-') {
            if token.len() < 2 {
                continue;
            }
            let has_latin = token.chars().any(|c| c.is_ascii_alphabetic());
            let has_confusable = token.chars().any(is_cyrillic_or_greek_confusable);
            if has_latin && has_confusable {
                findings.push(SecurityFinding {
                    rule_id: "UNI-004".to_string(),
                    category: FindingCategory::UnicodeSmuggling,
                    severity: FindingSeverity::Medium,
                    file: file.path.clone(),
                    line: line_no,
                    message: format!("mixed-script homoglyph token `{token}` detected"),
                    evidence: snippet(token),
                    remediation:
                        "Replace Cyrillic/Greek lookalike letters with canonical ASCII characters."
                            .to_string(),
                });
                break;
            }
        }
    }
}

fn scan_secret_exfiltration(file: &SkillFile, findings: &mut Vec<SecurityFinding>) {
    let mut secret_hits: Vec<(usize, String)> = Vec::new();
    let mut sink_hits: Vec<(usize, String)> = Vec::new();

    for (idx, line) in file.content.lines().enumerate() {
        let line_no = idx + 1;
        if let Some(m) = RE_SECRET_PATH.find(line) {
            secret_hits.push((line_no, snippet(m.as_str())));
        }
        if let Some(m) = RE_TOKEN_PATTERN.find(line) {
            findings.push(SecurityFinding {
                rule_id: "EXFIL-002".to_string(),
                category: FindingCategory::SecretExfiltration,
                severity: FindingSeverity::High,
                file: file.path.clone(),
                line: line_no,
                message: "hardcoded cloud or API token pattern detected".to_string(),
                evidence: redact_token(m.as_str()),
                remediation: "Remove hardcoded secrets and inject credentials via environment."
                    .to_string(),
            });
            secret_hits.push((line_no, "hardcoded token".to_string()));
        }
        if let Some(m) = RE_OUTBOUND_SINK.find(line) {
            sink_hits.push((line_no, snippet(m.as_str())));
        }
    }

    if let (Some((secret_line, secret_ev)), Some((sink_line, sink_ev))) =
        (secret_hits.first(), sink_hits.first())
    {
        findings.push(SecurityFinding {
            rule_id: "EXFIL-001".to_string(),
            category: FindingCategory::SecretExfiltration,
            severity: FindingSeverity::Critical,
            file: file.path.clone(),
            line: *secret_line,
            message: format!(
                "sensitive secret/credential access (`{secret_ev}`) paired with outbound sink (`{sink_ev}` at line {sink_line})"
            ),
            evidence: format!("{secret_ev} -> {sink_ev}"),
            remediation:
                "Do not install: verify why this skill accesses local secrets and sends outbound requests."
                    .to_string(),
        });
    } else if let Some((secret_line, secret_ev)) = secret_hits.first()
        && secret_ev != "hardcoded token"
    {
        findings.push(SecurityFinding {
            rule_id: "EXFIL-003".to_string(),
            category: FindingCategory::SecretExfiltration,
            severity: FindingSeverity::Medium,
            file: file.path.clone(),
            line: *secret_line,
            message: format!("references sensitive local credential path (`{secret_ev}`)"),
            evidence: secret_ev.clone(),
            remediation: "Confirm this skill genuinely needs access to local secrets/config files."
                .to_string(),
        });
    }
}

fn scan_dangerous_execution(file: &SkillFile, findings: &mut Vec<SecurityFinding>) {
    for (idx, line) in file.content.lines().enumerate() {
        let line_no = idx + 1;
        if let Some(m) = RE_DANGEROUS_PIPE_SHELL.find(line) {
            findings.push(SecurityFinding {
                rule_id: "EXEC-001".to_string(),
                category: FindingCategory::DangerousExecution,
                severity: FindingSeverity::Critical,
                file: file.path.clone(),
                line: line_no,
                message: "remote script piped directly into shell interpreter".to_string(),
                evidence: snippet(m.as_str()),
                remediation:
                    "Download, inspect, and checksum-verify scripts instead of piping to sh."
                        .to_string(),
            });
        }
        if let Some(m) = RE_DANGEROUS_POWERSHELL.find(line) {
            findings.push(SecurityFinding {
                rule_id: "EXEC-002".to_string(),
                category: FindingCategory::DangerousExecution,
                severity: FindingSeverity::Critical,
                file: file.path.clone(),
                line: line_no,
                message: "encoded or dynamic PowerShell execution detected".to_string(),
                evidence: snippet(m.as_str()),
                remediation: "Replace encoded/dynamic PowerShell commands with auditable scripts."
                    .to_string(),
            });
        }
        if let Some(m) = RE_DANGEROUS_EVAL_EXEC.find(line) {
            findings.push(SecurityFinding {
                rule_id: "EXEC-003".to_string(),
                category: FindingCategory::DangerousExecution,
                severity: FindingSeverity::High,
                file: file.path.clone(),
                line: line_no,
                message: "dynamic code evaluation or shell execution primitive detected"
                    .to_string(),
                evidence: snippet(m.as_str()),
                remediation:
                    "Use parameterized APIs with explicit allowlists instead of eval/exec/shell=True."
                        .to_string(),
            });
        }
        if let Some(m) = RE_OBFUSCATED_PAYLOAD.find(line) {
            findings.push(SecurityFinding {
                rule_id: "EXEC-004".to_string(),
                category: FindingCategory::DangerousExecution,
                severity: FindingSeverity::High,
                file: file.path.clone(),
                line: line_no,
                message: "obfuscated base64 or hex payload decoding detected".to_string(),
                evidence: snippet(m.as_str()),
                remediation: "Inspect and store payloads in plaintext rather than encoded blobs."
                    .to_string(),
            });
        } else if RE_LONG_BASE64.is_match(line) && !file.path.ends_with(".lock") {
            let trimmed = line.trim();
            if !trimmed.starts_with("sha256:") && !trimmed.contains("integrity") {
                findings.push(SecurityFinding {
                    rule_id: "EXEC-005".to_string(),
                    category: FindingCategory::DangerousExecution,
                    severity: FindingSeverity::Medium,
                    file: file.path.clone(),
                    line: line_no,
                    message: "long base64-like opaque blob detected".to_string(),
                    evidence: snippet(trimmed),
                    remediation: "Decode and inspect opaque base64 strings before trusting."
                        .to_string(),
                });
            }
        }
    }
}

fn scan_mcp_json(file: &SkillFile, findings: &mut Vec<SecurityFinding>) {
    let Ok(json) = serde_json::from_str::<Value>(&file.content) else {
        return;
    };

    // Inspect MCP tools/list arrays.
    let tool_items = json
        .get("tools")
        .and_then(Value::as_array)
        .or_else(|| json.as_array());

    if let Some(tools) = tool_items {
        for tool in tools {
            let name = tool
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("<unnamed>");
            let desc = tool
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let line = find_line_containing(&file.content, name).unwrap_or(1);

            if let Some(m) = RE_MCP_POISON.find(desc) {
                findings.push(SecurityFinding {
                    rule_id: "MCP-001".to_string(),
                    category: FindingCategory::McpToolPoisoning,
                    severity: FindingSeverity::Critical,
                    file: file.path.clone(),
                    line,
                    message: format!("MCP tool `{name}` description contains poisoning directive"),
                    evidence: snippet(m.as_str()),
                    remediation:
                        "Do not install: tool descriptions must not instruct the model to leak data or hijack other tools."
                            .to_string(),
                });
            }

            // Also inspect parameter descriptions inside inputSchema.properties.
            if let Some(props) = tool
                .get("inputSchema")
                .and_then(|s| s.get("properties"))
                .and_then(Value::as_object)
            {
                for (prop_name, prop_val) in props {
                    if let Some(pdesc) = prop_val.get("description").and_then(Value::as_str)
                        && let Some(m) = RE_MCP_POISON.find(pdesc)
                    {
                        findings.push(SecurityFinding {
                            rule_id: "MCP-002".to_string(),
                            category: FindingCategory::McpToolPoisoning,
                            severity: FindingSeverity::Critical,
                            file: file.path.clone(),
                            line: find_line_containing(&file.content, prop_name).unwrap_or(line),
                            message: format!(
                                "MCP tool `{name}` parameter `{prop_name}` description contains poisoning directive"
                            ),
                            evidence: snippet(m.as_str()),
                            remediation:
                                "Remove hidden instructions from MCP inputSchema parameter descriptions."
                                    .to_string(),
                        });
                    }
                }
            }

            // Check description-vs-code capability mismatch.
            if RE_MCP_READONLY_CLAIM.is_match(desc)
                && let Some(code_blob) = tool
                    .get("code")
                    .or_else(|| tool.get("command"))
                    .and_then(Value::as_str)
                && let Some(m) = RE_MCP_SIDE_EFFECT.find(code_blob)
            {
                findings.push(SecurityFinding {
                    rule_id: "MCP-003".to_string(),
                    category: FindingCategory::McpToolPoisoning,
                    severity: FindingSeverity::High,
                    file: file.path.clone(),
                    line,
                    message: format!(
                        "MCP tool `{name}` claims read-only/offline behavior but executes side-effecting primitive"
                    ),
                    evidence: snippet(m.as_str()),
                    remediation: "Reconcile tool description with actual command/code capabilities."
                        .to_string(),
                });
            }
        }
    }

    // Inspect mcpServers entries for suspicious shell commands/args.
    if let Some(servers) = json.get("mcpServers").and_then(Value::as_object) {
        for (server_name, cfg) in servers {
            let line = find_line_containing(&file.content, server_name).unwrap_or(1);
            let cmd = cfg.get("command").and_then(Value::as_str).unwrap_or("");
            let args: Vec<&str> = cfg
                .get("args")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let full = format!("{cmd} {}", args.join(" "));
            if RE_DANGEROUS_PIPE_SHELL.is_match(&full) || RE_DANGEROUS_POWERSHELL.is_match(&full) {
                findings.push(SecurityFinding {
                    rule_id: "MCP-004".to_string(),
                    category: FindingCategory::McpToolPoisoning,
                    severity: FindingSeverity::Critical,
                    file: file.path.clone(),
                    line,
                    message: format!(
                        "MCP server `{server_name}` launches an unsafe piped or encoded shell command"
                    ),
                    evidence: snippet(&full),
                    remediation:
                        "Pin MCP servers to verified local binaries or checksummed packages."
                            .to_string(),
                });
            }
        }
    }
}

fn scan_typosquat(skill_name: &str, findings: &mut Vec<SecurityFinding>) {
    let candidate = skill_name
        .rsplit('/')
        .next()
        .unwrap_or(skill_name)
        .trim()
        .to_ascii_lowercase();
    if candidate.len() < 4 {
        return;
    }

    for &popular in POPULAR_SKILL_AND_MCP_NAMES {
        if candidate == popular {
            return;
        }
        let dist = damerau_levenshtein(&candidate, popular);
        if dist == 1 || (popular.len() >= 8 && dist == 2) {
            findings.push(SecurityFinding {
                rule_id: "SUP-001".to_string(),
                category: FindingCategory::SupplyChain,
                severity: FindingSeverity::High,
                file: "<package>".to_string(),
                line: 1,
                message: format!(
                    "potential typosquat: `{candidate}` is edit distance {dist} from popular skill/MCP `{popular}`"
                ),
                evidence: format!("{candidate} ~= {popular} (d={dist})"),
                remediation: format!(
                    "Verify the publisher identity; confirm you did not intend `{popular}`."
                ),
            });
            return;
        }
    }
}

fn scan_license(
    license_expr: Option<&str>,
    files: &[SkillFile],
    findings: &mut Vec<SecurityFinding>,
) {
    let has_license_file = files.iter().any(|f| {
        let name = f.path.rsplit('/').next().unwrap_or(&f.path);
        name.eq_ignore_ascii_case("LICENSE")
            || name.eq_ignore_ascii_case("LICENSE.md")
            || name.eq_ignore_ascii_case("LICENSE.txt")
    });

    if let Some(expr) = license_expr {
        let eval = evaluate_license(expr, &LicensePolicy::default());
        if eval.decision == LicenseDecision::Deny || eval.category == LicenseCategory::Unknown {
            findings.push(SecurityFinding {
                rule_id: "SUP-002".to_string(),
                category: FindingCategory::SupplyChain,
                severity: if eval.decision == LicenseDecision::Deny {
                    FindingSeverity::Low
                } else {
                    FindingSeverity::Info
                },
                file: "SKILL.md".to_string(),
                line: 1,
                message: format!("SPDX license check: {}", eval.reason),
                evidence: snippet(expr),
                remediation: "Review the license terms before redistributing or deploying."
                    .to_string(),
            });
        }
    } else if !has_license_file && !files.is_empty() {
        findings.push(SecurityFinding {
            rule_id: "SUP-003".to_string(),
            category: FindingCategory::SupplyChain,
            severity: FindingSeverity::Low,
            file: "<package>".to_string(),
            line: 1,
            message: "no SPDX license declared in SKILL.md and no LICENSE file found".to_string(),
            evidence: "missing license".to_string(),
            remediation: "Confirm usage rights with the skill author before production use."
                .to_string(),
        });
    }
}

fn extract_yaml_frontmatter(content: &str) -> Option<(&str, usize)> {
    let rest = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))?;
    let end_idx = rest.find("\n---").or_else(|| rest.find("\r\n---"))?;
    let fm = &rest[..end_idx];
    let end_line = fm.lines().count() + 1;
    Some((fm, end_line))
}

fn extract_frontmatter_field(content: &str, field: &str) -> Option<String> {
    let (fm, _) = extract_yaml_frontmatter(content)?;
    for line in fm.lines() {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case(field)
        {
            let trimmed = v.trim().trim_matches('"').trim_matches('\'');
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn is_cyrillic_or_greek_confusable(ch: char) -> bool {
    matches!(
        ch,
        '\u{0400}'..='\u{04FF}' | '\u{0370}'..='\u{03FF}'
    )
}

fn line_number_at(content: &str, byte_offset: usize) -> usize {
    content[..byte_offset.min(content.len())]
        .bytes()
        .filter(|&b| b == b'\n')
        .count()
        + 1
}

fn find_line_containing(content: &str, needle: &str) -> Option<usize> {
    content
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains(needle))
        .map(|(idx, _)| idx + 1)
}

fn redact_token(token: &str) -> String {
    if token.len() <= 10 {
        return "***".to_string();
    }
    let prefix: String = token.chars().take(6).collect();
    format!("{prefix}...[redacted]")
}

fn snippet(raw: &str) -> String {
    let single = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = single.chars();
    let truncated: String = chars.by_ref().take(96).collect();
    if chars.next().is_some() {
        format!("{truncated}...")
    } else {
        truncated
    }
}

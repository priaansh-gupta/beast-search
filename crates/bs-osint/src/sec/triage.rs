// SPDX-License-Identifier: AGPL-3.0-only
//! Passive security triage taxonomy, report schema, entity-link graph, and PR diff gate.
//!
//! Strictly defensive and read-only: no active exploitation, C2, or live PoC firing.
//! - Kill-chain phase taxonomy for defensive phase tracking.
//! - Hypothesis -> evidence line -> CWE -> remediation schema for evidence-based triage.
//! - Entity-link graph JSON schema for entity-link graphs.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::rules::{Finding, RuleCategory, RuleSeverity, ScanReport, StaticRuleEngine};

/// Defensive kill-chain phase taxonomy for defensive phase tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KillChainPhase {
    /// Passive information gathering and surface discovery.
    Reconnaissance,
    /// Exposure enabling initial entry (e.g. SSRF, SQLi, XSS).
    InitialAccess,
    /// Execution sinks (e.g. command injection, unsafe deserialization).
    Execution,
    /// Credential, token, or private key exposure.
    CredentialAccess,
    /// Access-control or privilege boundary weakness.
    PrivilegeEscalation,
    /// Lateral movement enablement.
    LateralMovement,
    /// Defense evasion or verification bypass.
    DefenseEvasion,
    /// Unclassified or general hardening issue.
    Unknown,
}

impl KillChainPhase {
    /// Canonical lowercase phase label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reconnaissance => "reconnaissance",
            Self::InitialAccess => "initial_access",
            Self::Execution => "execution",
            Self::CredentialAccess => "credential_access",
            Self::PrivilegeEscalation => "privilege_escalation",
            Self::LateralMovement => "lateral_movement",
            Self::DefenseEvasion => "defense_evasion",
            Self::Unknown => "unknown",
        }
    }

    /// Maps a static rule category to its primary kill-chain phase.
    #[must_use]
    pub const fn from_rule_category(category: RuleCategory) -> Self {
        match category {
            RuleCategory::HardcodedSecret => Self::CredentialAccess,
            RuleCategory::UnsafeDeserialization | RuleCategory::CommandInjection => Self::Execution,
            RuleCategory::SsrfSink | RuleCategory::Injection => Self::InitialAccess,
            RuleCategory::IdorAccessControl => Self::PrivilegeEscalation,
            RuleCategory::AuthWeakness => Self::DefenseEvasion,
            RuleCategory::CryptoMisuse => Self::CredentialAccess,
        }
    }
}

/// Confidence level for a passive triage item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriageConfidence {
    /// High-confidence deterministic match (e.g. structured secret prefix).
    High,
    /// Medium-confidence heuristic sink requiring context review.
    Medium,
    /// Low-confidence informational hint.
    Low,
}

/// Review status for a read-only triage item.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriageStatus {
    /// Pending human or downstream static review.
    #[default]
    NeedsReview,
    /// Confirmed statically as a real issue.
    ConfirmedStatic,
    /// Reviewed and marked as a false positive.
    FalsePositive,
    /// Remediated or mitigated.
    Mitigated,
}

/// Read-only triage item: hypothesis -> evidence line -> CWE -> remediation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriageItem {
    /// Stable item identifier (e.g. `TRIAGE-0001`).
    pub id: String,
    /// Originating static rule ID.
    pub rule_id: String,
    /// Concise defensive risk hypothesis.
    pub hypothesis: String,
    /// Source file path.
    pub file: String,
    /// 1-indexed line number.
    pub line: usize,
    /// Evidence line snippet from static inspection.
    pub evidence_line: String,
    /// Associated CWE identifier.
    pub cwe: String,
    /// Optional OWASP Top 10 category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owasp_category: Option<String>,
    /// MITRE ATT&CK technique ID.
    pub attack_id: String,
    /// Mapped kill-chain phase.
    pub kill_chain_phase: KillChainPhase,
    /// Finding severity.
    pub severity: RuleSeverity,
    /// Triage confidence estimate.
    pub confidence: TriageConfidence,
    /// Current review status.
    pub status: TriageStatus,
    /// Concrete defensive remediation guidance.
    pub remediation: String,
    /// Optional OWASP Cheat Sheet URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation_url: Option<String>,
}

/// Read-only triage report generated from static findings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriageReport {
    /// Schema version string.
    pub schema_version: String,
    /// Always `true` to attest strictly passive, read-only origin.
    pub read_only: bool,
    /// Total number of triage items.
    pub total_findings: usize,
    /// Counts grouped by kill-chain phase label.
    pub phase_counts: BTreeMap<String, usize>,
    /// Triage items ordered by source scan order.
    pub items: Vec<TriageItem>,
}

impl TriageReport {
    /// Builds a read-only [`TriageReport`] from a [`ScanReport`].
    #[must_use]
    pub fn from_scan_report(scan: &ScanReport) -> Self {
        let mut phase_counts: BTreeMap<String, usize> = BTreeMap::new();
        let items: Vec<TriageItem> = scan
            .findings
            .iter()
            .enumerate()
            .map(|(idx, f)| {
                let phase = KillChainPhase::from_rule_category(f.category);
                *phase_counts.entry(phase.as_str().to_string()).or_insert(0) += 1;
                triage_item_from_finding(idx + 1, f, phase)
            })
            .collect();
        Self {
            schema_version: "1.0".to_string(),
            read_only: true,
            total_findings: items.len(),
            phase_counts,
            items,
        }
    }

    /// Serializes the report as compact JSON.
    pub fn to_compact_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

fn triage_item_from_finding(seq: usize, f: &Finding, phase: KillChainPhase) -> TriageItem {
    let confidence = match f.category {
        RuleCategory::HardcodedSecret => TriageConfidence::High,
        RuleCategory::UnsafeDeserialization
        | RuleCategory::CommandInjection
        | RuleCategory::CryptoMisuse
        | RuleCategory::AuthWeakness => TriageConfidence::Medium,
        RuleCategory::SsrfSink | RuleCategory::Injection | RuleCategory::IdorAccessControl => {
            TriageConfidence::Low
        }
    };
    TriageItem {
        id: format!("TRIAGE-{seq:04}"),
        rule_id: f.rule_id.clone(),
        hypothesis: format!(
            "{} in {} may expose {} ({})",
            f.rule_name,
            f.file,
            phase.as_str(),
            f.cwe
        ),
        file: f.file.clone(),
        line: f.line,
        evidence_line: f.snippet.clone(),
        cwe: f.cwe.clone(),
        owasp_category: f.owasp_category.clone(),
        attack_id: f.attack_id.clone(),
        kill_chain_phase: phase,
        severity: f.severity,
        confidence,
        status: TriageStatus::NeedsReview,
        remediation: f.remediation.clone(),
        remediation_url: f.remediation_url.clone(),
    }
}

/// Entity types for OSINT entity-link graphs (for entity-link graphs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    /// Domain or hostname.
    Domain,
    /// IPv4 or IPv6 address.
    Ip,
    /// Email address.
    Email,
    /// Social or code-hosting handle.
    Handle,
    /// Source file path.
    File,
    /// Static finding node.
    Finding,
    /// CWE weakness identifier.
    Cwe,
    /// MITRE ATT&CK technique identifier.
    Technique,
    /// Kill-chain phase node.
    Phase,
}

/// Node in a passive OSINT entity-link graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNode {
    /// Unique node identifier (e.g. `file:src/app.rs`).
    pub id: String,
    /// Node entity type.
    pub kind: EntityKind,
    /// Human-readable label.
    pub label: String,
    /// Compact key/value metadata.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, String>,
}

/// Directed relationship edge in an OSINT entity-link graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphEdge {
    /// Source node ID.
    pub source: String,
    /// Target node ID.
    pub target: String,
    /// Relationship label (e.g. `has_finding`, `maps_to_cwe`).
    pub relation: String,
    /// Optional confidence/weight in `[0.0, 1.0]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f32>,
}

/// Compact, JSON-serializable entity-link graph.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EntityGraph {
    /// Deduplicated graph nodes.
    pub nodes: Vec<GraphNode>,
    /// Directed edges linking nodes.
    pub edges: Vec<GraphEdge>,
    #[serde(skip)]
    seen_nodes: BTreeSet<String>,
}

impl EntityGraph {
    /// Creates an empty [`EntityGraph`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a node if its `id` is not already present.
    pub fn add_node(&mut self, node: GraphNode) {
        if self.seen_nodes.insert(node.id.clone()) {
            self.nodes.push(node);
        }
    }

    /// Appends a directed edge.
    pub fn add_edge(&mut self, edge: GraphEdge) {
        self.edges.push(edge);
    }

    /// Builds an entity-link graph linking files -> findings -> CWEs -> ATT&CK techniques -> phases.
    #[must_use]
    pub fn from_scan_report(scan: &ScanReport) -> Self {
        let mut graph = Self::new();
        for (idx, f) in scan.findings.iter().enumerate() {
            let phase = KillChainPhase::from_rule_category(f.category);
            let file_id = format!("file:{}", f.file);
            let finding_id = format!("finding:{}:{}:{}", f.rule_id, f.file, idx + 1);
            let cwe_id = format!("cwe:{}", f.cwe);
            let tech_id = format!("attack:{}", f.attack_id);
            let phase_id = format!("phase:{}", phase.as_str());

            graph.add_node(GraphNode {
                id: file_id.clone(),
                kind: EntityKind::File,
                label: f.file.clone(),
                metadata: BTreeMap::new(),
            });
            let mut finding_meta = BTreeMap::new();
            finding_meta.insert("line".to_string(), f.line.to_string());
            finding_meta.insert("rule_id".to_string(), f.rule_id.clone());
            graph.add_node(GraphNode {
                id: finding_id.clone(),
                kind: EntityKind::Finding,
                label: f.rule_name.clone(),
                metadata: finding_meta,
            });
            graph.add_node(GraphNode {
                id: cwe_id.clone(),
                kind: EntityKind::Cwe,
                label: f.cwe.clone(),
                metadata: BTreeMap::new(),
            });
            graph.add_node(GraphNode {
                id: tech_id.clone(),
                kind: EntityKind::Technique,
                label: f.attack_id.clone(),
                metadata: BTreeMap::new(),
            });
            graph.add_node(GraphNode {
                id: phase_id.clone(),
                kind: EntityKind::Phase,
                label: phase.as_str().to_string(),
                metadata: BTreeMap::new(),
            });

            graph.add_edge(GraphEdge {
                source: file_id,
                target: finding_id.clone(),
                relation: "has_finding".to_string(),
                weight: Some(1.0),
            });
            graph.add_edge(GraphEdge {
                source: finding_id.clone(),
                target: cwe_id,
                relation: "maps_to_cwe".to_string(),
                weight: Some(1.0),
            });
            graph.add_edge(GraphEdge {
                source: finding_id,
                target: tech_id.clone(),
                relation: "maps_to_technique".to_string(),
                weight: Some(0.9),
            });
            graph.add_edge(GraphEdge {
                source: tech_id,
                target: phase_id,
                relation: "in_phase".to_string(),
                weight: Some(0.9),
            });
        }
        graph
    }

    /// Serializes the graph as compact JSON.
    pub fn to_compact_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

/// Passive diff-gating policy for pull requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffGatePolicy {
    /// Fail the gate if any finding has severity at or above this threshold.
    /// Note: `RuleSeverity` is ordered `Critical < High < Medium < Low < Info`.
    pub fail_on_severity: RuleSeverity,
    /// Optional cap on total findings allowed in the diff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_findings: Option<usize>,
}

impl Default for DiffGatePolicy {
    fn default() -> Self {
        Self {
            fail_on_severity: RuleSeverity::High,
            max_findings: None,
        }
    }
}

/// Outcome of running the passive PR diff gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffGateResult {
    /// Whether the diff passed all configured static checks.
    pub passed: bool,
    /// Human-readable reasons the gate blocked, empty when passed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_by: Vec<String>,
    /// Underlying static diff scan report.
    pub report: ScanReport,
    /// Enriched read-only triage report.
    pub triage: TriageReport,
}

/// Evaluates a unified git diff passively against a [`DiffGatePolicy`].
#[must_use]
pub fn evaluate_diff_gate(
    diff: &str,
    engine: &StaticRuleEngine,
    policy: &DiffGatePolicy,
) -> DiffGateResult {
    let report = engine.scan_unified_diff(diff);
    let triage = TriageReport::from_scan_report(&report);
    let mut blocked_by = Vec::new();

    for f in &report.findings {
        if f.severity <= policy.fail_on_severity {
            blocked_by.push(format!("{} at {}:{}", f.rule_id, f.file, f.line));
        }
    }
    if let Some(max) = policy.max_findings
        && report.findings.len() > max
    {
        blocked_by.push(format!(
            "finding count {} exceeds max_findings {}",
            report.findings.len(),
            max
        ));
    }

    DiffGateResult {
        passed: blocked_by.is_empty(),
        blocked_by,
        report,
        triage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triage_report_serializes_read_only_schema() {
        let engine = StaticRuleEngine::builtin();
        let scan = engine.scan_text("src/app.py", "os.system(user_cmd)\n");
        let triage = TriageReport::from_scan_report(&scan);
        assert!(triage.read_only);
        assert_eq!(triage.total_findings, 1);
        assert_eq!(triage.items[0].kill_chain_phase, KillChainPhase::Execution);
        assert_eq!(triage.items[0].cwe, "CWE-78");
        assert_eq!(triage.items[0].status, TriageStatus::NeedsReview);

        let json = triage.to_compact_json().unwrap();
        assert!(json.contains("\"read_only\":true"));
        assert!(json.contains("\"hypothesis\""));
        assert!(json.contains("\"evidence_line\""));
        assert!(json.contains("\"execution\""));
    }

    #[test]
    fn entity_graph_deduplicates_nodes_and_serializes_compact_json() {
        let engine = StaticRuleEngine::builtin();
        let src = "\
os.system(cmd_a)
os.system(cmd_b)
";
        let scan = engine.scan_text("src/runner.py", src);
        let graph = EntityGraph::from_scan_report(&scan);
        let file_nodes = graph
            .nodes
            .iter()
            .filter(|n| n.kind == EntityKind::File)
            .count();
        assert_eq!(file_nodes, 1);
        assert_eq!(
            graph
                .nodes
                .iter()
                .filter(|n| n.kind == EntityKind::Finding)
                .count(),
            2
        );
        let json = graph.to_compact_json().unwrap();
        assert!(json.contains("has_finding"));
        assert!(json.contains("maps_to_cwe"));
        assert!(json.contains("in_phase"));
        assert!(!json.contains('\n'));
    }

    #[test]
    fn diff_gate_blocks_high_severity_and_passes_clean_diff() {
        let engine = StaticRuleEngine::builtin();
        let policy = DiffGatePolicy::default();

        let bad_diff = "\
+++ b/app.py
@@ -1,1 +1,2 @@
 ok = True
+os.system(cmd)
";
        let blocked = evaluate_diff_gate(bad_diff, &engine, &policy);
        assert!(!blocked.passed);
        assert_eq!(blocked.blocked_by.len(), 1);

        let good_diff = "\
+++ b/app.py
@@ -1,1 +1,2 @@
 ok = True
+print('safe')
";
        let passed = evaluate_diff_gate(good_diff, &engine, &policy);
        assert!(passed.passed);
        assert!(passed.blocked_by.is_empty());
    }
}

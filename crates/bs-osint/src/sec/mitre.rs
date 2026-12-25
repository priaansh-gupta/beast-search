#![forbid(unsafe_code)]
//! Read-only cached cross-references for MITRE ATT&CK, D3FEND, ATLAS, and NIST CSF 2.0.
//!
//! Strictly defensive taxonomy and remediation metadata. No exploit generation,
//! no offensive payloads, and no active scanning instructions.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;

/// Supported defensive cybersecurity taxonomy frameworks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MitreFramework {
    /// MITRE ATT&CK (Enterprise/Mobile/ICS) STIX 2.1.
    Attack,
    /// MITRE D3FEND defensive countermeasures (JSON-LD).
    D3fend,
    /// MITRE ATLAS adversarial threat landscape for AI systems.
    Atlas,
    /// NIST Cybersecurity Framework 2.0.
    NistCsf,
    /// Common Weakness Enumeration cross-reference.
    Cwe,
}

impl MitreFramework {
    /// Canonical lowercase label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Attack => "mitre_attack",
            Self::D3fend => "mitre_d3fend",
            Self::Atlas => "mitre_atlas",
            Self::NistCsf => "nist_csf_2",
            Self::Cwe => "cwe",
        }
    }
}

impl fmt::Display for MitreFramework {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Normalized defensive framework entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MitreTechnique {
    /// External identifier (e.g. `T1190`, `D3-AL`, `AML.T0043`, `PR.PS`).
    pub id: String,
    /// Human-readable title.
    pub name: String,
    /// Originating taxonomy framework.
    pub framework: MitreFramework,
    /// Associated tactics or CSF categories.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tactics: Vec<String>,
    /// Concise defensive summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Concrete defensive countermeasures or mitigations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub defensive_countermeasures: Vec<String>,
    /// Official reference URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Related CWE identifiers (e.g. `CWE-89`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related_cwes: Vec<String>,
    /// Mapped NIST CSF 2.0 functions (`GV`, `ID`, `PR`, `DE`, `RS`, `RC`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nist_csf_functions: Vec<String>,
}

/// Parses MITRE ATT&CK STIX 2.1 bundle JSON into [`MitreTechnique`] records.
pub fn parse_attack_stix(body: &str) -> Result<Vec<MitreTechnique>> {
    parse_stix_attack_patterns(body, MitreFramework::Attack)
}

/// Parses MITRE ATLAS STIX 2.1 bundle JSON into [`MitreTechnique`] records.
pub fn parse_atlas_stix(body: &str) -> Result<Vec<MitreTechnique>> {
    parse_stix_attack_patterns(body, MitreFramework::Atlas)
}

fn parse_stix_attack_patterns(
    body: &str,
    framework: MitreFramework,
) -> Result<Vec<MitreTechnique>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(objects) = root.get("objects").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };

    let mut out = Vec::new();
    for obj in objects {
        if obj.get("type").and_then(Value::as_str) != Some("attack-pattern") {
            continue;
        }
        if obj.get("revoked").and_then(Value::as_bool) == Some(true)
            || obj.get("x_mitre_deprecated").and_then(Value::as_bool) == Some(true)
        {
            continue;
        }
        let Some(name) = obj.get("name").and_then(Value::as_str) else {
            continue;
        };

        let mut ext_id = None;
        let mut ext_url = None;
        if let Some(refs) = obj.get("external_references").and_then(Value::as_array) {
            for r in refs {
                if let Some(id) = r.get("external_id").and_then(Value::as_str)
                    && ext_id.is_none()
                {
                    ext_id = Some(id.to_string());
                    ext_url = r
                        .get("url")
                        .and_then(Value::as_str)
                        .map(ToString::to_string);
                }
            }
        }
        let Some(id) = ext_id else {
            continue;
        };

        let tactics = obj
            .get("kill_chain_phases")
            .and_then(Value::as_array)
            .map(|phases| {
                phases
                    .iter()
                    .filter_map(|p| p.get("phase_name").and_then(Value::as_str))
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        out.push(MitreTechnique {
            id,
            name: name.to_string(),
            framework,
            tactics,
            description: obj
                .get("description")
                .and_then(Value::as_str)
                .map(ToString::to_string),
            defensive_countermeasures: Vec::new(),
            url: ext_url,
            related_cwes: Vec::new(),
            nist_csf_functions: Vec::new(),
        });
    }

    Ok(out)
}

/// Parses a MITRE D3FEND JSON-LD `@graph` document into [`MitreTechnique`] records.
pub fn parse_d3fend_jsonld(body: &str) -> Result<Vec<MitreTechnique>> {
    let root: Value = serde_json::from_str(body)?;
    let Some(graph) = root.get("@graph").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };

    let mut out = Vec::new();
    for node in graph {
        let Some(id) = node
            .get("d3f:d3fend-id")
            .or_else(|| node.get("@id"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        let Some(name) = node.get("rdfs:label").and_then(Value::as_str) else {
            continue;
        };
        let description = node
            .get("d3f:definition")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let url = node
            .get("@id")
            .and_then(Value::as_str)
            .filter(|s| s.starts_with("http"))
            .map(ToString::to_string);

        out.push(MitreTechnique {
            id: id.to_string(),
            name: name.to_string(),
            framework: MitreFramework::D3fend,
            tactics: Vec::new(),
            description,
            defensive_countermeasures: Vec::new(),
            url,
            related_cwes: Vec::new(),
            nist_csf_functions: vec!["PR".to_string()],
        });
    }

    Ok(out)
}

/// Returns a compact, built-in defensive taxonomy index bridging CWE,
/// MITRE ATT&CK, D3FEND, ATLAS, and NIST CSF 2.0.
#[must_use]
pub fn builtin_taxonomy() -> Vec<MitreTechnique> {
    vec![
        MitreTechnique {
            id: "T1190".to_string(),
            name: "Exploit Public-Facing Application".to_string(),
            framework: MitreFramework::Attack,
            tactics: vec!["initial-access".to_string()],
            description: Some(
                "Weaknesses in Internet-facing services targeted for initial access.".to_string(),
            ),
            defensive_countermeasures: vec![
                "Apply vendor security patches promptly (D3-SU)".to_string(),
                "Enforce input validation and parameterized queries".to_string(),
                "Restrict network exposure with WAF/reverse-proxy policies".to_string(),
            ],
            url: Some("https://attack.mitre.org/techniques/T1190/".to_string()),
            related_cwes: vec![
                "CWE-78".to_string(),
                "CWE-79".to_string(),
                "CWE-89".to_string(),
                "CWE-502".to_string(),
                "CWE-918".to_string(),
            ],
            nist_csf_functions: vec!["ID".to_string(), "PR".to_string(), "DE".to_string()],
        },
        MitreTechnique {
            id: "T1552".to_string(),
            name: "Unsecured Credentials".to_string(),
            framework: MitreFramework::Attack,
            tactics: vec!["credential-access".to_string()],
            description: Some(
                "Secrets or tokens exposed in source code, configs, or environment files."
                    .to_string(),
            ),
            defensive_countermeasures: vec![
                "Rotate leaked credentials immediately".to_string(),
                "Store secrets in a dedicated vault or secret manager".to_string(),
                "Enable pre-commit secret scanning".to_string(),
            ],
            url: Some("https://attack.mitre.org/techniques/T1552/".to_string()),
            related_cwes: vec!["CWE-798".to_string(), "CWE-522".to_string()],
            nist_csf_functions: vec!["PR".to_string(), "DE".to_string()],
        },
        MitreTechnique {
            id: "T1195".to_string(),
            name: "Supply Chain Compromise".to_string(),
            framework: MitreFramework::Attack,
            tactics: vec!["initial-access".to_string()],
            description: Some(
                "Compromised dependencies, build pipelines, or software updates.".to_string(),
            ),
            defensive_countermeasures: vec![
                "Pin dependencies with lockfiles and integrity hashes".to_string(),
                "Generate and verify SBOMs and provenance attestations".to_string(),
                "Run OSV/GHSA dependency audits in CI".to_string(),
            ],
            url: Some("https://attack.mitre.org/techniques/T1195/".to_string()),
            related_cwes: vec!["CWE-494".to_string(), "CWE-829".to_string()],
            nist_csf_functions: vec!["GV".to_string(), "ID".to_string(), "PR".to_string()],
        },
        MitreTechnique {
            id: "D3-AL".to_string(),
            name: "Application Hardening".to_string(),
            framework: MitreFramework::D3fend,
            tactics: vec!["harden".to_string()],
            description: Some(
                "Reduce attack surface via strict security headers, CSP, HSTS, and least privilege."
                    .to_string(),
            ),
            defensive_countermeasures: vec![
                "Set HSTS, CSP, X-Content-Type-Options, and Referrer-Policy".to_string(),
                "Disable unused HTTP methods and debug endpoints".to_string(),
            ],
            url: Some("https://d3fend.mitre.org/technique/d3f:ApplicationHardening/".to_string()),
            related_cwes: vec!["CWE-79".to_string(), "CWE-1021".to_string()],
            nist_csf_functions: vec!["PR".to_string()],
        },
        MitreTechnique {
            id: "AML.T0051".to_string(),
            name: "LLM Prompt Injection".to_string(),
            framework: MitreFramework::Atlas,
            tactics: vec!["execution".to_string(), "initial-access".to_string()],
            description: Some(
                "Untrusted external content attempting to override agent or model instructions."
                    .to_string(),
            ),
            defensive_countermeasures: vec![
                "Delimiting untrusted web content (e.g. --wrap-untrusted)".to_string(),
                "Enforce least-privilege tool authorization outside the model".to_string(),
            ],
            url: Some("https://atlas.mitre.org/techniques/AML.T0051".to_string()),
            related_cwes: vec!["CWE-74".to_string()],
            nist_csf_functions: vec!["PR".to_string(), "DE".to_string()],
        },
    ]
}

/// Looks up a taxonomy entry by exact ID (case-insensitive).
#[must_use]
pub fn lookup_by_id<'a>(entries: &'a [MitreTechnique], id: &str) -> Option<&'a MitreTechnique> {
    entries
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(id.trim()))
}

/// Returns all taxonomy entries cross-referenced to a given CWE ID.
#[must_use]
pub fn lookup_by_cwe<'a>(entries: &'a [MitreTechnique], cwe_id: &str) -> Vec<&'a MitreTechnique> {
    let target = cwe_id.trim();
    entries
        .iter()
        .filter(|e| {
            e.related_cwes
                .iter()
                .any(|c| c.eq_ignore_ascii_case(target))
        })
        .collect()
}

/// Case-insensitive keyword search across ID, name, description, tactics, and countermeasures.
#[must_use]
pub fn search_taxonomy<'a>(entries: &'a [MitreTechnique], query: &str) -> Vec<&'a MitreTechnique> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return entries.iter().collect();
    }
    entries
        .iter()
        .filter(|e| {
            e.id.to_ascii_lowercase().contains(&q)
                || e.name.to_ascii_lowercase().contains(&q)
                || e.description
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains(&q)
                || e.tactics
                    .iter()
                    .any(|t| t.to_ascii_lowercase().contains(&q))
                || e.related_cwes
                    .iter()
                    .any(|c| c.to_ascii_lowercase().contains(&q))
                || e.defensive_countermeasures
                    .iter()
                    .any(|m| m.to_ascii_lowercase().contains(&q))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_stix_attack_bundle() {
        let fixture = r#"{
            "type": "bundle",
            "objects": [
                {
                    "type": "attack-pattern",
                    "name": "Exploit Public-Facing Application",
                    "description": "Test desc",
                    "external_references": [
                        {"external_id": "T1190", "url": "https://attack.mitre.org/techniques/T1190/"}
                    ],
                    "kill_chain_phases": [{"phase_name": "initial-access"}]
                },
                {
                    "type": "attack-pattern",
                    "name": "Revoked Pattern",
                    "revoked": true,
                    "external_references": [{"external_id": "T9999"}]
                }
            ]
        }"#;

        let out = parse_attack_stix(fixture).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "T1190");
        assert_eq!(out[0].framework, MitreFramework::Attack);
        assert_eq!(out[0].tactics, vec!["initial-access"]);
    }

    #[test]
    fn parse_d3fend_graph() {
        let fixture = r#"{
            "@graph": [{
                "@id": "https://d3fend.mitre.org/ontologies/d3fend.owl#ApplicationHardening",
                "d3f:d3fend-id": "D3-AL",
                "rdfs:label": "Application Hardening",
                "d3f:definition": "Hardening controls."
            }]
        }"#;

        let out = parse_d3fend_jsonld(fixture).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "D3-AL");
        assert_eq!(out[0].framework, MitreFramework::D3fend);
    }

    #[test]
    fn builtin_taxonomy_cross_refs() {
        let tax = builtin_taxonomy();
        assert!(lookup_by_id(&tax, "t1190").is_some());
        let ssrf = lookup_by_cwe(&tax, "CWE-918");
        assert_eq!(ssrf.len(), 1);
        assert_eq!(ssrf[0].id, "T1190");
        let prompt = search_taxonomy(&tax, "prompt injection");
        assert_eq!(prompt.len(), 1);
        assert_eq!(prompt[0].id, "AML.T0051");
    }
}

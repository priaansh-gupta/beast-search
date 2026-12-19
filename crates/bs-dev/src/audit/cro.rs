//! Conversion Rate Optimization (CRO) and psychology framework audit helper (`bs audit --cro`).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const UI_CATALOG_JSON: &str = include_str!("../../data/ui_catalog.json");

static CRO_DATA: OnceLock<Vec<CroFrameworkEntry>> = OnceLock::new();

#[derive(Debug, Deserialize)]
struct UiCatalogSubset {
    cro_frameworks: Vec<CroFrameworkEntry>,
}

/// Minimal embedded CRO framework representation read from `data/ui_catalog.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CroFrameworkEntry {
    /// Stable slug identifier.
    pub id: String,
    /// Expert name.
    pub expert: String,
    /// Framework or book name.
    pub framework: String,
    /// Domain (`copywriting`, `persuasion`, `ux-behavior`, `cro-positioning`).
    pub domain: String,
    /// Core principle summary.
    pub core_principle: String,
    /// Actionable audit checklist items.
    pub checklist: Vec<String>,
    /// Prompt-pack hint.
    pub prompt_hint: String,
    /// Heuristic signal keywords matched against page text/HTML.
    pub signals: Vec<String>,
}

/// Audit finding produced for a single CRO/psychology framework.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CroAuditFinding {
    /// Framework slug identifier.
    pub id: String,
    /// Expert name.
    pub expert: String,
    /// Framework name.
    pub framework: String,
    /// Domain slug.
    pub domain: String,
    /// Whether at least one heuristic signal was detected in the audited HTML.
    pub signals_detected: bool,
    /// Signal keywords matched in the audited HTML.
    pub matched_signals: Vec<String>,
    /// Recommended checklist actions.
    pub recommendations: Vec<String>,
}

/// Structured CRO & psychology audit report for `bs audit --cro`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CroAuditReport {
    /// Audited URL (or label).
    pub url: String,
    /// Total frameworks evaluated.
    pub total_frameworks: usize,
    /// Count of frameworks with detected signals.
    pub frameworks_with_signals: usize,
    /// Per-framework heuristic findings and recommendations.
    pub findings: Vec<CroAuditFinding>,
}

fn load_cro_entries() -> &'static [CroFrameworkEntry] {
    CRO_DATA.get_or_init(|| {
        let parsed: UiCatalogSubset = serde_json::from_str(UI_CATALOG_JSON)
            .expect("embedded ui_catalog.json cro_frameworks must be valid JSON");
        parsed.cro_frameworks
    })
}

/// Returns the structured CRO checklist, optionally filtered by domain.
#[must_use]
pub fn cro_checklist(domain: Option<&str>) -> Vec<CroFrameworkEntry> {
    let filter = domain
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    load_cro_entries()
        .iter()
        .filter(|entry| {
            filter
                .as_deref()
                .is_none_or(|d| entry.domain.to_ascii_lowercase().contains(d))
        })
        .cloned()
        .collect()
}

/// Evaluates an HTML document against all embedded CRO & psychology frameworks.
#[must_use]
pub fn evaluate_cro(html: &str, url: &str) -> CroAuditReport {
    let lower = html.to_ascii_lowercase();
    let entries = load_cro_entries();
    let mut findings = Vec::with_capacity(entries.len());
    let mut with_signals = 0usize;

    for entry in entries {
        let matched: Vec<String> = entry
            .signals
            .iter()
            .filter(|sig| lower.contains(sig.to_ascii_lowercase().as_str()))
            .cloned()
            .collect();
        let detected = !matched.is_empty();
        if detected {
            with_signals += 1;
        }
        findings.push(CroAuditFinding {
            id: entry.id.clone(),
            expert: entry.expert.clone(),
            framework: entry.framework.clone(),
            domain: entry.domain.clone(),
            signals_detected: detected,
            matched_signals: matched,
            recommendations: entry.checklist.clone(),
        });
    }

    CroAuditReport {
        url: url.to_string(),
        total_frameworks: findings.len(),
        frameworks_with_signals: with_signals,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluate_cro_detects_signals_and_emits_checklist() {
        let html = r#"
            <html><body>
                <nav><a href="/pricing">Pricing</a></nav>
                <h1>Stop losing leads today — try free with a 30-day guarantee</h1>
                <p>Trusted by 12,000 customers. Read testimonials and FAQ.</p>
                <form><label for="email">Email</label><input id="email" type="email"></form>
                <button>Get Started</button>
            </body></html>
        "#;
        let report = evaluate_cro(html, "https://example.com");
        assert!(report.total_frameworks >= 20);
        assert!(report.frameworks_with_signals >= 5);
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.id == "robert-cialdini" && f.signals_detected)
        );
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.id == "alex-hormozi" && f.signals_detected)
        );
    }

    #[test]
    fn cro_checklist_filters_by_domain() {
        let copy = cro_checklist(Some("copywriting"));
        assert!(copy.len() >= 5);
        assert!(copy.iter().all(|c| c.domain == "copywriting"));
    }
}

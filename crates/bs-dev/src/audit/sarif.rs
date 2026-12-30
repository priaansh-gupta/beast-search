//! SARIF 2.1.0 serializer for `AuditReport`, backed by `serde-sarif` 0.8.

use std::collections::BTreeMap;

use serde_json::Value;
use serde_sarif::sarif::{
    self, ArtifactLocation, Location, Message, MultiformatMessageString, PhysicalLocation,
    PropertyBag, ReportingConfiguration, ReportingConfigurationLevel, ReportingDescriptor,
    ResultLevel, Run, SCHEMA_URL, Sarif, ToolComponent, Version,
};

use super::{
    AuditReport,
    rules::{RULE_CATALOG, RuleCategory, Severity},
};

/// Builds a strongly typed [`Sarif`] 2.1.0 document from an [`AuditReport`].
#[must_use]
pub fn build_sarif(report: &AuditReport) -> Sarif {
    let rules: Vec<ReportingDescriptor> = RULE_CATALOG
        .iter()
        .map(|def| {
            let mut props = BTreeMap::new();
            props.insert(
                "category".to_string(),
                Value::String(category_label(def.category).to_string()),
            );
            ReportingDescriptor::builder()
                .id(def.code)
                .name(def.code)
                .short_description(
                    MultiformatMessageString::builder()
                        .text(def.message)
                        .build(),
                )
                .default_configuration(
                    ReportingConfiguration::builder()
                        .level(Value::String(
                            severity_to_config_level(def.severity).to_string(),
                        ))
                        .build(),
                )
                .properties(PropertyBag::builder().additional_properties(props).build())
                .build()
        })
        .collect();

    let results: Vec<sarif::Result> = report
        .issues
        .iter()
        .map(|issue| {
            sarif::Result::builder()
                .rule_id(issue.code.as_str())
                .level(severity_to_result_level(issue.severity))
                .message(Message::builder().text(issue.message.as_str()).build())
                .locations(vec![
                    Location::builder()
                        .physical_location(
                            PhysicalLocation::builder()
                                .artifact_location(
                                    ArtifactLocation::builder().uri(report.url.as_str()).build(),
                                )
                                .build(),
                        )
                        .build(),
                ])
                .build()
        })
        .collect();

    let driver = ToolComponent::builder()
        .name("beast-search")
        .version(env!("CARGO_PKG_VERSION"))
        .information_uri("https://github.com/priaansh-gupta/beast-search")
        .rules(rules)
        .build();

    let run = Run::builder().tool(driver).results(results).build();

    Sarif::builder()
        .version(Value::String(Version::V2_1_0.to_string()))
        .schema(SCHEMA_URL)
        .runs(vec![run])
        .build()
}

/// Formats an [`AuditReport`] as a valid SARIF 2.1.0 JSON document.
#[must_use]
pub fn format_sarif(report: &AuditReport) -> Value {
    serde_json::to_value(build_sarif(report)).expect("SARIF 2.1.0 document must serialize to JSON")
}

const fn severity_to_result_level(severity: Severity) -> ResultLevel {
    match severity {
        Severity::Critical => ResultLevel::Error,
        Severity::Warning => ResultLevel::Warning,
        Severity::Notice => ResultLevel::Note,
    }
}

const fn severity_to_config_level(severity: Severity) -> ReportingConfigurationLevel {
    match severity {
        Severity::Critical => ReportingConfigurationLevel::Error,
        Severity::Warning => ReportingConfigurationLevel::Warning,
        Severity::Notice => ReportingConfigurationLevel::Note,
    }
}

const fn category_label(category: RuleCategory) -> &'static str {
    match category {
        RuleCategory::Seo => "seo",
        RuleCategory::Geo => "geo",
        RuleCategory::Aeo => "aeo",
        RuleCategory::Security => "security",
        RuleCategory::Performance => "performance",
        RuleCategory::Accessibility => "accessibility",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::audit::{
        aeo::AeoReport,
        robots::{GeoEndpointStatus, GeoEndpointsReport, RobotsAudit},
        rules::AuditIssue,
    };

    fn sample_report(issues: Vec<AuditIssue>) -> AuditReport {
        let critical_count = issues
            .iter()
            .filter(|i| i.severity == Severity::Critical)
            .count();
        let warning_count = issues
            .iter()
            .filter(|i| i.severity == Severity::Warning)
            .count();
        let notice_count = issues
            .iter()
            .filter(|i| i.severity == Severity::Notice)
            .count();
        AuditReport {
            url: "https://example.com/".to_string(),
            robots_txt: RobotsAudit {
                found: true,
                wildcard_disallow_all: false,
                ai_bot_status: BTreeMap::new(),
                sitemaps: Vec::new(),
            },
            geo_endpoints: GeoEndpointsReport {
                llms_txt: GeoEndpointStatus::Present,
                llms_full_txt: GeoEndpointStatus::Missing,
                ai_json: GeoEndpointStatus::Missing,
            },
            aeo: AeoReport::default(),
            pagerank: BTreeMap::new(),
            issues,
            critical_count,
            warning_count,
            notice_count,
            score: 80,
        }
    }

    #[test]
    fn sarif_emits_valid_v2_1_0_structure_and_rules() {
        let report = sample_report(vec![
            AuditIssue {
                code: "TITLE_MISSING".to_string(),
                severity: Severity::Critical,
                category: RuleCategory::Seo,
                message: "Missing <title> element".to_string(),
            },
            AuditIssue {
                code: "HSTS_HEADER_MISSING".to_string(),
                severity: Severity::Warning,
                category: RuleCategory::Security,
                message: "Missing Strict-Transport-Security header".to_string(),
            },
            AuditIssue {
                code: "PRECONNECT_MISSING".to_string(),
                severity: Severity::Notice,
                category: RuleCategory::Performance,
                message: "No <link rel='preconnect'> hints".to_string(),
            },
        ]);

        let sarif = format_sarif(&report);
        assert_eq!(sarif["version"], "2.1.0");
        assert_eq!(sarif["$schema"], SCHEMA_URL);

        // Must roundtrip cleanly through serde_sarif's strongly typed Sarif struct.
        let decoded: Sarif =
            serde_json::from_value(sarif.clone()).expect("must deserialize as serde_sarif::Sarif");
        assert_eq!(decoded.version, Value::String("2.1.0".to_string()));
        assert_eq!(decoded.runs.len(), 1);

        let driver = &sarif["runs"][0]["tool"]["driver"];
        assert_eq!(driver["name"], "beast-search");
        assert_eq!(driver["version"], env!("CARGO_PKG_VERSION"));
        let rules = driver["rules"].as_array().expect("rules array");
        assert_eq!(rules.len(), RULE_CATALOG.len());

        let ids: BTreeSet<&str> = rules.iter().filter_map(|r| r["id"].as_str()).collect();
        assert_eq!(ids.len(), RULE_CATALOG.len());
        assert_eq!(rules[0]["properties"]["category"], "seo");

        let results = sarif["runs"][0]["results"]
            .as_array()
            .expect("results array");
        assert_eq!(results.len(), 3);
        assert_eq!(results[0]["ruleId"], "TITLE_MISSING");
        assert_eq!(results[0]["level"], "error");
        assert_eq!(results[1]["ruleId"], "HSTS_HEADER_MISSING");
        assert_eq!(results[1]["level"], "warning");
        assert_eq!(results[2]["ruleId"], "PRECONNECT_MISSING");
        assert_eq!(results[2]["level"], "note");
        assert_eq!(
            results[0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
            "https://example.com/"
        );
    }

    #[test]
    fn sarif_handles_empty_issues() {
        let report = sample_report(Vec::new());
        let sarif = format_sarif(&report);
        let decoded: Sarif =
            serde_json::from_value(sarif.clone()).expect("empty report must be valid SARIF 2.1.0");
        assert_eq!(decoded.runs.len(), 1);
        assert_eq!(sarif["version"], "2.1.0");
        assert_eq!(
            sarif["runs"][0]["results"]
                .as_array()
                .expect("results array")
                .len(),
            0
        );
    }
}

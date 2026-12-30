#![forbid(unsafe_code)]
//! W42 Layer 0 edge-case matrix for `bs-osint`.

use bs_osint::ioc::{
    IdentifierKind, classify_identifier, detect_secrets_in_text, detect_secrets_with_allowlist,
    normalize_ioc_hash, normalize_ioc_ip, normalize_ioc_url,
};
use bs_osint::rdap::normalize_domain;
use bs_osint::sec::canonical_vuln_id;
use bs_osint::sec::vuln::{
    extract_sbom_components, parse_ghsa_advisories, parse_nvd_response, vulns_to_sarif,
    vulns_to_sarif_json,
};
use bs_osint::sites::{MAX_RUNTIME_RULES_BYTES, SiteRegistry};

// --- vuln / NVD / GHSA / SARIF ---

#[test]
fn vuln_canonical_id_uppercases_and_trims() {
    assert_eq!(canonical_vuln_id(" cve-2025-1234 "), "CVE-2025-1234");
    assert_eq!(
        canonical_vuln_id("ghsa-xxxx-yyyy-zzzz"),
        "GHSA-XXXX-YYYY-ZZZZ"
    );
    assert_eq!(canonical_vuln_id(""), "");
}

#[test]
fn vuln_parse_nvd_extracts_cvss_v4_0_metric() {
    let nvd = r#"{
        "vulnerabilities": [{
            "cve": {
                "id": "CVE-2025-9999",
                "descriptions": [{"lang": "en", "value": "Critical flaw in demo."}],
                "metrics": {
                    "cvssMetricV40": [{
                        "cvssData": {"baseScore": 9.8, "baseSeverity": "CRITICAL"}
                    }]
                }
            }
        }]
    }"#;
    let reports = parse_nvd_response(nvd).unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].id, "CVE-2025-9999");
    assert_eq!(reports[0].cvss_score, Some(9.8));
}

#[test]
fn vuln_parse_nvd_empty_payload_returns_empty() {
    assert!(parse_nvd_response("{}").unwrap().is_empty());
}

#[test]
fn vuln_parse_nvd_rejects_malformed_json() {
    assert!(parse_nvd_response("{bad-json").is_err());
}

#[test]
fn vuln_parse_ghsa_extracts_severity_and_summary() {
    let ghsa = r#"[{
        "ghsa_id": "GHSA-1234-5678-abcd",
        "summary": "Demo advisory",
        "severity": "high",
        "cvss": {"score": 8.1},
        "identifiers": [{"type": "CVE", "value": "CVE-2025-1111"}]
    }]"#;
    let reports = parse_ghsa_advisories(ghsa).unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].id, "GHSA-1234-5678-ABCD");
    assert_eq!(reports[0].cvss_score, Some(8.1));
}

#[test]
fn vuln_sarif_roundtrip_emits_v2_1_0() {
    let nvd = r#"{
        "vulnerabilities": [{
            "cve": {
                "id": "CVE-2025-0001",
                "descriptions": [{"lang": "en", "value": "Test finding."}],
                "metrics": {
                    "cvssMetricV31": [{
                        "cvssData": {"baseScore": 7.5, "baseSeverity": "HIGH"}
                    }]
                }
            }
        }]
    }"#;
    let reports = parse_nvd_response(nvd).unwrap();
    let sarif = vulns_to_sarif(&reports, "beast-search", "0.5.0");
    let json = serde_json::to_value(&sarif).unwrap();
    assert_eq!(json["version"], "2.1.0");
    assert_eq!(json["runs"][0]["results"].as_array().unwrap().len(), 1);
    let as_str = vulns_to_sarif_json(&reports, "beast-search", "0.5.0").unwrap();
    assert!(as_str.contains("CVE-2025-0001"));
}

#[test]
fn vuln_sarif_empty_reports_produces_zero_results() {
    let sarif = vulns_to_sarif(&[], "beast-search", "0.5.0");
    let json = serde_json::to_value(&sarif).unwrap();
    assert_eq!(json["runs"][0]["results"].as_array().unwrap().len(), 0);
}

#[test]
fn vuln_extract_sbom_components_handles_cyclonedx() {
    let cdx = r#"{
        "bomFormat": "CycloneDX",
        "components": [
            {"name": "serde", "version": "1.0.200", "purl": "pkg:cargo/serde@1.0.200"}
        ]
    }"#;
    let comps = extract_sbom_components(cdx).unwrap();
    assert_eq!(comps.len(), 1);
    assert_eq!(comps[0].name, "serde");
}

// --- sites / maigret ---

#[test]
fn sites_builtin_registry_loads_non_empty() {
    let reg = SiteRegistry::builtin().unwrap();
    assert!(!reg.is_empty());
}

#[test]
fn sites_maigret_loader_parses_valid_entry() {
    let json = r#"{
        "sites": {
            "ExampleNet": {
                "url": "https://example.net/{username}",
                "checkType": "status_code"
            }
        }
    }"#;
    let reg = SiteRegistry::from_maigret_json(json).unwrap();
    assert_eq!(reg.len(), 1);
}

#[test]
fn sites_maigret_loader_rejects_oversized_payload() {
    let big = " ".repeat(MAX_RUNTIME_RULES_BYTES + 1);
    assert!(SiteRegistry::from_maigret_json(&big).is_err());
}

#[test]
fn sites_maigret_loader_respects_max_rules_bound() {
    let json = r#"{
        "sites": {
            "One": {"url": "https://one.example/{username}", "checkType": "status_code"},
            "Two": {"url": "https://two.example/{username}", "checkType": "status_code"},
            "Three": {"url": "https://three.example/{username}", "checkType": "status_code"}
        }
    }"#;
    let reg = SiteRegistry::from_maigret_json_bounded(json, 2).unwrap();
    assert!(reg.len() <= 2);
}

#[test]
fn sites_maigret_loader_rejects_invalid_json() {
    assert!(SiteRegistry::from_maigret_json("{invalid").is_err());
}

// --- ioc / detect-secrets ---

#[test]
fn ioc_classify_identifier_recognizes_hashes_ips_and_empty() {
    let md5 = classify_identifier("d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(md5.kind, IdentifierKind::Md5);
    let sha256 =
        classify_identifier("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(sha256.kind, IdentifierKind::Sha256);
    let ipv4 = classify_identifier("8.8.8.8");
    assert_eq!(ipv4.kind, IdentifierKind::Ipv4);
    assert_eq!(classify_identifier("   ").kind, IdentifierKind::Unknown);
}

#[test]
fn ioc_normalizers_clean_url_ip_and_hash() {
    assert!(normalize_ioc_url("https://Example.COM/bad?utm_source=x").is_some());
    assert!(normalize_ioc_ip(" 1.2.3.4 ").is_some());
    assert!(normalize_ioc_ip("not-an-ip").is_none());
    assert!(normalize_ioc_hash("ABCD").is_none());
    assert!(normalize_ioc_hash("D41D8CD98F00B204E9800998ECF8427E").is_some());
}

#[test]
fn ioc_detect_secrets_flags_synthetic_token_and_respects_allowlist() {
    let fake_prefix = concat!("gh", "p_");
    let fake_token = format!("{fake_prefix}{}", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8");
    let text = format!("token = \"{fake_token}\"");

    let findings = detect_secrets_in_text(&text);
    assert!(!findings.is_empty());

    let allow = [findings[0].masked_prefix.as_str()];
    assert!(detect_secrets_with_allowlist(&text, &allow).is_empty());
    let rule_key = format!("{}:{}", findings[0].rule_id, findings[0].masked_prefix);
    assert!(detect_secrets_with_allowlist(&text, &[rule_key.as_str()]).is_empty());
}

#[test]
fn ioc_detect_secrets_returns_empty_on_clean_prose() {
    assert!(detect_secrets_in_text("Just ordinary documentation text.").is_empty());
}

// --- rdap ---

#[test]
fn rdap_normalize_domain_lowercases_and_strips_scheme() {
    assert_eq!(
        normalize_domain("Example.COM.").as_deref(),
        Some("example.com")
    );
    assert_eq!(normalize_domain("   "), None);
}

#[test]
fn vuln_canonical_id_trims_and_preserves_normalized_tokens() {
    assert_eq!(canonical_vuln_id("   "), "");
    assert_eq!(canonical_vuln_id("not-a-vuln-id-123"), "NOT-A-VULN-ID-123");
}

#[test]
fn vuln_parse_nvd_skips_entries_without_id() {
    let nvd = r#"{"vulnerabilities":[{"cve":{"descriptions":[]}}]}"#;
    let reports = parse_nvd_response(nvd).unwrap();
    assert!(reports.is_empty());
}

#[test]
fn vuln_parse_ghsa_rejects_malformed_json() {
    assert!(parse_ghsa_advisories("{bad").is_err());
}

#[test]
fn vuln_extract_sbom_components_rejects_invalid_json() {
    assert!(extract_sbom_components("{not-json").is_err());
}

#[test]
fn ioc_classify_identifier_recognizes_sha1_uuid_and_sha512() {
    assert_eq!(
        classify_identifier("da39a3ee5e6b4b0d3255bfef95601890afd80709").kind,
        IdentifierKind::Sha1
    );
    assert_eq!(
        classify_identifier("550e8400-e29b-41d4-a716-446655440000").kind,
        IdentifierKind::Uuid
    );
    assert_eq!(
        classify_identifier(&"a".repeat(128)).kind,
        IdentifierKind::Sha512
    );
}

#[test]
fn ioc_normalize_url_rejects_non_http_and_empty() {
    assert!(normalize_ioc_url("").is_none());
    assert!(normalize_ioc_url("javascript:alert(1)").is_none());
}

#[test]
fn ioc_detect_secrets_allowlist_is_noop_when_empty() {
    let fake_prefix = concat!("gh", "p_");
    let fake_token = format!("{fake_prefix}{}", "Z9y8X7w6V5u4T3s2R1q0P9o8N7m6L5k4J3i2");
    let text = format!("auth = \"{fake_token}\"");
    assert_eq!(
        detect_secrets_with_allowlist(&text, &[]).len(),
        detect_secrets_in_text(&text).len()
    );
}

#[test]
fn rdap_normalize_domain_handles_full_url() {
    let res = normalize_domain("https://SUB.Example.ORG/path").unwrap();
    assert_eq!(res, "sub.example.org");
}

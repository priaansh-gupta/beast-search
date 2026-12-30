#![forbid(unsafe_code)]

use bs_osint::sec::Severity;
use bs_osint::sec::vuln::{parse_ghsa_advisories, parse_nvd_response};

#[test]
fn nvd_prefers_cvss_v40_over_v31_and_v30() {
    let fixture = r#"{
        "vulnerabilities": [{
            "cve": {
                "id": "CVE-2026-4001",
                "descriptions": [{"lang": "en", "value": "Multi-version CVSS test"}],
                "metrics": {
                    "cvssMetricV40": [{
                        "cvssData": {
                            "baseScore": 9.3,
                            "baseSeverity": "CRITICAL",
                            "vectorString": "CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:H/VI:H/VA:H/SC:N/SI:N/SA:N"
                        }
                    }],
                    "cvssMetricV31": [{
                        "cvssData": {
                            "baseScore": 7.5,
                            "baseSeverity": "HIGH",
                            "vectorString": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:N/A:N"
                        }
                    }],
                    "cvssMetricV30": [{
                        "cvssData": {
                            "baseScore": 5.3,
                            "baseSeverity": "MEDIUM",
                            "vectorString": "CVSS:3.0/AV:N/AC:L/PR:N/UI:N/S:U/C:L/I:N/A:N"
                        }
                    }]
                }
            }
        }]
    }"#;

    let out = parse_nvd_response(fixture).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].cvss_score, Some(9.3));
    assert_eq!(out[0].severity, Severity::Critical);
    assert!(
        out[0]
            .cvss_vector
            .as_deref()
            .is_some_and(|v| v.starts_with("CVSS:4.0/"))
    );
}

#[test]
fn nvd_falls_back_to_v31_then_v30_then_v2_when_v40_absent() {
    let v31_fixture = r#"{
        "vulnerabilities": [{
            "cve": {
                "id": "CVE-2026-3101",
                "metrics": {
                    "cvssMetricV31": [{
                        "cvssData": {
                            "baseScore": 8.1,
                            "baseSeverity": "HIGH",
                            "vectorString": "CVSS:3.1/AV:N/AC:H/PR:N/UI:N/S:U/C:H/I:H/A:H"
                        }
                    }],
                    "cvssMetricV30": [{
                        "cvssData": {
                            "baseScore": 5.0,
                            "baseSeverity": "MEDIUM",
                            "vectorString": "CVSS:3.0/AV:N/AC:L/PR:N/UI:N/S:U/C:L/I:N/A:N"
                        }
                    }]
                }
            }
        }]
    }"#;
    let out = parse_nvd_response(v31_fixture).unwrap();
    assert_eq!(out[0].cvss_score, Some(8.1));
    assert_eq!(out[0].severity, Severity::High);

    let v30_fixture = r#"{
        "vulnerabilities": [{
            "cve": {
                "id": "CVE-2026-3001",
                "metrics": {
                    "cvssMetricV30": [{
                        "cvssData": {
                            "baseScore": 5.9,
                            "baseSeverity": "MEDIUM",
                            "vectorString": "CVSS:3.0/AV:N/AC:H/PR:N/UI:N/S:U/C:N/I:N/A:H"
                        }
                    }],
                    "cvssMetricV2": [{
                        "cvssData": {
                            "baseScore": 3.2,
                            "vectorString": "AV:L/AC:L/Au:S/C:P/I:P/A:N"
                        }
                    }]
                }
            }
        }]
    }"#;
    let out = parse_nvd_response(v30_fixture).unwrap();
    assert_eq!(out[0].cvss_score, Some(5.9));
    assert_eq!(out[0].severity, Severity::Medium);

    let v2_fixture = r#"{
        "vulnerabilities": [{
            "cve": {
                "id": "CVE-2026-2001",
                "metrics": {
                    "cvssMetricV2": [{
                        "cvssData": {
                            "baseScore": 4.3,
                            "vectorString": "AV:N/AC:M/Au:N/C:N/I:P/A:N"
                        }
                    }]
                }
            }
        }]
    }"#;
    let out = parse_nvd_response(v2_fixture).unwrap();
    assert_eq!(out[0].cvss_score, Some(4.3));
    assert_eq!(out[0].severity, Severity::Medium);
}

#[test]
fn ghsa_derives_severity_from_cvss_when_label_missing_or_unknown() {
    let fixture = r#"[
        {
            "ghsa_id": "GHSA-miss-0001-aaaa",
            "summary": "Missing severity label with critical score",
            "cvss": {"score": 9.8, "vector_string": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"}
        },
        {
            "ghsa_id": "GHSA-null-0002-bbbb",
            "summary": "Null severity label with high score",
            "severity": null,
            "cvss": {"score": 7.5}
        },
        {
            "ghsa_id": "GHSA-unkn-0003-cccc",
            "summary": "Unknown severity label with medium score",
            "severity": "unrecognized_level",
            "cvss": {"score": 5.4}
        },
        {
            "ghsa_id": "GHSA-empt-0004-dddd",
            "summary": "Missing severity and missing cvss stays unknown"
        }
    ]"#;

    let out = parse_ghsa_advisories(fixture).unwrap();
    assert_eq!(out.len(), 4);
    assert_eq!(out[0].severity, Severity::Critical);
    assert_eq!(out[0].cvss_score, Some(9.8));
    assert_eq!(out[1].severity, Severity::High);
    assert_eq!(out[1].cvss_score, Some(7.5));
    assert_eq!(out[2].severity, Severity::Medium);
    assert_eq!(out[2].cvss_score, Some(5.4));
    assert_eq!(out[3].severity, Severity::Unknown);
    assert_eq!(out[3].cvss_score, None);
}

#![forbid(unsafe_code)]
//! Deterministic offline Layer 4 fault-matrix tests for `bs-osint`.
//!
//! Covers:
//! - `vuln`: NVD V4.0/V3.1/V3.0/V2/empty-array fallback, GHSA `cvss_severities` v4/v3/null
//!   fallback, and `serde-sarif` 2.1.0 roundtrip across severities/empty/dedup/special chars.
//! - `sites`: `maigret` runtime loader malformed JSON, missing fields, non-HTTP schemes,
//!   lookaround regex skipping, `urlProbe`, bounded cap, BOM, and size cap.
//! - `ioc`: `detect-secrets` rules (GitLab, PyPI, SendGrid, Azure, npm, AWS, GitHub, Slack,
//!   Stripe, OpenAI, PEM), inline/nextline allowlist pragmas, baseline allowlist, and
//!   `classify_identifier` (EUVD, JWT, MAC, hashes, IPv4/IPv6, domain, URL, CVE, GHSA, CWE,
//!   ASN, UUID, LEI, email).
//! - `site_check`: `ClearURLs` runtime JSON key extraction, benign URL preservation,
//!   `is_valid_site_host`, and `is_dnssec_validated`.

use bs_osint::ioc::{
    IdentifierKind, classify_identifier, detect_secrets_in_text, detect_secrets_with_allowlist,
};
use bs_osint::sec::site_check::{
    DohAnswer, DohResponse, clean_audited_url, clean_audited_url_with_rules,
    extract_tracking_keys_from_clearurls_json, is_dnssec_validated, is_valid_site_host,
};
use bs_osint::sec::vuln::{
    parse_ghsa_advisories, parse_nvd_response, vulns_to_sarif, vulns_to_sarif_json,
};
use bs_osint::sec::{EpssScore, KevInfo, Severity, VulnReport, VulnSource};
use bs_osint::sites::{HandleStatus, MAX_RUNTIME_RULES_BYTES, SiteRegistry};

// ===========================================================================
// 1. vuln: NVD CVSS fallback matrix
// ===========================================================================

fn nvd_payload(metrics_json: &str) -> String {
    format!(
        r#"{{
            "vulnerabilities": [{{
                "cve": {{
                    "id": "CVE-2026-1000",
                    "published": "2026-01-01T00:00:00.000",
                    "lastModified": "2026-01-02T00:00:00.000",
                    "descriptions": [{{"lang": "en", "value": "Test vuln"}}],
                    "metrics": {metrics_json}
                }}
            }}]
        }}"#
    )
}

#[test]
fn nvd_prefers_cvss_v40_over_v31_v30_v2() {
    let body = nvd_payload(
        r#"{
            "cvssMetricV40": [{"cvssData": {"baseScore": 9.3, "vectorString": "CVSS:4.0/AV:N", "baseSeverity": "CRITICAL"}}],
            "cvssMetricV31": [{"cvssData": {"baseScore": 7.5, "vectorString": "CVSS:3.1/AV:N", "baseSeverity": "HIGH"}}],
            "cvssMetricV30": [{"cvssData": {"baseScore": 5.0, "vectorString": "CVSS:3.0/AV:N", "baseSeverity": "MEDIUM"}}],
            "cvssMetricV2": [{"cvssData": {"baseScore": 3.0, "vectorString": "AV:N/AC:L"}, "baseSeverity": "LOW"}]
        }"#,
    );
    let r = parse_nvd_response(&body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, Some(9.3));
    assert_eq!(r.cvss_vector.as_deref(), Some("CVSS:4.0/AV:N"));
    assert_eq!(r.severity, Severity::Critical);
}

#[test]
fn nvd_empty_v40_array_falls_back_to_v31() {
    let body = nvd_payload(
        r#"{
            "cvssMetricV40": [],
            "cvssMetricV31": [{"cvssData": {"baseScore": 8.1, "vectorString": "CVSS:3.1/AV:N", "baseSeverity": "HIGH"}}],
            "cvssMetricV2": [{"cvssData": {"baseScore": 4.0, "vectorString": "AV:N"}, "baseSeverity": "MEDIUM"}]
        }"#,
    );
    let r = parse_nvd_response(&body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, Some(8.1));
    assert_eq!(r.cvss_vector.as_deref(), Some("CVSS:3.1/AV:N"));
    assert_eq!(r.severity, Severity::High);
}

#[test]
fn nvd_empty_v40_and_v31_falls_back_to_v30() {
    let body = nvd_payload(
        r#"{
            "cvssMetricV40": [],
            "cvssMetricV31": [],
            "cvssMetricV30": [{"cvssData": {"baseScore": 6.5, "vectorString": "CVSS:3.0/AV:L", "baseSeverity": "MEDIUM"}}]
        }"#,
    );
    let r = parse_nvd_response(&body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, Some(6.5));
    assert_eq!(r.cvss_vector.as_deref(), Some("CVSS:3.0/AV:L"));
    assert_eq!(r.severity, Severity::Medium);
}

#[test]
fn nvd_empty_v40_v31_v30_falls_back_to_v2() {
    let body = nvd_payload(
        r#"{
            "cvssMetricV40": [],
            "cvssMetricV31": [],
            "cvssMetricV30": [],
            "cvssMetricV2": [{"cvssData": {"baseScore": 4.3, "vectorString": "AV:N/AC:M"}, "baseSeverity": "MEDIUM"}]
        }"#,
    );
    let r = parse_nvd_response(&body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, Some(4.3));
    assert_eq!(r.cvss_vector.as_deref(), Some("AV:N/AC:M"));
    assert_eq!(r.severity, Severity::Medium);
}

#[test]
fn nvd_all_empty_metric_arrays_yield_none_and_unknown() {
    let body = nvd_payload(
        r#"{
            "cvssMetricV40": [],
            "cvssMetricV31": [],
            "cvssMetricV30": [],
            "cvssMetricV2": []
        }"#,
    );
    let r = parse_nvd_response(&body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, None);
    assert_eq!(r.cvss_vector, None);
    assert_eq!(r.severity, Severity::Unknown);
}

#[test]
fn nvd_missing_metrics_key_is_handled() {
    let body = r#"{"vulnerabilities":[{"cve":{"id":"CVE-2026-1001"}}]}"#;
    let r = parse_nvd_response(body).expect("parse").pop().expect("one");
    assert_eq!(r.id, "CVE-2026-1001");
    assert_eq!(r.cvss_score, None);
    assert_eq!(r.severity, Severity::Unknown);
}

#[test]
fn nvd_accepts_string_base_score() {
    let body = nvd_payload(
        r#"{"cvssMetricV31":[{"cvssData":{"baseScore":"7.8","vectorString":"CVSS:3.1/AV:L"}}]}"#,
    );
    let r = parse_nvd_response(&body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, Some(7.8));
    assert_eq!(r.severity, Severity::High);
}

#[test]
fn nvd_missing_vulnerabilities_returns_empty_vec() {
    assert!(parse_nvd_response("{}").expect("parse").is_empty());
    assert!(
        parse_nvd_response(r#"{"vulnerabilities":null}"#)
            .expect("parse")
            .is_empty()
    );
}

#[test]
fn nvd_skips_entries_missing_cve_or_id() {
    let body = r#"{"vulnerabilities":[{},{"cve":{}},{"cve":{"id":"CVE-2026-1002"}}]}"#;
    let out = parse_nvd_response(body).expect("parse");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].id, "CVE-2026-1002");
}

#[test]
fn nvd_rejects_malformed_json() {
    assert!(parse_nvd_response("{bad").is_err());
    assert!(parse_nvd_response("").is_err());
}

#[test]
fn nvd_falls_back_to_first_non_english_description() {
    let body = r#"{"vulnerabilities":[{"cve":{
        "id":"CVE-2026-1003",
        "descriptions":[{"lang":"es","value":"Vulnerabilidad de prueba"}]
    }}]}"#;
    let r = parse_nvd_response(body).expect("parse").pop().expect("one");
    assert_eq!(r.summary.as_deref(), Some("Vulnerabilidad de prueba"));
}

#[test]
fn nvd_deduplicates_cwe_ids_and_ignores_non_cwe() {
    let body = r#"{"vulnerabilities":[{"cve":{
        "id":"CVE-2026-1004",
        "weaknesses":[
            {"description":[{"value":"CWE-79"},{"value":"NVD-CWE-noinfo"}]},
            {"description":[{"value":"CWE-79"},{"value":"CWE-89"}]}
        ]
    }}]}"#;
    let r = parse_nvd_response(body).expect("parse").pop().expect("one");
    assert_eq!(r.cwe_ids, vec!["CWE-79", "CWE-89"]);
}

// ===========================================================================
// 2. vuln: GHSA cvss_severities fallback matrix
// ===========================================================================

#[test]
fn ghsa_legacy_cvss_present_takes_precedence() {
    let body = r#"{
        "ghsa_id": "GHSA-aaaa-bbbb-cccc",
        "severity": "high",
        "cvss": {"score": 7.5, "vector_string": "CVSS:3.1/AV:N"},
        "cvss_severities": {
            "cvss_v4": {"score": 9.1, "vector_string": "CVSS:4.0/AV:N"}
        }
    }"#;
    let r = parse_ghsa_advisories(body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, Some(7.5));
    assert_eq!(r.cvss_vector.as_deref(), Some("CVSS:3.1/AV:N"));
}

#[test]
fn ghsa_null_legacy_cvss_falls_back_to_cvss_v4() {
    let body = r#"{
        "ghsa_id": "GHSA-1111-2222-3333",
        "cvss": {"score": null, "vector_string": null},
        "cvss_severities": {
            "cvss_v4": {"score": 9.2, "vector_string": "CVSS:4.0/AV:N/AC:L"},
            "cvss_v3": {"score": 7.0, "vector_string": "CVSS:3.1/AV:N"}
        }
    }"#;
    let r = parse_ghsa_advisories(body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, Some(9.2));
    assert_eq!(r.cvss_vector.as_deref(), Some("CVSS:4.0/AV:N/AC:L"));
    assert_eq!(r.severity, Severity::Critical);
}

#[test]
fn ghsa_null_cvss_v4_falls_back_to_cvss_v3() {
    let body = r#"{
        "ghsa_id": "GHSA-4444-5555-6666",
        "cvss": {"score": null, "vector_string": ""},
        "cvss_severities": {
            "cvss_v4": {"score": null, "vector_string": null},
            "cvss_v3": {"score": 5.5, "vector_string": "CVSS:3.1/AV:L"}
        }
    }"#;
    let r = parse_ghsa_advisories(body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, Some(5.5));
    assert_eq!(r.cvss_vector.as_deref(), Some("CVSS:3.1/AV:L"));
    assert_eq!(r.severity, Severity::Medium);
}

#[test]
fn ghsa_merges_v4_score_with_v3_vector_when_v4_vector_empty() {
    let body = r#"{
        "ghsa_id": "GHSA-7777-8888-9999",
        "cvss_severities": {
            "cvss_v4": {"score": 8.4, "vector_string": "   "},
            "cvss_v3": {"score": 7.2, "vector_string": "CVSS:3.1/AV:N/AC:L"}
        }
    }"#;
    let r = parse_ghsa_advisories(body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, Some(8.4));
    assert_eq!(r.cvss_vector.as_deref(), Some("CVSS:3.1/AV:N/AC:L"));
}

#[test]
fn ghsa_all_null_cvss_yields_none() {
    let body = r#"{
        "ghsa_id": "GHSA-0000-0000-0000",
        "cvss": {"score": null, "vector_string": null},
        "cvss_severities": {"cvss_v4": null, "cvss_v3": null}
    }"#;
    let r = parse_ghsa_advisories(body)
        .expect("parse")
        .pop()
        .expect("one");
    assert_eq!(r.cvss_score, None);
    assert_eq!(r.cvss_vector, None);
    assert_eq!(r.severity, Severity::Unknown);
}

#[test]
fn ghsa_array_root_skips_missing_ghsa_id_and_dedups_packages() {
    let body = r#"[
        {"summary": "no id"},
        {
            "ghsa_id": "GHSA-abcd-1234-efgh",
            "vulnerabilities": [
                {"package": {"ecosystem": "rust", "name": "serde"}},
                {"package": {"ecosystem": "rust", "name": "serde"}},
                {"package": {"ecosystem": "", "name": "standalone"}}
            ]
        }
    ]"#;
    let out = parse_ghsa_advisories(body).expect("parse");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].affected_packages, vec!["rust:serde", "standalone"]);
}

#[test]
fn ghsa_non_object_non_array_returns_empty() {
    assert!(parse_ghsa_advisories("null").expect("parse").is_empty());
    assert!(parse_ghsa_advisories("42").expect("parse").is_empty());
    assert!(parse_ghsa_advisories(r#""str""#).expect("parse").is_empty());
}

#[test]
fn ghsa_malformed_json_errors() {
    assert!(parse_ghsa_advisories("{unterminated").is_err());
}

// ===========================================================================
// 3. vuln: serde-sarif 2.1.0 roundtrip matrix
// ===========================================================================

#[test]
fn sarif_empty_reports_produces_valid_empty_run() {
    let json = vulns_to_sarif_json(&[], "bs", "0.5.0").expect("serialize");
    let parsed: serde_sarif::sarif::Sarif = serde_json::from_str(&json).expect("roundtrip");
    assert_eq!(parsed.runs.len(), 1);
    assert_eq!(parsed.runs[0].results.as_ref().map(Vec::len), Some(0));
    assert_eq!(
        parsed.runs[0].tool.driver.rules.as_ref().map(Vec::len),
        Some(0)
    );
}

#[test]
fn sarif_maps_all_severities_to_expected_result_levels() {
    let cases = [
        (Severity::Critical, "error"),
        (Severity::High, "error"),
        (Severity::Medium, "warning"),
        (Severity::Low, "note"),
        (Severity::Info, "note"),
        (Severity::Unknown, "note"),
    ];
    for (sev, expected) in cases {
        let mut r = VulnReport::new(format!("CVE-2026-{}", sev.as_str()), VulnSource::Nvd);
        r.severity = sev;
        let doc = vulns_to_sarif(&[r], "bs", "0.5.0");
        let level_json = serde_json::to_value(
            doc.runs[0].results.as_ref().expect("results")[0]
                .level
                .as_ref()
                .expect("level"),
        )
        .expect("level json");
        assert_eq!(level_json.as_str(), Some(expected), "severity {sev}");
    }
}

#[test]
fn sarif_deduplicates_rules_for_duplicate_report_ids_while_keeping_results() {
    let r1 = VulnReport::new("CVE-2026-9999", VulnSource::Nvd);
    let r2 = VulnReport::new("CVE-2026-9999", VulnSource::Osv);
    let json = vulns_to_sarif_json(&[r1, r2], "bs", "0.5.0").expect("serialize");
    let parsed: serde_sarif::sarif::Sarif = serde_json::from_str(&json).expect("roundtrip");
    assert_eq!(
        parsed.runs[0].tool.driver.rules.as_ref().map(Vec::len),
        Some(1)
    );
    assert_eq!(parsed.runs[0].results.as_ref().map(Vec::len), Some(2));
}

#[test]
fn sarif_roundtrips_special_characters_unicode_and_metadata() {
    let mut r = VulnReport::new("CVE-2026-7777", VulnSource::CisaKev);
    r.title = Some("Quote \"test\" & <script>alert(1)</script> — 日本語".to_owned());
    r.summary = Some("Line 1\nLine 2\\path\t\"quoted\" 🦀".to_owned());
    r.remediation = Some("Upgrade to >= 1.2.3 & verify checksum.".to_owned());
    r.severity = Severity::Critical;
    r.cvss_score = Some(9.8);
    r.cwe_ids = vec!["CWE-79".to_owned()];
    r.affected_packages = vec!["cargo:example".to_owned()];
    r.references = vec!["https://example.com/advisory".to_owned()];
    r.epss = Some(EpssScore {
        score: 0.91,
        percentile: 0.99,
        date: Some("2026-12-01".to_owned()),
    });
    r.kev = Some(KevInfo {
        date_added: Some("2026-12-01".to_owned()),
        due_date: None,
        known_ransomware_campaign_use: Some("Known".to_owned()),
        required_action: None,
        vendor_project: None,
        product: None,
    });

    let json = vulns_to_sarif_json(&[r], "bs", "0.5.0").expect("serialize");
    let parsed: serde_sarif::sarif::Sarif = serde_json::from_str(&json).expect("roundtrip");
    let res = &parsed.runs[0].results.as_ref().expect("results")[0];
    assert_eq!(res.rule_id.as_deref(), Some("CVE-2026-7777"));
    assert_eq!(
        res.message.text.as_deref(),
        Some("Line 1\nLine 2\\path\t\"quoted\" 🦀")
    );
    let locs = res.locations.as_ref().expect("locations");
    assert_eq!(locs.len(), 1);
    assert_eq!(
        locs[0].logical_locations.as_ref().expect("logical")[0]
            .name
            .as_deref(),
        Some("cargo:example")
    );
}

#[test]
fn sarif_omits_non_finite_cvss_and_epss_scores() {
    let mut r = VulnReport::new("CVE-2026-8888", VulnSource::Nvd);
    r.cvss_score = Some(f32::NAN);
    r.epss = Some(EpssScore {
        score: f64::INFINITY,
        percentile: 0.5,
        date: None,
    });
    let json = vulns_to_sarif_json(&[r], "bs", "0.5.0").expect("serialize");
    let v: serde_json::Value = serde_json::from_str(&json).expect("json");
    let props = &v["runs"][0]["results"][0]["properties"];
    assert!(props.get("cvss_score").is_none());
    assert!(props.get("epss_score").is_none());
}

// ===========================================================================
// 4. sites: maigret runtime loader fault matrix
// ===========================================================================

#[test]
fn maigret_rejects_malformed_and_wrong_shape_json() {
    for bad in [
        "",
        "   ",
        "{bad",
        "[]",
        "{}",
        r#"{"sites":[]}"#,
        r#"{"sites":null}"#,
    ] {
        assert!(SiteRegistry::from_maigret_json(bad).is_err(), "bad: {bad}");
    }
}

#[test]
fn maigret_empty_sites_object_is_valid_empty_registry() {
    let reg = SiteRegistry::from_maigret_json(r#"{"sites":{}}"#).expect("empty ok");
    assert!(reg.is_empty());
    assert_eq!(reg.len(), 0);
}

#[test]
fn maigret_skips_missing_and_empty_urls() {
    let json = r#"{"sites":{
        "Missing": {},
        "Empty": {"url": ""},
        "Whitespace": {"url": "   \t  "}
    }}"#;
    let reg = SiteRegistry::from_maigret_json(json).expect("parse");
    assert!(reg.is_empty());
}

#[test]
fn maigret_skips_non_http_schemes() {
    let json = r#"{"sites":{
        "Ftp": {"url": "ftp://example.com/{username}"},
        "Js": {"url": "javascript:alert('{username}')"},
        "File": {"url": "file:///etc/{username}"},
        "Data": {"url": "data:text/html,{username}"},
        "Ws": {"url": "wss://example.com/{username}"}
    }}"#;
    let reg = SiteRegistry::from_maigret_json(json).expect("parse");
    assert!(reg.is_empty());
}

#[test]
fn maigret_skips_lookaround_and_invalid_regex_rules() {
    let json = r#"{"sites":{
        "PosLookahead": {"url": "https://a.test/{username}", "regexCheck": "^(?=.*[a-z]).+$"},
        "NegLookahead": {"url": "https://b.test/{username}", "regexCheck": "^(?!admin).+$"},
        "PosLookbehind": {"url": "https://c.test/{username}", "regexCheck": "(?<=foo)bar"},
        "NegLookbehind": {"url": "https://d.test/{username}", "regexCheck": "(?<!foo)bar"},
        "Unclosed": {"url": "https://e.test/{username}", "regexCheck": "[unclosed"},
        "Valid": {"url": "https://ok.test/{username}", "regexCheck": "^[a-z0-9_]+$"}
    }}"#;
    let reg = SiteRegistry::from_maigret_json(json).expect("parse");
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.rules()[0].signature.name, "Valid");
    assert!(reg.rules()[0].accepts_handle("user_1"));
    assert!(!reg.rules()[0].accepts_handle("User!"));
}

#[test]
fn maigret_ignores_non_http_url_probe_while_keeping_site() {
    let json = r#"{"sites":{
        "Site": {
            "url": "https://ok.test/@{username}",
            "urlProbe": "javascript:alert(1)"
        }
    }}"#;
    let reg = SiteRegistry::from_maigret_json(json).expect("parse");
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.rules()[0].probe_url("alice"), "https://ok.test/@alice");
}

#[test]
fn maigret_skips_disabled_and_defaults_empty_tags_to_other() {
    let json = r#"{"sites":{
        "Off": {"url": "https://off.test/{username}", "disabled": true},
        "NoTag": {"url": "https://notag.test/{username}", "tags": ["  ", ""]}
    }}"#;
    let reg = SiteRegistry::from_maigret_json(json).expect("parse");
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.rules()[0].signature.category, "other");
}

#[test]
fn maigret_bounded_respects_zero_one_and_over_length() {
    let json = r#"{"sites":{
        "A": {"url": "https://a.test/{username}"},
        "B": {"url": "https://b.test/{username}"}
    }}"#;
    assert_eq!(
        SiteRegistry::from_maigret_json_bounded(json, 0)
            .expect("0")
            .len(),
        0
    );
    assert_eq!(
        SiteRegistry::from_maigret_json_bounded(json, 1)
            .expect("1")
            .len(),
        1
    );
    assert_eq!(
        SiteRegistry::from_maigret_json_bounded(json, 99)
            .expect("99")
            .len(),
        2
    );
}

#[test]
fn maigret_auto_handles_utf8_bom() {
    let json = "\u{feff}{\"sites\":{\"BomSite\":{\"url\":\"https://bom.test/{username}\"}}}";
    let reg = SiteRegistry::from_json_auto(json).expect("bom ok");
    assert_eq!(reg.len(), 1);
    let (status, _) =
        SiteRegistry::evaluate_response(&reg.rules()[0], 200, "https://bom.test/u", "ok");
    assert_eq!(status, HandleStatus::Found);
}

#[test]
fn maigret_rejects_oversized_payload_cap() {
    let oversized = " ".repeat(MAX_RUNTIME_RULES_BYTES + 1);
    let err = SiteRegistry::from_maigret_json(&oversized).expect_err("must reject >32 MiB");
    assert!(err.to_string().contains("exceeds"));
}

// ===========================================================================
// 5. ioc: detect-secrets rules + allowlist pragmas + lemmeknow classifiers
// ===========================================================================

#[test]
fn detect_secrets_matches_gitlab_token_prefixes_and_masks() {
    for prefix in ["glpat-", "gldt-", "glft-", "glsoat-", "glrt-"] {
        let token = format!("{prefix}{}", "AbCdEf0123_-".repeat(2));
        let findings = detect_secrets_in_text(&format!("GITLAB_TOKEN={token}"));
        assert_eq!(findings.len(), 1, "prefix {prefix}");
        assert_eq!(findings[0].rule_id, "gitlab_token");
        assert!(findings[0].masked_prefix.ends_with("***"));
        assert!(!findings[0].message.contains(&token));
    }
}

#[test]
fn detect_secrets_gitlab_short_token_not_flagged() {
    let token = "glpat-short123";
    assert!(detect_secrets_in_text(token).is_empty());
}

#[test]
fn detect_secrets_matches_pypi_prod_and_test_tokens() {
    for mid in ["IcHlwaS5vcmc", "NdGVzdC5weXBpLm9yZw"] {
        let token = format!("pypi-AgE{mid}{}", "A".repeat(72));
        let findings = detect_secrets_in_text(&format!("password = {token}"));
        assert_eq!(findings.len(), 1, "pypi mid {mid}");
        assert_eq!(findings[0].rule_id, "pypi_token");
        assert!(!findings[0].message.contains(&token));
    }
}

#[test]
fn detect_secrets_pypi_short_token_not_flagged() {
    let token = format!("pypi-AgEIcHlwaS5vcmc{}", "A".repeat(20));
    assert!(detect_secrets_in_text(&token).is_empty());
}

#[test]
fn detect_secrets_matches_sendgrid_api_key_and_rejects_short() {
    let sg = format!("SG.{}.{}", "a".repeat(22), "b".repeat(43));
    let findings = detect_secrets_in_text(&format!("SENDGRID={sg}"));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule_id, "sendgrid_api_key");
    assert!(!findings[0].message.contains(&sg));

    let bad = format!("SG.{}.{}", "a".repeat(21), "b".repeat(43));
    assert!(detect_secrets_in_text(&bad).is_empty());
}

#[test]
fn detect_secrets_matches_azure_storage_key_and_rejects_short() {
    let az = format!("AccountKey={}", "A".repeat(88));
    let findings = detect_secrets_in_text(&format!("DefaultEndpointsProtocol=https;{az}"));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule_id, "azure_storage_key");
    assert!(!findings[0].message.contains(&az));

    let bad = format!("AccountKey={}", "A".repeat(40));
    assert!(detect_secrets_in_text(&bad).is_empty());
}

#[test]
fn detect_secrets_matches_npm_auth_token_npm_and_uuid_forms() {
    let npm_tok = format!("npm_{}", "a".repeat(36));
    let line1 = format!("//registry.npmjs.org/:_authToken={npm_tok}");
    let f1 = detect_secrets_in_text(&line1);
    assert_eq!(f1.len(), 1);
    assert_eq!(f1[0].rule_id, "npm_auth_token");
    assert!(!f1[0].message.contains(&npm_tok));

    let uuid = "12345678-1234-1234-1234-1234567890ab";
    let line2 = format!("//npm.pkg.github.com/:_authToken= {uuid}");
    let f2 = detect_secrets_in_text(&line2);
    assert_eq!(f2.len(), 1);
    assert_eq!(f2[0].rule_id, "npm_auth_token");
    assert!(!f2[0].message.contains(uuid));
}

#[test]
fn detect_secrets_matches_private_key_headers() {
    for kind in ["", "RSA ", "EC ", "OPENSSH ", "DSA ", "ENCRYPTED "] {
        let header = format!("-----BEGIN {kind}PRIVATE KEY-----");
        let findings = detect_secrets_in_text(&header);
        assert_eq!(findings.len(), 1, "kind {kind}");
        assert_eq!(findings[0].rule_id, "private_key_header");
    }
}

#[test]
fn detect_secrets_inline_allowlist_pragma_all_comment_styles() {
    let aws = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    for comment in [
        "# pragma: allowlist secret",
        "// pragma: allowlist secret",
        "/* pragma: allowlist secret */",
        "-- pragma: allowlist secret",
        "<!-- pragma: allowlist secret -->",
        "# pragma: whitelist secret",
    ] {
        let line = format!("key = \"{aws}\" {comment}");
        assert!(
            detect_secrets_in_text(&line).is_empty(),
            "should allowlist: {comment}"
        );
    }
}

#[test]
fn detect_secrets_nextline_pragma_suppresses_only_immediate_next_line() {
    let aws = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    let text = format!("# pragma: allowlist nextline secret\nkey1 = \"{aws}\"\nkey2 = \"{aws}\"\n");
    let findings = detect_secrets_in_text(&text);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 3);
}

#[test]
fn detect_secrets_nextline_pragma_rejects_non_anchored_smuggling() {
    let aws = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    let text = format!("let x = 1; // pragma: allowlist nextline secret\nkey = \"{aws}\"\n");
    let findings = detect_secrets_in_text(&text);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 2);
}

#[test]
fn detect_secrets_baseline_allowlist_exact_prefix_and_rule_scoped() {
    let aws = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    let gh = ["ghp_", &"b".repeat(36)].concat();
    let text = format!("A={aws}\nG={gh}\n");

    let by_prefix = detect_secrets_with_allowlist(&text, &["AKIA***"]);
    assert_eq!(by_prefix.len(), 1);
    assert_eq!(by_prefix[0].rule_id, "github_pat_classic");

    let by_rule = detect_secrets_with_allowlist(&text, &["github_pat_classic:ghp_***"]);
    assert_eq!(by_rule.len(), 1);
    assert_eq!(by_rule[0].rule_id, "aws_access_key_id");

    let wrong_rule = detect_secrets_with_allowlist(&text, &["slack_token:AKIA***"]);
    assert_eq!(wrong_rule.len(), 2);
}

#[test]
fn classify_identifier_euvd_valid_and_invalid() {
    let ok = classify_identifier("euvd-2025-12345");
    assert_eq!(ok.kind, IdentifierKind::Euvd);
    assert_eq!(ok.normalized, "EUVD-2025-12345");

    for bad in [
        "EUVD-25-1234",
        "EUVD-2025-123",
        "EUVD-ABCD-1234",
        "EUVD-2025-",
    ] {
        assert_ne!(
            classify_identifier(bad).kind,
            IdentifierKind::Euvd,
            "bad: {bad}"
        );
    }
}

#[test]
fn classify_identifier_jwt_valid_and_invalid() {
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
    assert_eq!(classify_identifier(jwt).kind, IdentifierKind::Jwt);

    for bad in [
        "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0", // 2 parts
        "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.sig1234567890.extra", // 4 parts
        "abc123456789.eyJzdWIiOiIxMjM0In0.SflKxwRJSMeKKF2", // bad header prefix
        "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.short", // short sig
        "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.bad!sig!12345", // non-b64url
    ] {
        assert_ne!(
            classify_identifier(bad).kind,
            IdentifierKind::Jwt,
            "bad: {bad}"
        );
    }
}

#[test]
fn classify_identifier_mac_address_valid_and_invalid() {
    let colon = classify_identifier("AA:BB:CC:DD:EE:FF");
    assert_eq!(colon.kind, IdentifierKind::MacAddress);
    assert_eq!(colon.normalized, "aa:bb:cc:dd:ee:ff");

    let hyphen = classify_identifier("00-1A-2B-3C-4D-5E");
    assert_eq!(hyphen.kind, IdentifierKind::MacAddress);
    assert_eq!(hyphen.normalized, "00:1a:2b:3c:4d:5e");

    for bad in [
        "AA:BB-CC:DD:EE:FF", // mixed separator
        "AA:BB:CC:DD:EE",    // too short
        "AA:BB:CC:DD:EE:GG", // non-hex
        "AA.BB.CC.DD.EE.FF", // wrong separator
    ] {
        assert_ne!(
            classify_identifier(bad).kind,
            IdentifierKind::MacAddress,
            "bad: {bad}"
        );
    }
}

#[test]
fn classify_identifier_hashes_all_lengths_and_wrong_length() {
    assert_eq!(
        classify_identifier(&"a".repeat(32)).kind,
        IdentifierKind::Md5
    );
    assert_eq!(
        classify_identifier(&"b".repeat(40)).kind,
        IdentifierKind::Sha1
    );
    assert_eq!(
        classify_identifier(&"c".repeat(64)).kind,
        IdentifierKind::Sha256
    );
    assert_eq!(
        classify_identifier(&"d".repeat(128)).kind,
        IdentifierKind::Sha512
    );
    assert_eq!(
        classify_identifier(&"e".repeat(48)).kind,
        IdentifierKind::Unknown
    );
}

#[test]
fn classify_identifier_ip_domain_url_email_cve_ghsa_cwe_asn_uuid_lei() {
    assert_eq!(
        classify_identifier("198.51.100.1").kind,
        IdentifierKind::Ipv4
    );
    assert_eq!(
        classify_identifier("198[.]51[.]100[.]1").kind,
        IdentifierKind::Ipv4
    );
    assert_eq!(
        classify_identifier("[2001:db8::1]").kind,
        IdentifierKind::Ipv6
    );
    assert_eq!(
        classify_identifier("example.org").kind,
        IdentifierKind::Domain
    );
    assert_eq!(
        classify_identifier("evil[.]example").kind,
        IdentifierKind::Domain
    );
    assert_eq!(
        classify_identifier("hxxps://example.org/p").kind,
        IdentifierKind::Url
    );
    assert_eq!(
        classify_identifier("alice@EXAMPLE.ORG").kind,
        IdentifierKind::Email
    );
    assert_eq!(
        classify_identifier("cve-2026-1234").kind,
        IdentifierKind::Cve
    );
    assert_eq!(
        classify_identifier("ghsa-1234-5678-abcd").kind,
        IdentifierKind::Ghsa
    );
    assert_eq!(classify_identifier("cwe-79").kind, IdentifierKind::Cwe);
    assert_eq!(classify_identifier("as13335").kind, IdentifierKind::Asn);
    assert_eq!(
        classify_identifier("550e8400-e29b-41d4-a716-446655440000").kind,
        IdentifierKind::Uuid
    );
    assert_eq!(
        classify_identifier("5493001KJTIIGC8Y1R12").kind,
        IdentifierKind::Lei
    );
    assert_eq!(classify_identifier("").kind, IdentifierKind::Unknown);
    assert_eq!(classify_identifier("   ").kind, IdentifierKind::Unknown);
    assert_eq!(classify_identifier("AS0").kind, IdentifierKind::Unknown);
}

// ===========================================================================
// 6. site_check: ClearURLs integration, benign URLs, host & DNSSEC guards
// ===========================================================================

#[test]
fn site_check_extract_tracking_keys_filters_complex_regexes() {
    let raw = r#"{
        "providers": {
            "p1": {"rules": ["pk_.*", "utm_id", "(a+)+$", "FOO-BAR", "", "a.*b"]},
            "p2": {"rules": ["ref_src", "PK_.*"]}
        }
    }"#;
    let keys = extract_tracking_keys_from_clearurls_json(raw).expect("parse");
    assert_eq!(keys, vec!["foo-bar", "pk_*", "ref_src", "utm_id"]);
}

#[test]
fn site_check_extract_tracking_keys_handles_missing_providers_and_bad_json() {
    assert!(
        extract_tracking_keys_from_clearurls_json("{}")
            .expect("empty ok")
            .is_empty()
    );
    assert!(extract_tracking_keys_from_clearurls_json("{bad").is_err());
}

#[test]
fn site_check_clean_audited_url_preserves_benign_url() {
    let url = "https://docs.rs/tokio/latest/tokio/task/index.html?search=spawn";
    assert_eq!(clean_audited_url(url).as_deref(), Some(url));
    assert_eq!(
        clean_audited_url_with_rules(url, &["pk_*"]).as_deref(),
        Some(url)
    );
}

#[test]
fn site_check_clean_audited_url_strips_tracking_and_rejects_bad_urls() {
    assert_eq!(
        clean_audited_url_with_rules(
            "https://example.com/p/?id=1&utm_source=x&pk_kwd=abc&custom=2#frag",
            &["pk_*", "custom"]
        )
        .as_deref(),
        Some("https://example.com/p?id=1")
    );
    assert_eq!(clean_audited_url("javascript:alert(1)"), None);
    assert_eq!(clean_audited_url("https://./p?utm_source=x"), None);
    assert_eq!(clean_audited_url_with_rules("https://./p", &["x"]), None);
}

#[test]
fn site_check_is_valid_site_host_accepts_public_and_rejects_local() {
    for good in [
        "example.com",
        "sub.example.org.",
        "xn--bcher-kva.xn--p1ai",
        "93.184.216.34",
    ] {
        assert!(is_valid_site_host(good), "expected valid: {good}");
    }
    for bad in [
        "",
        "localhost",
        "intranet",
        "foo.local",
        "foo.localhost",
        "foo.internal",
        "foo.invalid",
        "127.0.0.1",
        "10.0.0.1",
        "192.168.1.1",
        "198.51.100.1", // RFC 5737 TEST-NET-2 (non-public)
        "example.com/path",
        "example.com:443",
        "-bad.example.com",
    ] {
        assert!(!is_valid_site_host(bad), "expected invalid: {bad}");
    }
}

#[test]
fn site_check_is_dnssec_validated_requires_noerror_ad_and_answers() {
    let answer = DohAnswer {
        name: "example.com.".to_owned(),
        record_type: 1,
        ttl: 60,
        data: "93.184.216.34".to_owned(),
    };
    assert!(is_dnssec_validated(&DohResponse {
        status: 0,
        ad: true,
        answer: vec![answer.clone()],
    }));
    assert!(!is_dnssec_validated(&DohResponse {
        status: 0,
        ad: false,
        answer: vec![answer.clone()],
    }));
    assert!(!is_dnssec_validated(&DohResponse {
        status: 3, // NXDOMAIN
        ad: true,
        answer: vec![answer],
    }));
    assert!(!is_dnssec_validated(&DohResponse {
        status: 0,
        ad: true,
        answer: Vec::new(),
    }));
}

// ===========================================================================
// 7. Additional vuln parsers: OSV, CISA KEV, EPSS, Shodan CVEDB, EUVD, SBOM
// ===========================================================================

use std::collections::BTreeMap;

use bs_osint::ioc::{
    IocEntry, IocType, IocWindow, filter_iocs, match_hash, match_ip, match_url, normalize_ioc_hash,
    normalize_ioc_ip, normalize_ioc_url, parse_tweetfeed_body, parse_tweetfeed_csv,
    parse_tweetfeed_json, tweetfeed_url,
};
use bs_osint::sec::site_check::{
    AdvisoryGroup, AdvisoryItem, AdvisoryLevel, HeaderGrade, TlsCertSummary,
    evaluate_security_headers, evaluate_tls_cert, parse_doh_response, parse_tls_cert_json,
};
use bs_osint::sec::vuln::{
    extract_sbom_components, parse_cisa_kev, parse_enisa_euvd_response, parse_epss_response,
    parse_osv_vuln, parse_shodan_cvedb_response,
};

#[test]
fn osv_rejects_malformed_json() {
    assert!(parse_osv_vuln("{bad").is_err());
    assert!(parse_osv_vuln("").is_err());
}

#[test]
fn osv_rejects_missing_id_field() {
    assert!(parse_osv_vuln(r#"{"summary":"no id"}"#).is_err());
}

#[test]
fn osv_parses_minimal_valid_advisory() {
    let r = parse_osv_vuln(r#"{"id":"RUSTSEC-2026-0001","summary":"Demo"}"#).expect("parse");
    assert_eq!(r.id, "RUSTSEC-2026-0001");
    assert_eq!(r.title.as_deref(), Some("Demo"));
    assert_eq!(r.summary.as_deref(), Some("Demo"));
}

#[test]
fn osv_deduplicates_affected_packages_and_extracts_cwe() {
    let body = r#"{
        "id": "GHSA-aaaa-1111-2222",
        "aliases": ["cve-2026-1111"],
        "database_specific": {"severity": "MODERATE", "cwe_ids": ["CWE-79"]},
        "affected": [
            {"package": {"ecosystem": "crates.io", "name": "demo"}},
            {"package": {"ecosystem": "crates.io", "name": "demo"}},
            {"package": {"ecosystem": "", "name": "bare"}}
        ]
    }"#;
    let r = parse_osv_vuln(body).expect("parse");
    assert_eq!(r.severity, Severity::Medium);
    assert_eq!(r.aliases, vec!["CVE-2026-1111"]);
    assert_eq!(r.cwe_ids, vec!["CWE-79"]);
    assert_eq!(r.affected_packages, vec!["crates.io:demo", "bare"]);
}

#[test]
fn cisa_kev_rejects_malformed_json() {
    assert!(parse_cisa_kev("{bad").is_err());
}

#[test]
fn cisa_kev_missing_vulnerabilities_returns_empty() {
    assert!(parse_cisa_kev("{}").expect("parse").is_empty());
}

#[test]
fn cisa_kev_skips_entries_missing_cve_id() {
    let body =
        r#"{"vulnerabilities":[{},{"cveID":"CVE-2026-2222","vulnerabilityName":"KEV Bug"}]}"#;
    let out = parse_cisa_kev(body).expect("parse");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].severity, Severity::High);
    assert!(out[0].kev.is_some());
}

#[test]
fn epss_rejects_malformed_json() {
    assert!(parse_epss_response("{bad").is_err());
}

#[test]
fn epss_missing_data_returns_empty_map() {
    assert!(parse_epss_response("{}").expect("parse").is_empty());
}

#[test]
fn epss_parses_string_and_numeric_scores() {
    let body = r#"{"data":[
        {"cve":"cve-2026-0001","epss":"0.75","percentile":"0.95","date":"2026-12-01"},
        {"cve":"CVE-2026-0002","epss":0.12,"percentile":0.40}
    ]}"#;
    let map = parse_epss_response(body).expect("parse");
    assert_eq!(map.len(), 2);
    assert_eq!(map["CVE-2026-0001"].score, 0.75);
    assert_eq!(map["CVE-2026-0002"].percentile, 0.40);
}

#[test]
fn shodan_cvedb_rejects_malformed_and_missing_cve_id() {
    assert!(parse_shodan_cvedb_response("{bad").is_err());
    assert!(parse_shodan_cvedb_response(r#"{"summary":"x"}"#).is_err());
}

#[test]
fn shodan_cvedb_parses_kev_bool_and_epss() {
    let body = r#"{
        "cve_id": "CVE-2026-3333",
        "cvss_v3": 9.1,
        "epss": 0.88,
        "ranking_epss": 0.99,
        "kev": true,
        "ransomware_campaign": true
    }"#;
    let r = parse_shodan_cvedb_response(body).expect("parse");
    assert_eq!(r.severity, Severity::Critical);
    assert!(r.epss.is_some());
    assert_eq!(
        r.kev
            .and_then(|k| k.known_ransomware_campaign_use)
            .as_deref(),
        Some("Known")
    );
}

#[test]
fn enisa_euvd_handles_object_array_items_and_bad_json() {
    assert!(parse_enisa_euvd_response("{bad").is_err());
    assert!(parse_enisa_euvd_response("null").expect("parse").is_empty());
    let single =
        parse_enisa_euvd_response(r#"{"id":"EUVD-2026-0001","baseScore":7.2}"#).expect("s");
    assert_eq!(single.len(), 1);
    let arr = parse_enisa_euvd_response(r#"[{"enisaId":"EUVD-2026-0002"}]"#).expect("a");
    assert_eq!(arr.len(), 1);
    let items = parse_enisa_euvd_response(r#"{"items":[{"id":"EUVD-2026-0003"}]}"#).expect("i");
    assert_eq!(items.len(), 1);
}

#[test]
fn sbom_extract_rejects_malformed_and_unknown_format() {
    assert!(extract_sbom_components("{bad").is_err());
    assert!(extract_sbom_components(r#"{"foo":"bar"}"#).is_err());
}

#[test]
fn sbom_extract_cyclonedx_nested_and_deduped() {
    let body = r#"{
        "bomFormat": "CycloneDX",
        "components": [
            {
                "name": "serde",
                "version": "1.0.0",
                "purl": "pkg:cargo/serde@1.0.0",
                "components": [
                    {"name": "serde", "version": "1.0.0", "purl": "pkg:cargo/serde@1.0.0"},
                    {"name": "syn", "version": "2.0.0", "purl": "pkg:cargo/syn@2.0.0"}
                ]
            }
        ]
    }"#;
    let comps = extract_sbom_components(body).expect("parse");
    assert_eq!(comps.len(), 2);
    assert_eq!(comps[0].ecosystem.as_deref(), Some("cargo"));
    assert_eq!(comps[0].format, "cyclonedx");
}

#[test]
fn sbom_extract_spdx_purl_and_skips_nameless() {
    let body = r#"{
        "spdxVersion": "SPDX-2.3",
        "packages": [
            {"versionInfo": "1.0.0"},
            {
                "name": "requests",
                "versionInfo": "2.32.0",
                "externalRefs": [
                    {"referenceType": "purl", "referenceLocator": "pkg:pypi/requests@2.32.0"}
                ]
            }
        ]
    }"#;
    let comps = extract_sbom_components(body).expect("parse");
    assert_eq!(comps.len(), 1);
    assert_eq!(comps[0].name, "requests");
    assert_eq!(comps[0].ecosystem.as_deref(), Some("pypi"));
    assert_eq!(comps[0].format, "spdx");
}

// ===========================================================================
// 8. Additional IOC feed parsing, refanging, filtering & matching faults
// ===========================================================================

#[test]
fn ioc_tweetfeed_url_formats_all_windows() {
    assert_eq!(
        tweetfeed_url(IocWindow::Today),
        "https://api.tweetfeed.live/v1/today"
    );
    assert_eq!(
        tweetfeed_url(IocWindow::Week),
        "https://api.tweetfeed.live/v1/week"
    );
    assert_eq!(
        tweetfeed_url(IocWindow::Month),
        "https://api.tweetfeed.live/v1/month"
    );
    assert_eq!(
        tweetfeed_url(IocWindow::Year),
        "https://api.tweetfeed.live/v1/year"
    );
}

#[test]
fn ioc_parse_body_empty_returns_empty_vec() {
    assert!(parse_tweetfeed_body("").expect("empty").is_empty());
    assert!(
        parse_tweetfeed_body("\u{feff}   \n")
            .expect("ws")
            .is_empty()
    );
}

#[test]
fn ioc_parse_json_rejects_malformed_and_skips_empty_values() {
    assert!(parse_tweetfeed_json("[{bad").is_err());
    let rows =
        parse_tweetfeed_json(r#"[{"type":"ip","value":"  "},{"type":"ip","value":"1.2.3.4"}]"#)
            .expect("ok");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].value, "1.2.3.4");
}

#[test]
fn ioc_parse_csv_skips_short_rows_and_empty_values() {
    let csv = "date,user,type,value\n2026-01-01,u,ip\n2026-01-01,u,ip,   \n2026-01-01,u,domain,evil.test\n";
    let rows = parse_tweetfeed_csv(csv);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].value, "evil.test");
}

#[test]
fn ioc_normalize_url_rejects_non_http_and_empty() {
    assert_eq!(normalize_ioc_url(""), None);
    assert_eq!(normalize_ioc_url("javascript:alert(1)"), None);
    assert_eq!(normalize_ioc_url("ftp://example.com/a"), None);
    assert_eq!(
        normalize_ioc_url("hxxp[s]://evil[DOT]example/").as_deref(),
        Some("https://evil.example")
    );
}

#[test]
fn ioc_normalize_ip_handles_defanged_and_rejects_invalid() {
    assert_eq!(
        normalize_ioc_ip("203[.]0[.]113[.]9").as_deref(),
        Some("203.0.113.9")
    );
    assert_eq!(normalize_ioc_ip("999.999.999.999"), None);
    assert_eq!(normalize_ioc_ip(""), None);
}

#[test]
fn ioc_normalize_hash_rejects_non_hex_and_invalid_lengths() {
    assert_eq!(normalize_ioc_hash(""), None);
    assert_eq!(normalize_ioc_hash(&"z".repeat(32)), None);
    assert_eq!(normalize_ioc_hash(&"a".repeat(31)), None);
    assert_eq!(
        normalize_ioc_hash(&"A".repeat(32)).as_deref(),
        Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    );
}

#[test]
fn ioc_filter_and_match_edge_cases() {
    let entries = vec![IocEntry {
        date: "2026-01-01".to_owned(),
        user: "u".to_owned(),
        ioc_type: IocType::Domain,
        value: "evil[.]example.".to_owned(),
        tags: Vec::new(),
        tweet: None,
    }];
    assert_eq!(
        filter_iocs(entries.clone(), Some(&IocType::Ip), None).len(),
        0
    );
    assert_eq!(filter_iocs(entries.clone(), None, Some(0)).len(), 0);
    assert_eq!(match_url(&entries, "https://evil.example/login").len(), 1);
    assert!(match_url(&entries, "not a url").is_empty());
    assert!(match_ip(&entries, "bad").is_empty());
    assert!(match_hash(&entries, "bad").is_empty());
}

// ===========================================================================
// 9. site_check: security header grading, TLS cert eval, DoH & advisories
// ===========================================================================

#[test]
fn site_check_header_grade_from_score_boundaries() {
    assert_eq!(HeaderGrade::from_score(0, 0), HeaderGrade::F);
    assert_eq!(HeaderGrade::from_score(100, 100), HeaderGrade::A);
    assert_eq!(HeaderGrade::from_score(90, 100), HeaderGrade::A);
    assert_eq!(HeaderGrade::from_score(89, 100), HeaderGrade::B);
    assert_eq!(HeaderGrade::from_score(75, 100), HeaderGrade::B);
    assert_eq!(HeaderGrade::from_score(74, 100), HeaderGrade::C);
    assert_eq!(HeaderGrade::from_score(60, 100), HeaderGrade::C);
    assert_eq!(HeaderGrade::from_score(59, 100), HeaderGrade::D);
    assert_eq!(HeaderGrade::from_score(40, 100), HeaderGrade::D);
    assert_eq!(HeaderGrade::from_score(39, 100), HeaderGrade::F);
}

#[test]
fn site_check_evaluate_security_headers_empty_is_grade_f() {
    let report = evaluate_security_headers(&BTreeMap::new());
    assert_eq!(report.grade, HeaderGrade::F);
    assert_eq!(report.score, 0);
    assert_eq!(report.missing_headers.len(), 6);
    assert!(report.present_headers.is_empty());
}

#[test]
fn site_check_evaluate_security_headers_perfect_is_grade_a() {
    let mut h = BTreeMap::new();
    h.insert(
        "Strict-Transport-Security".to_owned(),
        "max-age=31536000; includeSubDomains; preload".to_owned(),
    );
    h.insert(
        "Content-Security-Policy".to_owned(),
        "default-src 'self'".to_owned(),
    );
    h.insert("X-Frame-Options".to_owned(), "DENY".to_owned());
    h.insert("Referrer-Policy".to_owned(), "no-referrer".to_owned());
    h.insert("Permissions-Policy".to_owned(), "camera=()".to_owned());
    h.insert("X-Content-Type-Options".to_owned(), "nosniff".to_owned());
    let report = evaluate_security_headers(&h);
    assert_eq!(report.grade, HeaderGrade::A);
    assert_eq!(report.score, report.max_score);
    assert!(report.missing_headers.is_empty());
    assert_eq!(report.to_advisories().len(), 6);
}

#[test]
fn site_check_evaluate_security_headers_flags_weak_csp_and_hsts() {
    let mut h = BTreeMap::new();
    h.insert(
        "Strict-Transport-Security".to_owned(),
        "max-age=3600".to_owned(),
    );
    h.insert(
        "Content-Security-Policy".to_owned(),
        "default-src * 'unsafe-inline' 'unsafe-eval'".to_owned(),
    );
    h.insert("X-Frame-Options".to_owned(), "ALLOWALL".to_owned());
    h.insert("Referrer-Policy".to_owned(), "unsafe-url".to_owned());
    h.insert("X-Content-Type-Options".to_owned(), "sniff".to_owned());
    let report = evaluate_security_headers(&h);
    assert!(report.score < report.max_score);
    assert!(
        report
            .findings
            .iter()
            .all(|f| f.level != AdvisoryLevel::Passed)
    );
}

#[test]
fn site_check_evaluate_tls_cert_expired_and_self_signed() {
    let cert = TlsCertSummary {
        subject: "CN=example.com".to_owned(),
        issuer: "CN=example.com".to_owned(),
        valid_from: "2024-01-01T00:00:00Z".to_owned(),
        valid_until: "2025-01-01T00:00:00Z".to_owned(),
        days_until_expiry: Some(-10),
        sans: Vec::new(),
        serial_number: None,
        signature_algorithm: None,
        is_self_signed: true,
        is_expired: true,
    };
    let items = evaluate_tls_cert(&cert);
    assert!(items.iter().any(|i| i.id == "tls.cert.expired"));
    assert!(items.iter().any(|i| i.id == "tls.cert.self_signed"));
}

#[test]
fn site_check_evaluate_tls_cert_expiring_soon_and_valid() {
    let soon = TlsCertSummary {
        subject: "CN=a".to_owned(),
        issuer: "CN=ca".to_owned(),
        valid_from: "2026-01-01".to_owned(),
        valid_until: "2026-12-31".to_owned(),
        days_until_expiry: Some(7),
        sans: Vec::new(),
        serial_number: None,
        signature_algorithm: None,
        is_self_signed: false,
        is_expired: false,
    };
    assert!(
        evaluate_tls_cert(&soon)
            .iter()
            .any(|i| i.id == "tls.cert.expiring_soon")
    );

    let valid = TlsCertSummary {
        days_until_expiry: Some(90),
        ..soon
    };
    assert!(
        evaluate_tls_cert(&valid)
            .iter()
            .any(|i| i.id == "tls.cert.valid")
    );
}

#[test]
fn site_check_parse_doh_and_tls_reject_malformed_json() {
    assert!(parse_doh_response("{bad").is_err());
    assert!(parse_tls_cert_json("{bad").is_err());
}

#[test]
fn site_check_advisory_group_counts_all_buckets() {
    let mk = |level| AdvisoryItem {
        id: "id".to_owned(),
        title: "t".to_owned(),
        level,
        detail: "d".to_owned(),
        cwe: None,
        attack_id: None,
        remediation: None,
    };
    let group = AdvisoryGroup::from_items([
        mk(AdvisoryLevel::Issues),
        mk(AdvisoryLevel::Warnings),
        mk(AdvisoryLevel::Info),
        mk(AdvisoryLevel::Passed),
    ]);
    assert_eq!(group.total_count(), 4);
    assert_eq!(group.issues.len(), 1);
    assert_eq!(group.warnings.len(), 1);
    assert_eq!(group.info.len(), 1);
    assert_eq!(group.passed.len(), 1);
}

#[test]
fn sites_from_json_auto_dispatches_array_format() {
    let json = r#"[{"name":"ArrSite","category":"code","url":"https://arr.test/{handle}"}]"#;
    let reg = SiteRegistry::from_json_auto(json).expect("array format");
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.rules()[0].signature.name, "ArrSite");
}

#[test]
fn sites_evaluate_response_missing_redirect_trap() {
    let json = r#"[{"name":"R","category":"social","url":"https://r.test/{handle}","missing_redirect_contains":["/login"]}]"#;
    let reg = SiteRegistry::from_json(json).expect("parse");
    let (status, reason) = SiteRegistry::evaluate_response(
        &reg.rules()[0],
        200,
        "https://r.test/login?next=/x",
        "welcome",
    );
    assert_eq!(status, HandleStatus::Missing);
    assert!(reason.contains("/login"));
}

#[test]
fn sites_evaluate_response_unknown_status_returns_unknown() {
    let json = r#"[{"name":"U","category":"social","url":"https://u.test/{handle}"}]"#;
    let reg = SiteRegistry::from_json(json).expect("parse");
    let (status, _) =
        SiteRegistry::evaluate_response(&reg.rules()[0], 429, "https://u.test/a", "busy");
    assert_eq!(status, HandleStatus::Unknown);
}

#[test]
fn sites_evaluate_response_positive_marker_required_when_configured() {
    let json = r#"[{"name":"P","category":"social","url":"https://p.test/{handle}","exists_body_contains":["PROFILE_OK"]}]"#;
    let reg = SiteRegistry::from_json(json).expect("parse");
    let (miss, _) =
        SiteRegistry::evaluate_response(&reg.rules()[0], 200, "https://p.test/a", "generic page");
    assert_eq!(miss, HandleStatus::Missing);
    let (hit, _) = SiteRegistry::evaluate_response(
        &reg.rules()[0],
        200,
        "https://p.test/a",
        "hello profile_ok",
    );
    assert_eq!(hit, HandleStatus::Found);
}

#[test]
fn sites_evaluate_response_missing_body_marker_beats_200_ok() {
    let json = r#"[{"name":"M","category":"social","url":"https://m.test/{handle}","missing_body_contains":["User not found"]}]"#;
    let reg = SiteRegistry::from_json(json).expect("parse");
    let (miss, _) = SiteRegistry::evaluate_response(
        &reg.rules()[0],
        200,
        "https://m.test/a",
        "Error: user not found.",
    );
    assert_eq!(miss, HandleStatus::Missing);
}

#[test]
fn sites_profile_url_percent_encodes_special_handle_chars() {
    let json = r#"[{"name":"E","category":"social","url":"https://e.test/u/{handle}"}]"#;
    let reg = SiteRegistry::from_json(json).expect("parse");
    assert_eq!(
        reg.rules()[0].profile_url("a/b?c#d"),
        "https://e.test/u/a%2Fb%3Fc%23d"
    );
}

#[test]
fn detect_secrets_all_remaining_providers_and_coordinates() {
    let aws = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    let asia = ["ASIA", "IOSFODNN7EXAMPLE"].concat();
    let ghp = ["ghp_", &"x".repeat(36)].concat();
    let gho = ["gho_", &"y".repeat(36)].concat();
    let fg = ["github_pat_", &"z".repeat(30)].concat();
    let slack = ["xoxa-", "1234567890-abcdef"].concat();
    let stripe = ["rk_test_", &"1".repeat(24)].concat();
    let svcacct = ["sk-svcacct-", &"2".repeat(24)].concat();

    for (tok, expected_rule) in [
        (&aws, "aws_access_key_id"),
        (&asia, "aws_access_key_id"),
        (&ghp, "github_pat_classic"),
        (&gho, "github_pat_classic"),
        (&fg, "github_pat_fine_grained"),
        (&slack, "slack_token"),
        (&stripe, "stripe_secret_key"),
        (&svcacct, "openai_api_key"),
    ] {
        let f = detect_secrets_in_text(&format!("val={tok}"));
        assert_eq!(f.len(), 1, "token rule {expected_rule}");
        assert_eq!(f[0].rule_id, expected_rule);
        assert_eq!(f[0].column, 5);
        assert!(!f[0].message.contains(tok.as_str()));
    }
}

// ===========================================================================
// 10. Async Fetcher fault-injection matrix (IOC, vuln, sites)
// ===========================================================================

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use bs_core::{BeastError, FetchRequest, FetchResponse, Fetcher};
use bs_osint::OsintError;
use bs_osint::ioc::{check_hash, check_ip, check_url, fetch_iocs};
use bs_osint::sec::vuln::{
    CISA_KEV_URL, fetch_cisa_kev, fetch_ghsa_advisory, fetch_nvd_cve, fetch_osv_vuln,
    parse_circl_cve_response, parse_deps_dev_version, parse_endoflife_response,
};
use bs_osint::sites::HandleCheckOptions;
use bytes::Bytes;

type HeaderList = Vec<(String, String)>;
type QueuedResponse = std::result::Result<(u16, HeaderList, String), BeastError>;
type QueuedResponseInput<'a> = std::result::Result<(u16, HeaderList, &'a str), BeastError>;

struct QueueFetcher {
    responses: Mutex<Vec<QueuedResponse>>,
    seen_urls: Mutex<Vec<String>>,
}

impl QueueFetcher {
    fn ok(status: u16, body: &str) -> Self {
        Self {
            responses: Mutex::new(vec![Ok((status, Vec::new(), body.to_owned()))]),
            seen_urls: Mutex::new(Vec::new()),
        }
    }

    fn from_items(items: Vec<QueuedResponseInput<'_>>) -> Self {
        Self {
            responses: Mutex::new(
                items
                    .into_iter()
                    .map(|item| item.map(|(s, h, b)| (s, h, b.to_owned())))
                    .collect(),
            ),
            seen_urls: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl Fetcher for QueueFetcher {
    async fn fetch(&self, req: FetchRequest) -> bs_core::Result<FetchResponse> {
        self.seen_urls.lock().expect("lock").push(req.url.clone());
        let item = self.responses.lock().expect("lock").remove(0);
        let (status, headers, body) = item?;
        Ok(FetchResponse {
            url: req.url,
            status,
            content_type: "application/json".to_owned(),
            charset: Some("utf-8".to_owned()),
            headers,
            body: Bytes::from(body),
            title: None,
            text: None,
            elapsed_ms: 1,
        })
    }
}

#[tokio::test]
async fn ioc_fetch_retries_502_then_succeeds() {
    let f = QueueFetcher::from_items(vec![
        Ok((502, vec![], "")),
        Ok((200, vec![], r#"[{"type":"ip","value":"198.51.100.1"}]"#)),
    ]);
    let rep = fetch_iocs(&f, IocWindow::Today, None, None)
        .await
        .expect("ok");
    assert_eq!(f.seen_urls.lock().expect("lock").len(), 2);
    assert_eq!(rep.entries.len(), 1);
}

#[tokio::test]
async fn ioc_fetch_retries_504_error_variant_then_succeeds() {
    let f = QueueFetcher::from_items(vec![
        Err(BeastError::HttpStatus(504)),
        Ok((200, vec![], r#"[{"type":"domain","value":"bad.test"}]"#)),
    ]);
    let rep = fetch_iocs(&f, IocWindow::Week, None, None)
        .await
        .expect("ok");
    assert_eq!(f.seen_urls.lock().expect("lock").len(), 2);
    assert_eq!(rep.entries.len(), 1);
}

#[tokio::test]
async fn ioc_fetch_returns_unexpected_status_on_429() {
    let f = QueueFetcher::ok(429, "slow down");
    let err = fetch_iocs(&f, IocWindow::Today, None, None)
        .await
        .expect_err("429");
    assert!(matches!(
        err,
        OsintError::UnexpectedStatus { status: 429, .. }
    ));
}

#[tokio::test]
async fn ioc_fetch_returns_unexpected_status_on_500() {
    let f = QueueFetcher::ok(500, "err");
    let err = fetch_iocs(&f, IocWindow::Today, None, None)
        .await
        .expect_err("500");
    assert!(matches!(
        err,
        OsintError::UnexpectedStatus { status: 500, .. }
    ));
}

#[tokio::test]
async fn ioc_fetch_reads_truncated_header_true() {
    let f = QueueFetcher::from_items(vec![Ok((
        200,
        vec![("x-result-truncated".to_owned(), "TRUE".to_owned())],
        "[]",
    ))]);
    let rep = fetch_iocs(&f, IocWindow::Month, None, None)
        .await
        .expect("ok");
    assert!(rep.truncated);
}

#[tokio::test]
async fn ioc_fetch_parses_year_csv_payload() {
    let csv = "date,user,type,value,tags\n2026-01-01,u,ip,203.0.113.5,#c2\n";
    let f = QueueFetcher::ok(200, csv);
    let rep = fetch_iocs(&f, IocWindow::Year, Some(IocType::Ip), Some(1))
        .await
        .expect("ok");
    assert_eq!(rep.entries.len(), 1);
    assert_eq!(rep.entries[0].value, "203.0.113.5");
}

#[tokio::test]
async fn ioc_check_url_rejects_invalid_url_before_fetch() {
    let f = QueueFetcher::ok(200, "[]");
    assert!(
        check_url(&f, "javascript:alert(1)", IocWindow::Today)
            .await
            .is_err()
    );
    assert!(f.seen_urls.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn ioc_check_ip_rejects_invalid_ip_before_fetch() {
    let f = QueueFetcher::ok(200, "[]");
    assert!(check_ip(&f, "not-an-ip", IocWindow::Today).await.is_err());
    assert!(f.seen_urls.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn ioc_check_hash_rejects_invalid_hash_before_fetch() {
    let f = QueueFetcher::ok(200, "[]");
    assert!(check_hash(&f, "xyz", IocWindow::Today).await.is_err());
    assert!(f.seen_urls.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn ioc_check_url_reports_unmatched_false() {
    let f = QueueFetcher::ok(200, r#"[{"type":"domain","value":"other.test"}]"#);
    let res = check_url(&f, "https://safe.test/", IocWindow::Today)
        .await
        .expect("ok");
    assert!(!res.matched);
    assert!(res.matches.is_empty());
}

#[tokio::test]
async fn vuln_fetch_nvd_rejects_empty_cve_id() {
    let f = QueueFetcher::ok(200, "{}");
    assert!(fetch_nvd_cve(&f, "   ").await.is_err());
}

#[tokio::test]
async fn vuln_fetch_nvd_handles_429_unexpected_status() {
    let f = QueueFetcher::ok(429, "rate limit");
    let err = fetch_nvd_cve(&f, "CVE-2026-0001").await.expect_err("429");
    assert!(matches!(
        err,
        OsintError::UnexpectedStatus {
            service: "nvd",
            status: 429,
            ..
        }
    ));
}

#[tokio::test]
async fn vuln_fetch_osv_rejects_empty_id_and_handles_404() {
    let f1 = QueueFetcher::ok(200, "{}");
    assert!(fetch_osv_vuln(&f1, "").await.is_err());
    let f2 = QueueFetcher::ok(404, "not found");
    let err = fetch_osv_vuln(&f2, "OSV-2026-9999").await.expect_err("404");
    assert!(matches!(
        err,
        OsintError::UnexpectedStatus {
            service: "osv",
            status: 404,
            ..
        }
    ));
}

#[tokio::test]
async fn vuln_fetch_ghsa_empty_array_returns_invalid_input() {
    let f = QueueFetcher::ok(200, "[]");
    assert!(
        fetch_ghsa_advisory(&f, "GHSA-0000-0000-0000")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn vuln_fetch_cisa_kev_falls_back_to_mirror_on_primary_500() {
    let f = QueueFetcher::from_items(vec![
        Ok((500, vec![], "boom")),
        Ok((
            200,
            vec![],
            r#"{"vulnerabilities":[{"cveID":"CVE-2026-5555"}]}"#,
        )),
    ]);
    let reps = fetch_cisa_kev(&f).await.expect("mirror fallback ok");
    assert_eq!(reps.len(), 1);
    let urls = f.seen_urls.lock().expect("lock");
    assert_eq!(urls.len(), 2);
    assert_eq!(urls[0], CISA_KEV_URL);
}

#[tokio::test]
async fn sites_check_handle_rejects_empty_or_at_only_handle() {
    let reg =
        SiteRegistry::from_json(r#"[{"name":"A","category":"c","url":"https://a.test/{handle}"}]"#)
            .unwrap();
    let f = Arc::new(QueueFetcher::ok(200, "ok"));
    assert!(
        reg.check_handle(Arc::clone(&f), "", &HandleCheckOptions::default())
            .await
            .is_err()
    );
    assert!(
        reg.check_handle(f, "@@@", &HandleCheckOptions::default())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn sites_check_handle_marks_invalid_handle_without_fetching() {
    let reg = SiteRegistry::from_json(
        r#"[{"name":"Num","category":"c","url":"https://n.test/{handle}","username_regex":"^[0-9]+$"}]"#,
    )
    .unwrap();
    let f = Arc::new(QueueFetcher::ok(200, "ok"));
    let out = reg
        .check_handle(Arc::clone(&f), "alice", &HandleCheckOptions::default())
        .await
        .unwrap();
    assert_eq!(out[0].status, HandleStatus::InvalidHandle);
    assert!(f.seen_urls.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn sites_check_handle_respects_category_and_limit_filters() {
    let reg = SiteRegistry::from_json(
        r#"[
            {"name":"S1","category":"code","url":"https://s1.test/{handle}"},
            {"name":"S2","category":"social","url":"https://s2.test/{handle}"},
            {"name":"S3","category":"code","url":"https://s3.test/{handle}"}
        ]"#,
    )
    .unwrap();
    let f = Arc::new(QueueFetcher::ok(200, "ok"));
    let opts = HandleCheckOptions {
        categories: vec!["code".to_owned()],
        limit: Some(1),
        ..HandleCheckOptions::default()
    };
    let out = reg.check_handle(f, "bob", &opts).await.unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].site, "S1");
}

#[test]
fn circl_cve_5_and_legacy_and_malformed() {
    assert!(parse_circl_cve_response("{bad").is_err());
    assert!(parse_circl_cve_response(r#"{}"#).is_err());
    let legacy =
        parse_circl_cve_response(r#"{"id":"CVE-2026-0100","cvss":6.1,"summary":"leg"}"#).unwrap();
    assert_eq!(legacy.id, "CVE-2026-0100");
    assert_eq!(legacy.severity, Severity::Medium);
    let cve5 = parse_circl_cve_response(r#"{"cveMetadata":{"cveId":"CVE-2026-0101"},"containers":{"cna":{"metrics":[{"cvssV4_0":{"baseScore":9.4}}]}}}"#).unwrap();
    assert_eq!(cve5.severity, Severity::Critical);
}

#[test]
fn deps_dev_version_parser_faults_and_valid() {
    assert!(parse_deps_dev_version("{bad").is_err());
    assert!(parse_deps_dev_version(r#"{}"#).is_err());
    let info = parse_deps_dev_version(
        r#"{"versionKey":{"system":"CARGO","name":"tokio","version":"1.0.0"},"isDefault":true,"advisoryKeys":[{"id":"RUSTSEC-1"}],"licenses":["MIT"]}"#,
    )
    .unwrap();
    assert_eq!(info.name, "tokio");
    assert!(info.is_default);
    assert_eq!(info.advisory_ids, vec!["RUSTSEC-1"]);
}

#[test]
fn endoflife_parser_handles_bool_and_string_eol_and_bad_json() {
    assert!(parse_endoflife_response("{bad").is_err());
    assert!(parse_endoflife_response("{}").unwrap().is_empty());
    let rows = parse_endoflife_response(
        r#"[{"cycle":"3.12","eol":"2028-10-01","lts":false},{"cycle":22,"eol":true,"lts":"2026-01-01"}]"#,
    )
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].cycle, "3.12");
    assert_eq!(rows[0].lts, Some(false));
    assert_eq!(rows[1].cycle, "22");
    assert_eq!(rows[1].eol.as_deref(), Some("true"));
    assert_eq!(rows[1].lts, Some(true));
}

#[test]
fn detect_secrets_multiple_findings_on_single_file_preserve_line_numbers() {
    let aws = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    let sg = format!("SG.{}.{}", "a".repeat(22), "b".repeat(43));
    let text = format!("line1\n{aws}\nline3\n{sg}\n");
    let findings = detect_secrets_in_text(&text);
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].line, 2);
    assert_eq!(findings[1].line, 4);
}

#[test]
fn detect_secrets_clean_prose_produces_zero_findings() {
    let text = "Rust 1.101.0 ships trim-paths and zero unsafe code guarantees.";
    assert!(detect_secrets_in_text(text).is_empty());
}

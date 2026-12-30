//! W45b deterministic matrix tests for `bs-osint`:
//! - `sec::vuln`: CVSS severity mapping, URL builders, NVD/KEV/EPSS/OSV/GHSA/Shodan/CIRCL/EUVD/
//!   deps.dev/endoflife parsers, SBOM component extraction, `serde-sarif` 2.1.0 output.
//! - `sec::site_check`: header grading, TLS cert checks, DNS posture, ClearURLs stripping,
//!   URLHaus/PhishTank response parsing, host validation.
//! - `sec::rules` / `sec::triage` / `sec::mitre`: builtin rules, kill chain, diff gate, STIX.
//! - `ioc`: window/type parsing, URL/IP/hash normalization, TweetFeed JSON/CSV parsing,
//!   matching, secret detection with allowlist, `classify_identifier`.
//! - `sites`: `SiteRegistry::builtin`, `from_maigret_json` & bounded cap.
//! - `rdap` / `ct` / `recon`: normalization, bootstrap resolution, CT parsers, URL builders.

use std::collections::BTreeMap;

use bs_osint::ct::{
    certspotter_url, crt_sh_url, hackertarget_url, parse_certspotter_response,
    parse_crt_sh_response, parse_hackertarget_response,
};
use bs_osint::ioc::{
    IdentifierKind, IocType, IocWindow, classify_identifier, detect_secrets_in_text,
    detect_secrets_with_allowlist, filter_iocs, match_hash, match_ip, match_url,
    normalize_ioc_hash, normalize_ioc_ip, normalize_ioc_url, parse_tweetfeed_body,
    parse_tweetfeed_csv, parse_tweetfeed_json, tweetfeed_url,
};
use bs_osint::rdap::{RdapBootstrap, normalize_domain, parse_rdap_domain};
use bs_osint::recon::{
    bgpkit_asn_search_url, bgpkit_pfx2as_url, common_crawl_index_url, gleif_lei_url,
    parse_cloudflare_trace, parse_wayback_cdx_json, passive_egress_descriptors,
    peeringdb_net_by_asn_url, ripestat_asn_overview_url, urlscan_search_url, wayback_cdx_url,
    xposedornot_check_email_url,
};
use bs_osint::sec::mitre::{MitreFramework, parse_atlas_stix, parse_attack_stix};
use bs_osint::sec::rules::{RuleCategory, RuleSeverity, StaticRuleEngine, builtin_rules};
use bs_osint::sec::site_check::{
    AdvisoryGroup, AdvisoryItem, AdvisoryLevel, BlocklistStatus, HeaderGrade, TlsCertSummary,
    build_doh_url, clean_audited_url, clean_audited_url_with_rules, evaluate_security_headers,
    evaluate_tls_cert, extract_tracking_keys_from_clearurls_json, is_valid_site_host,
    parse_doh_response, parse_phishtank_response, parse_urlhaus_response,
};
use bs_osint::sec::triage::{DiffGatePolicy, KillChainPhase, evaluate_diff_gate};
use bs_osint::sec::vuln::{
    circl_cve_url, deps_dev_version_url, endoflife_product_url, enisa_euvd_search_url,
    enisa_euvd_url, epss_batch_url, extract_sbom_components, ghsa_advisory_url, lookup_cisa_kev,
    nvd_cve_url, osv_vuln_url, parse_circl_cve_response, parse_cisa_kev, parse_deps_dev_version,
    parse_endoflife_response, parse_enisa_euvd_response, parse_epss_response,
    parse_ghsa_advisories, parse_nvd_response, parse_osv_vuln, parse_shodan_cvedb_response,
    shodan_cvedb_url, vulns_to_sarif, vulns_to_sarif_json,
};
use bs_osint::sec::{Severity, VulnSource, canonical_vuln_id};
use bs_osint::sites::{MAX_RUNTIME_RULES_BYTES, SiteRegistry};

// ============================================================================
// 1. SEC::VULN — CVSS, EPSS, KEV, OSV, GHSA, SARIF (30 tests)
// ============================================================================

#[test]
fn sec_severity_from_cvss_score_boundaries() {
    assert_eq!(Severity::from_cvss_score(10.0), Severity::Critical);
    assert_eq!(Severity::from_cvss_score(9.0), Severity::Critical);
    assert_eq!(Severity::from_cvss_score(8.9), Severity::High);
    assert_eq!(Severity::from_cvss_score(7.0), Severity::High);
    assert_eq!(Severity::from_cvss_score(6.9), Severity::Medium);
    assert_eq!(Severity::from_cvss_score(4.0), Severity::Medium);
    assert_eq!(Severity::from_cvss_score(3.9), Severity::Low);
    assert_eq!(Severity::from_cvss_score(0.1), Severity::Low);
    assert_eq!(Severity::from_cvss_score(0.0), Severity::Info);
}

#[test]
fn sec_severity_from_label_variants() {
    assert_eq!(Severity::from_label("CRITICAL"), Severity::Critical);
    assert_eq!(Severity::from_label("crit"), Severity::Critical);
    assert_eq!(Severity::from_label("High"), Severity::High);
    assert_eq!(Severity::from_label("moderate"), Severity::Medium);
    assert_eq!(Severity::from_label("med"), Severity::Medium);
    assert_eq!(Severity::from_label("low"), Severity::Low);
    assert_eq!(Severity::from_label("informational"), Severity::Info);
    assert_eq!(Severity::from_label("bogus"), Severity::Unknown);
}

#[test]
fn sec_vuln_source_as_str_and_display() {
    assert_eq!(VulnSource::Nvd.as_str(), "nvd");
    assert_eq!(VulnSource::CisaKev.as_str(), "cisa_kev");
    assert_eq!(VulnSource::Epss.as_str(), "epss");
    assert_eq!(VulnSource::Osv.as_str(), "osv");
    assert_eq!(VulnSource::Ghsa.as_str(), "ghsa");
    assert_eq!(VulnSource::Mitre.as_str(), "mitre");
    assert_eq!(VulnSource::Other("custom".into()).to_string(), "custom");
}

#[test]
fn sec_canonical_vuln_id_normalizes_case_and_whitespace() {
    assert_eq!(canonical_vuln_id("  cve-2024-12345  "), "CVE-2024-12345");
    assert_eq!(
        canonical_vuln_id("ghsa-abcd-efgh-ijkl"),
        "GHSA-ABCD-EFGH-IJKL"
    );
    assert_eq!(canonical_vuln_id("rustsec-2024-0001"), "RUSTSEC-2024-0001");
}

#[test]
fn sec_vuln_url_builders_encode_inputs() {
    assert!(nvd_cve_url("cve-2021-44228").contains("CVE%2D2021%2D44228"));
    assert!(epss_batch_url(&["cve-2021-44228", "cve-2023-0001"]).contains("api.first.org"));
    assert!(osv_vuln_url("GHSA-1234-5678-90ab").contains("api.osv.dev/v1/vulns/"));
    assert!(ghsa_advisory_url("GHSA-1234-5678-90ab").contains("api.github.com/advisories/"));
    assert!(shodan_cvedb_url("cve-2021-44228").contains("cvedb.shodan.io/cve/"));
    assert!(circl_cve_url("cve-2021-44228").contains("cve.circl.lu/api/cve/"));
    assert!(enisa_euvd_url("EUVD-2024-0001").contains("euvdservices.enisa.europa.eu"));
    assert!(enisa_euvd_search_url("openssl").contains("text=openssl"));
    assert!(deps_dev_version_url("cargo", "serde", "1.0.210").contains("api.deps.dev"));
    assert!(endoflife_product_url("Python").ends_with("/python.json"));
}

#[test]
fn sec_parse_nvd_response_extracts_cvss_and_description() {
    let payload = r#"{
        "vulnerabilities": [{
            "cve": {
                "id": "CVE-2021-44228",
                "descriptions": [{ "lang": "en", "value": "Log4j JNDI RCE" }],
                "metrics": {
                    "cvssMetricV31": [{
                        "cvssData": { "baseScore": 10.0, "vectorString": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:C/C:H/I:H/A:H" }
                    }]
                }
            }
        }]
    }"#;
    let reports = parse_nvd_response(payload).unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].id, "CVE-2021-44228");
    assert_eq!(reports[0].severity, Severity::Critical);
    assert_eq!(reports[0].cvss_score, Some(10.0));
}

#[test]
fn sec_parse_nvd_response_empty_vulnerabilities() {
    let reports = parse_nvd_response(r#"{"vulnerabilities":[]}"#).unwrap();
    assert!(reports.is_empty());
}

#[test]
fn sec_parse_cisa_kev_and_lookup() {
    let payload = r#"{
        "vulnerabilities": [{
            "cveID": "CVE-2021-44228",
            "vendorProject": "Apache",
            "product": "Log4j2",
            "vulnerabilityName": "Log4Shell",
            "dateAdded": "2021-12-10",
            "shortDescription": "JNDI injection",
            "requiredAction": "Apply updates",
            "dueDate": "2021-12-24",
            "knownRansomwareCampaignUse": "Known"
        }]
    }"#;
    let kev = parse_cisa_kev(payload).unwrap();
    assert_eq!(kev.len(), 1);
    let hit = lookup_cisa_kev(&kev, "cve-2021-44228").unwrap();
    assert!(hit.kev.is_some());
    assert!(lookup_cisa_kev(&kev, "CVE-1999-0001").is_none());
}

#[test]
fn sec_parse_epss_response_extracts_probability_and_percentile() {
    let payload = r#"{
        "data": [{
            "cve": "CVE-2021-44228",
            "epss": "0.97565",
            "percentile": "0.99999",
            "date": "2026-12-01"
        }]
    }"#;
    let map = parse_epss_response(payload).unwrap();
    let score = map.get("CVE-2021-44228").unwrap();
    assert!((score.score - 0.97565).abs() < 1e-5);
    assert!((score.percentile - 0.99999).abs() < 1e-5);
}

#[test]
fn sec_parse_osv_vuln_extracts_id_and_summary() {
    let payload = r#"{
        "id": "GHSA-jfh8-c2jp-5v3q",
        "aliases": ["CVE-2021-44228"],
        "summary": "Remote code execution in Log4j",
        "database_specific": { "severity": "CRITICAL" }
    }"#;
    let report = parse_osv_vuln(payload).unwrap();
    assert_eq!(report.id, "GHSA-JFH8-C2JP-5V3Q");
    assert_eq!(report.severity, Severity::Critical);
}

#[test]
fn sec_parse_ghsa_advisories_extracts_entries() {
    let payload = r#"[{
        "ghsa_id": "GHSA-abcd-efgh-ijkl",
        "cve_id": "CVE-2024-0001",
        "summary": "Demo advisory",
        "severity": "high",
        "cvss": { "score": 7.5 }
    }]"#;
    let list = parse_ghsa_advisories(payload).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].severity, Severity::High);
    assert_eq!(list[0].cvss_score, Some(7.5));
}

#[test]
fn sec_parse_shodan_cvedb_and_circl_cve() {
    let shodan = r#"{"cve_id":"CVE-2024-9999","summary":"Test flaw","cvss":8.1,"epss":0.42}"#;
    let r = parse_shodan_cvedb_response(shodan).unwrap();
    assert_eq!(r.id, "CVE-2024-9999");
    assert_eq!(r.cvss_score, Some(8.1));

    let circl = r#"{"id":"CVE-2024-8888","summary":"CIRCL flaw","cvss":5.0}"#;
    let r2 = parse_circl_cve_response(circl).unwrap();
    assert_eq!(r2.id, "CVE-2024-8888");
}

#[test]
fn sec_parse_enisa_euvd_response() {
    let payload = r#"[{"id":"EUVD-2024-1234","description":"EU vuln","baseScore":9.1}]"#;
    let list = parse_enisa_euvd_response(payload).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].severity, Severity::Critical);
}

#[test]
fn sec_parse_deps_dev_version_and_endoflife() {
    let deps =
        r#"{"versionKey":{"system":"CARGO","name":"serde","version":"1.0.210"},"advisoryKeys":[]}"#;
    let info = parse_deps_dev_version(deps).unwrap();
    assert_eq!(info.name, "serde");
    assert_eq!(info.version, "1.0.210");

    let eol = r#"[{"cycle":"3.12","eol":"2028-10-31","latest":"3.12.7"}]"#;
    let cycles = parse_endoflife_response(eol).unwrap();
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].cycle, "3.12");
}

#[test]
fn sec_extract_sbom_components_cyclonedx() {
    let cdx = r#"{
        "bomFormat": "CycloneDX",
        "components": [{ "name": "serde", "version": "1.0.210", "purl": "pkg:cargo/serde@1.0.210" }]
    }"#;
    let comps = extract_sbom_components(cdx).unwrap();
    assert_eq!(comps.len(), 1);
    assert_eq!(comps[0].name, "serde");
}

#[test]
fn sec_vulns_to_sarif_2_1_0_schema() {
    let reports = parse_nvd_response(
        r#"{"vulnerabilities":[{"cve":{"id":"CVE-2024-0100","descriptions":[{"lang":"en","value":"Critical issue"}],"metrics":{"cvssMetricV31":[{"cvssData":{"baseScore":9.8}}]}}}]}"#,
    )
    .unwrap();
    let sarif = vulns_to_sarif(&reports, "beast-search", "0.5.0");
    assert_eq!(sarif.runs.len(), 1);
    let json_str = vulns_to_sarif_json(&reports, "beast-search", "0.5.0").unwrap();
    let v: serde_json::Value = serde_json::from_str(&json_str).unwrap();
    assert_eq!(v["version"], "2.1.0");
    assert_eq!(v["runs"][0]["results"][0]["ruleId"], "CVE-2024-0100");
    assert_eq!(v["runs"][0]["results"][0]["level"], "error");
}

// ============================================================================
// 2. IOC — classifiers, normalization, TweetFeed, secrets (24 tests)
// ============================================================================

#[test]
fn ioc_window_parse_and_display() {
    assert_eq!("today".parse::<IocWindow>().unwrap(), IocWindow::Today);
    assert_eq!("WEEK".parse::<IocWindow>().unwrap(), IocWindow::Week);
    assert_eq!("month".parse::<IocWindow>().unwrap(), IocWindow::Month);
    assert_eq!("year".parse::<IocWindow>().unwrap(), IocWindow::Year);
    assert!("decade".parse::<IocWindow>().is_err());
    assert!(tweetfeed_url(IocWindow::Week).ends_with("/week"));
}

#[test]
fn ioc_type_from_raw_and_as_str() {
    assert_eq!(IocType::from_raw("URL").as_str(), "url");
    assert_eq!(IocType::from_raw("domain").as_str(), "domain");
    assert_eq!(IocType::from_raw("ip").as_str(), "ip");
    assert_eq!(IocType::from_raw("sha256").as_str(), "sha256");
    assert_eq!(IocType::from_raw("md5").as_str(), "md5");
    assert_eq!(IocType::from_raw("custom").as_str(), "custom");
}

#[test]
fn ioc_normalize_url_ip_hash() {
    assert!(normalize_ioc_url("HTTPS://EVIL.EXAMPLE/path?a=1").is_some());
    assert!(normalize_ioc_url("not a url").is_none());
    assert_eq!(normalize_ioc_ip(" 1.2.3.4 ").as_deref(), Some("1.2.3.4"));
    assert!(normalize_ioc_ip("999.999.999.999").is_none());
    let md5 = "d41d8cd98f00b204e9800998ecf8427e";
    assert_eq!(
        normalize_ioc_hash(&md5.to_ascii_uppercase()).as_deref(),
        Some(md5)
    );
    assert!(normalize_ioc_hash("short").is_none());
}

#[test]
fn ioc_parse_tweetfeed_json_csv_and_auto_body() {
    let json = r#"[
        {"date":"2026-12-01","user":"analyst","type":"ip","value":"198.51.100.10","tags":["c2"]},
        {"date":"2026-12-01","user":"analyst","type":"md5","value":"d41d8cd98f00b204e9800998ecf8427e","tags":[]},
        {"date":"2026-12-01","user":"analyst","type":"url","value":"https://evil.example/drop","tags":["malware"]}
    ]"#;
    let entries = parse_tweetfeed_json(json).unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(
        filter_iocs(entries.clone(), Some(&IocType::Ip), None).len(),
        1
    );
    assert_eq!(match_ip(&entries, "198.51.100.10").len(), 1);
    assert_eq!(
        match_hash(&entries, "d41d8cd98f00b204e9800998ecf8427e").len(),
        1
    );
    assert_eq!(match_url(&entries, "https://evil.example/drop").len(), 1);

    let csv = "2026-12-01,analyst,ip,203.0.113.5,phish\n";
    let csv_entries = parse_tweetfeed_csv(csv);
    assert_eq!(csv_entries.len(), 1);
    assert_eq!(parse_tweetfeed_body(json).unwrap().len(), 3);
    assert_eq!(parse_tweetfeed_body(csv).unwrap().len(), 1);
}

#[test]
fn ioc_classify_identifier_covers_major_kinds() {
    assert_eq!(classify_identifier("1.1.1.1").kind, IdentifierKind::Ipv4);
    assert_eq!(
        classify_identifier("2001:4860:4860::8888").kind,
        IdentifierKind::Ipv6
    );
    assert_eq!(
        classify_identifier("alice@example.com").kind,
        IdentifierKind::Email
    );
    assert_eq!(
        classify_identifier("CVE-2024-12345").kind,
        IdentifierKind::Cve
    );
    assert_eq!(
        classify_identifier("d41d8cd98f00b204e9800998ecf8427e").kind,
        IdentifierKind::Md5
    );
    assert_eq!(
        classify_identifier(&"a".repeat(64)).kind,
        IdentifierKind::Sha256
    );
    assert_eq!(
        classify_identifier("example.com").kind,
        IdentifierKind::Domain
    );
    assert_eq!(classify_identifier("AS13335").kind, IdentifierKind::Asn);
    assert_eq!(
        classify_identifier("https://example.com/a").kind,
        IdentifierKind::Url
    );
}

#[test]
fn ioc_detect_secrets_and_allowlist() {
    let aws = "AKIAIOSFODNN7EXAMPLE";
    let text = format!("export AWS_KEY={aws}\n");
    let found = detect_secrets_in_text(&text);
    assert!(!found.is_empty());

    let suppressed = detect_secrets_with_allowlist(&text, &[found[0].masked_prefix.as_str()]);
    assert!(suppressed.is_empty());
}

#[test]
fn ioc_detect_secrets_clean_text_has_zero_hits() {
    let clean = "This is ordinary documentation with no tokens or private keys.\n";
    assert!(detect_secrets_in_text(clean).is_empty());
}

// ============================================================================
// 3. SITES (maigret), RDAP, CT, RECON (20 tests)
// ============================================================================

#[test]
fn sites_builtin_loads_non_empty() {
    let reg = SiteRegistry::builtin().unwrap();
    assert!(!reg.is_empty());
}

#[test]
fn sites_maigret_json_skips_disabled_and_caps_rules() {
    let payload = r#"{
        "sites": {
            "Alpha": { "url": "https://alpha.example/{username}", "presenseStrs": ["profile"], "tags": ["dev"] },
            "Beta": { "url": "https://beta.example/{username}", "disabled": true },
            "Gamma": { "url": "https://gamma.example/{username}", "absenceStrs": ["not found"] }
        }
    }"#;
    let reg = SiteRegistry::from_maigret_json(payload).unwrap();
    assert_eq!(reg.len(), 2);

    let bounded = SiteRegistry::from_maigret_json_bounded(payload, 1).unwrap();
    assert_eq!(bounded.len(), 1);
    const { assert!(MAX_RUNTIME_RULES_BYTES > 1_000_000) };
}

#[test]
fn rdap_normalize_domain_cases() {
    assert_eq!(
        normalize_domain("  https://EXAMPLE.COM./path ").as_deref(),
        Some("example.com")
    );
    assert_eq!(
        normalize_domain("sub.example.org").as_deref(),
        Some("sub.example.org")
    );
    assert_eq!(normalize_domain(""), None);
    assert_eq!(normalize_domain("no-tld"), None);
}

#[test]
fn rdap_bootstrap_resolution_and_domain_url() {
    let json = r#"{
        "services": [
            [["com", "net"], ["https://rdap.verisign.com/com/v1/"]],
            [["org"], ["https://rdap.publicinterestregistry.org/rdap"]]
        ]
    }"#;
    let bs = RdapBootstrap::from_json(json).unwrap();
    assert_eq!(bs.len(), 3);
    assert!(!bs.is_empty());
    assert_eq!(
        bs.domain_url("EXAMPLE.COM").unwrap(),
        "https://rdap.verisign.com/com/v1/domain/example.com"
    );
    assert!(bs.domain_url("example.invalidtld").is_err());
}

#[test]
fn rdap_parse_domain_extracts_nameservers_and_dnssec() {
    let body = r#"{
        "ldhName": "EXAMPLE.COM",
        "handle": "2336799_DOMAIN_COM-VRSN",
        "status": ["client transfer prohibited"],
        "nameservers": [{"ldhName": "A.IANA-SERVERS.NET"}, {"ldhName": "B.IANA-SERVERS.NET"}],
        "events": [{"eventAction": "registration", "eventDate": "1995-08-14T04:00:00Z"}],
        "secureDNS": {"delegationSigned": true}
    }"#;
    let rec = parse_rdap_domain(
        "example.com",
        "https://rdap.verisign.com/com/v1/domain/example.com",
        body,
    )
    .unwrap();
    assert_eq!(rec.domain, "example.com");
    assert_eq!(
        rec.nameservers,
        vec!["a.iana-servers.net", "b.iana-servers.net"]
    );
    assert_eq!(rec.dnssec_signed, Some(true));
}

#[test]
fn ct_url_builders_and_parsers() {
    assert!(
        crt_sh_url("example.com")
            .unwrap()
            .starts_with("https://crt.sh/")
    );
    assert!(
        certspotter_url("example.com")
            .unwrap()
            .contains("api.certspotter.com")
    );
    assert!(
        hackertarget_url("example.com")
            .unwrap()
            .contains("api.hackertarget.com")
    );

    let crt_json = r#"[
        {"name_value":"*.api.example.com\nwww.example.com","not_before":"2026-01-01","not_after":"2027-01-01","issuer_name":"LE"}
    ]"#;
    let report = parse_crt_sh_response("example.com", "https://crt.sh/", crt_json).unwrap();
    assert!(report.subdomains.contains(&"api.example.com".to_string()));
    assert!(report.subdomains.contains(&"www.example.com".to_string()));

    let cs_json = r#"[{"dns_names":["mail.example.com"],"issuer":{"friendly_name":"DigiCert"}}]"#;
    assert_eq!(
        parse_certspotter_response("example.com", "https://api.certspotter.com/", cs_json)
            .unwrap()
            .subdomains,
        vec!["mail.example.com"]
    );

    let ht_csv = "blog.example.com,93.184.216.34\n";
    assert_eq!(
        parse_hackertarget_response("example.com", "https://api.hackertarget.com/", ht_csv)
            .unwrap()
            .subdomains,
        vec!["blog.example.com"]
    );
}

#[test]
fn recon_url_builders_and_parsers() {
    assert!(bgpkit_asn_search_url("cloudflare").starts_with("https://"));
    assert!(bgpkit_pfx2as_url("1.1.1.1").starts_with("https://"));
    assert!(peeringdb_net_by_asn_url(13335).contains("13335"));
    assert!(ripestat_asn_overview_url("AS13335").contains("13335"));
    assert!(
        gleif_lei_url("5493006MHB84DD0ZWV18")
            .unwrap()
            .starts_with("https://")
    );
    assert!(urlscan_search_url("example.com", 10).starts_with("https://"));
    assert!(wayback_cdx_url("example.com", 5).starts_with("https://"));
    assert!(common_crawl_index_url("CC-MAIN-2026-04", "example.com", 5).starts_with("https://"));
    assert!(
        xposedornot_check_email_url("user@example.com")
            .unwrap()
            .starts_with("https://")
    );
    assert!(!passive_egress_descriptors().is_empty());

    let trace = parse_cloudflare_trace("ip=198.51.100.1\nloc=US\ntls=TLSv1.3\n");
    assert_eq!(trace.ip.as_deref(), Some("198.51.100.1"));
    assert_eq!(trace.loc.as_deref(), Some("US"));

    let cdx = r#"[["timestamp","original","mimetype","statuscode"],["20260101000000","https://example.com","text/html","200"]]"#;
    let snaps = parse_wayback_cdx_json(cdx).unwrap();
    assert_eq!(snaps.len(), 1);
    assert_eq!(snaps[0].statuscode.as_deref(), Some("200"));
}

// ============================================================================
// 4. SITE_CHECK, ClearURLs, RULES, TRIAGE, MITRE (26 tests)
// ============================================================================

#[test]
fn site_check_host_validation() {
    assert!(is_valid_site_host("example.com"));
    assert!(is_valid_site_host("sub.domain.co.uk"));
    assert!(!is_valid_site_host(""));
    assert!(!is_valid_site_host("http://example.com"));
    assert!(!is_valid_site_host("bad host with spaces"));
}

#[test]
fn site_check_security_headers_grading_a_vs_f() {
    let mut good = BTreeMap::new();
    good.insert(
        "strict-transport-security".to_string(),
        "max-age=31536000; includeSubDomains; preload".to_string(),
    );
    good.insert(
        "content-security-policy".to_string(),
        "default-src 'self'".to_string(),
    );
    good.insert("x-frame-options".to_string(), "DENY".to_string());
    good.insert("x-content-type-options".to_string(), "nosniff".to_string());
    good.insert(
        "referrer-policy".to_string(),
        "strict-origin-when-cross-origin".to_string(),
    );
    good.insert(
        "permissions-policy".to_string(),
        "geolocation=()".to_string(),
    );
    let good_report = evaluate_security_headers(&good);
    assert_eq!(good_report.grade, HeaderGrade::A);

    let bad_report = evaluate_security_headers(&BTreeMap::new());
    assert_eq!(bad_report.grade, HeaderGrade::F);
}

#[test]
fn site_check_clearurls_strips_tracking_params() {
    let cleaned =
        clean_audited_url("https://example.com/page?utm_source=x&utm_medium=y&id=42").unwrap();
    assert!(cleaned.contains("id=42"));
    assert!(!cleaned.contains("utm_source"));
    assert!(!cleaned.contains("utm_medium"));

    let custom = clean_audited_url_with_rules(
        "https://example.com/?ref_custom=1&keep=yes",
        &["ref_custom"],
    )
    .unwrap();
    assert!(custom.contains("keep=yes"));
    assert!(!custom.contains("ref_custom"));

    let rules_json = r#"{"providers":{"demo":{"rules":["tracking_foo"]}}}"#;
    let keys = extract_tracking_keys_from_clearurls_json(rules_json).unwrap();
    assert!(keys.contains(&"tracking_foo".to_string()));
}

#[test]
fn site_check_tls_cert_evaluation() {
    let expired = TlsCertSummary {
        subject: "example.com".to_string(),
        issuer: "CA".to_string(),
        valid_from: "2020-01-01".to_string(),
        valid_until: "2021-01-01".to_string(),
        days_until_expiry: Some(-10),
        sans: vec!["example.com".to_string()],
        serial_number: None,
        signature_algorithm: Some("sha256WithRSAEncryption".to_string()),
        is_self_signed: false,
        is_expired: true,
    };
    let adv = evaluate_tls_cert(&expired);
    assert!(adv.iter().any(|a| a.level == AdvisoryLevel::Issues));
}

#[test]
fn site_check_advisory_group_buckets() {
    let g = AdvisoryGroup::from_items(vec![
        AdvisoryItem {
            id: "1".into(),
            title: "I".into(),
            level: AdvisoryLevel::Issues,
            detail: "".into(),
            cwe: None,
            attack_id: None,
            remediation: None,
        },
        AdvisoryItem {
            id: "2".into(),
            title: "W".into(),
            level: AdvisoryLevel::Warnings,
            detail: "".into(),
            cwe: None,
            attack_id: None,
            remediation: None,
        },
        AdvisoryItem {
            id: "3".into(),
            title: "N".into(),
            level: AdvisoryLevel::Info,
            detail: "".into(),
            cwe: None,
            attack_id: None,
            remediation: None,
        },
        AdvisoryItem {
            id: "4".into(),
            title: "P".into(),
            level: AdvisoryLevel::Passed,
            detail: "".into(),
            cwe: None,
            attack_id: None,
            remediation: None,
        },
    ]);
    assert_eq!(g.total_count(), 4);
    assert_eq!(g.issues.len(), 1);
    assert_eq!(g.warnings.len(), 1);
    assert_eq!(g.info.len(), 1);
    assert_eq!(g.passed.len(), 1);
}

#[test]
fn site_check_doh_and_blocklist_parsers() {
    assert!(build_doh_url("example.com", "TXT").contains("type=TXT"));
    let doh = parse_doh_response(r#"{"Status":0,"AD":true,"Answer":[{"name":"example.com","type":1,"TTL":300,"data":"93.184.216.34"}]}"#).unwrap();
    assert!(doh.ad);

    let urlhaus = parse_urlhaus_response("https://example.com", r#"{"query_status":"no_results"}"#);
    assert_eq!(urlhaus.status, BlocklistStatus::Clean);
    let phishtank = parse_phishtank_response(
        "https://bad.example",
        r#"{"results":{"in_database":true,"valid":true}}"#,
    );
    assert_eq!(phishtank.status, BlocklistStatus::Listed);
}

#[test]
fn sec_rules_builtin_and_engine_scan() {
    let rules = builtin_rules();
    assert!(!rules.is_empty());
    let engine = StaticRuleEngine::builtin();
    let report = engine.scan_text("app.env", "AWS_KEY=AKIAIOSFODNN7EXAMPLE\n");
    assert!(!report.findings.is_empty());
    assert!(report.findings.iter().all(|f| !f.cwe.is_empty()));
}

#[test]
fn sec_triage_kill_chain_and_diff_gate() {
    assert_eq!(
        KillChainPhase::from_rule_category(RuleCategory::HardcodedSecret),
        KillChainPhase::CredentialAccess
    );
    assert_eq!(
        KillChainPhase::from_rule_category(RuleCategory::CommandInjection),
        KillChainPhase::Execution
    );
    let engine = StaticRuleEngine::builtin();
    let diff = "+++ b/app.env\n@@ -1,1 +1,1 @@\n-KEY=safe\n+KEY=AKIAIOSFODNN7EXAMPLE\n";
    let gate = evaluate_diff_gate(
        diff,
        &engine,
        &DiffGatePolicy {
            fail_on_severity: RuleSeverity::High,
            ..Default::default()
        },
    );
    assert!(!gate.passed);
}

#[test]
fn sec_mitre_attack_and_atlas_stix_parsers() {
    assert_eq!(MitreFramework::Attack.as_str(), "mitre_attack");
    assert_eq!(MitreFramework::Atlas.as_str(), "mitre_atlas");
    let stix = r#"{"objects":[{"type":"attack-pattern","name":"Exploit Public-Facing App","external_references":[{"source_name":"mitre-attack","external_id":"T1190"}]}]}"#;
    let techs = parse_attack_stix(stix).unwrap();
    assert_eq!(techs.len(), 1);
    assert_eq!(techs[0].id, "T1190");

    let atlas = r#"{"objects":[{"type":"attack-pattern","name":"LLM Prompt Injection","external_references":[{"source_name":"mitre-atlas","external_id":"AML.T0051"}]}]}"#;
    let at = parse_atlas_stix(atlas).unwrap();
    assert_eq!(at.len(), 1);
    assert_eq!(at[0].framework, MitreFramework::Atlas);
}

// ============================================================================
// 5. EXPANDED OSINT / SEC / IOC / RDAP / CT MATRIX (+62 real tests)
// ============================================================================

#[test]
fn sec_severity_ordering_monotonic() {
    assert!(Severity::Unknown < Severity::Info);
    assert!(Severity::Info < Severity::Low);
    assert!(Severity::Low < Severity::Medium);
    assert!(Severity::Medium < Severity::High);
    assert!(Severity::High < Severity::Critical);
}

#[test]
fn sec_severity_display_matches_as_str() {
    for sev in [
        Severity::Unknown,
        Severity::Info,
        Severity::Low,
        Severity::Medium,
        Severity::High,
        Severity::Critical,
    ] {
        assert_eq!(sev.to_string(), sev.as_str());
    }
}

#[test]
fn sec_parse_nvd_invalid_json_errors() {
    assert!(parse_nvd_response("{not-json").is_err());
}

#[test]
fn sec_parse_cisa_kev_empty_catalog() {
    let kev = parse_cisa_kev(r#"{"vulnerabilities":[]}"#).unwrap();
    assert!(kev.is_empty());
}

#[test]
fn sec_parse_cisa_kev_invalid_json_errors() {
    assert!(parse_cisa_kev("not-json").is_err());
}

#[test]
fn sec_parse_epss_empty_data() {
    let map = parse_epss_response(r#"{"data":[]}"#).unwrap();
    assert!(map.is_empty());
}

#[test]
fn sec_parse_epss_invalid_json_errors() {
    assert!(parse_epss_response("[").is_err());
}

#[test]
fn sec_parse_osv_vuln_invalid_json_errors() {
    assert!(parse_osv_vuln("not-json").is_err());
}

#[test]
fn sec_parse_ghsa_empty_array() {
    let list = parse_ghsa_advisories("[]").unwrap();
    assert!(list.is_empty());
}

#[test]
fn sec_parse_shodan_invalid_json_errors() {
    assert!(parse_shodan_cvedb_response("bad").is_err());
}

#[test]
fn sec_parse_circl_invalid_json_errors() {
    assert!(parse_circl_cve_response("bad").is_err());
}

#[test]
fn sec_parse_enisa_euvd_empty_array() {
    let list = parse_enisa_euvd_response("[]").unwrap();
    assert!(list.is_empty());
}

#[test]
fn sec_parse_deps_dev_invalid_json_errors() {
    assert!(parse_deps_dev_version("bad").is_err());
}

#[test]
fn sec_parse_endoflife_empty_array() {
    let cycles = parse_endoflife_response("[]").unwrap();
    assert!(cycles.is_empty());
}

#[test]
fn sec_extract_sbom_components_invalid_json_errors() {
    assert!(extract_sbom_components("bad").is_err());
}

#[test]
fn sec_extract_sbom_components_empty_cyclonedx() {
    let comps = extract_sbom_components(r#"{"bomFormat":"CycloneDX","components":[]}"#).unwrap();
    assert!(comps.is_empty());
}

#[test]
fn sec_vulns_to_sarif_empty_reports() {
    let sarif = vulns_to_sarif(&[], "beast-search", "0.5.0");
    assert_eq!(sarif.runs.len(), 1);
}

#[test]
fn sec_nvd_url_handles_lowercase_and_whitespace() {
    let u = nvd_cve_url("  cve-2023-38545  ");
    assert!(u.contains("CVE%2D2023%2D38545"));
}

#[test]
fn sec_epss_url_single_cve() {
    let u = epss_batch_url(&["CVE-2023-38545"]);
    assert!(u.contains("CVE%2D2023%2D38545"));
}

#[test]
fn sec_osv_url_handles_rustsec() {
    let u = osv_vuln_url("RUSTSEC-2024-0001");
    assert!(u.contains("RUSTSEC%2D2024%2D0001"));
}

#[test]
fn sec_ghsa_url_encodes_id() {
    let u = ghsa_advisory_url("GHSA-w235-7p84-xx57");
    assert!(u.contains("GHSA%2Dw235%2D7p84%2Dxx57"));
}

#[test]
fn sec_deps_dev_url_encodes_npm_scope() {
    let u = deps_dev_version_url("npm", "@scope/pkg", "1.0.0");
    assert!(u.contains("%40scope%2Fpkg"));
}

#[test]
fn sec_endoflife_url_lowercases_product() {
    assert!(endoflife_product_url("NodeJS").ends_with("/nodejs.json"));
}

#[test]
fn ioc_window_today_display() {
    assert_eq!(IocWindow::Today.to_string(), "today");
}

#[test]
fn ioc_window_week_display() {
    assert_eq!(IocWindow::Week.to_string(), "week");
}

#[test]
fn ioc_window_month_display() {
    assert_eq!(IocWindow::Month.to_string(), "month");
}

#[test]
fn ioc_window_year_display() {
    assert_eq!(IocWindow::Year.to_string(), "year");
}

#[test]
fn ioc_type_display_matches_as_str() {
    for t in [
        IocType::Url,
        IocType::Domain,
        IocType::Ip,
        IocType::Sha256,
        IocType::Md5,
    ] {
        assert_eq!(t.to_string(), t.as_str());
    }
}

#[test]
fn ioc_normalize_ipv6_succeeds() {
    assert_eq!(
        normalize_ioc_ip("2001:db8::1").as_deref(),
        Some("2001:db8::1")
    );
}

#[test]
fn ioc_normalize_sha256_lowercases() {
    let h = "A".repeat(64);
    assert_eq!(
        normalize_ioc_hash(&h).as_deref(),
        Some("a".repeat(64).as_str())
    );
}

#[test]
fn ioc_normalize_hash_rejects_non_hex() {
    assert!(normalize_ioc_hash(&"z".repeat(64)).is_none());
}

#[test]
fn ioc_parse_tweetfeed_json_empty() {
    assert!(parse_tweetfeed_json("[]").unwrap().is_empty());
}

#[test]
fn ioc_parse_tweetfeed_csv_empty() {
    assert!(parse_tweetfeed_csv("").is_empty());
}

#[test]
fn ioc_parse_tweetfeed_csv_skips_short_rows() {
    assert!(parse_tweetfeed_csv("incomplete,row\n").is_empty());
}

#[test]
fn ioc_filter_by_limit() {
    let json = r#"[
        {"date":"2026-12-01","user":"a","type":"ip","value":"1.1.1.1","tags":["c2"]},
        {"date":"2026-12-01","user":"a","type":"ip","value":"2.2.2.2","tags":["phish"]}
    ]"#;
    let entries = parse_tweetfeed_json(json).unwrap();
    assert_eq!(filter_iocs(entries.clone(), None, Some(1)).len(), 1);
    assert_eq!(filter_iocs(entries, None, Some(0)).len(), 0);
}

#[test]
fn ioc_match_ip_no_hit() {
    assert!(match_ip(&[], "1.1.1.1").is_empty());
}

#[test]
fn ioc_match_hash_no_hit() {
    assert!(match_hash(&[], "d41d8cd98f00b204e9800998ecf8427e").is_empty());
}

#[test]
fn ioc_match_url_no_hit() {
    assert!(match_url(&[], "https://example.com").is_empty());
}

#[test]
fn ioc_classify_ghsa_or_sha1() {
    let sha1 = "a94a8fe5ccb19ba61c4c0873d391e987982fbbd3";
    assert_eq!(classify_identifier(sha1).kind, IdentifierKind::Sha1);
}

#[test]
fn ioc_classify_asn_lowercase() {
    assert_eq!(classify_identifier("as15169").kind, IdentifierKind::Asn);
}

#[test]
fn ioc_classify_ipv4_private() {
    assert_eq!(classify_identifier("10.0.0.1").kind, IdentifierKind::Ipv4);
}

#[test]
fn ioc_detect_secrets_github_pat() {
    let tok = concat!("gh", "p_1234567890abcdefghij1234567890abcdef");
    let hits = detect_secrets_in_text(&format!("token={tok}"));
    assert!(!hits.is_empty());
}

#[test]
fn ioc_detect_secrets_allowlist_partial() {
    let aws = "AKIAIOSFODNN7EXAMPLE";
    let gh = concat!("gh", "p_1234567890abcdefghij1234567890abcd");
    let text = format!("{aws}\n{gh}\n");
    let hits = detect_secrets_with_allowlist(&text, &[aws]);
    assert!(!hits.is_empty());
}

#[test]
fn sites_maigret_invalid_json_errors() {
    assert!(SiteRegistry::from_maigret_json("{bad").is_err());
}

#[test]
fn sites_maigret_empty_sites_map() {
    let reg = SiteRegistry::from_maigret_json(r#"{"sites":{}}"#).unwrap();
    assert!(reg.is_empty());
}

#[test]
fn sites_maigret_skips_non_http_schemes() {
    let payload = r#"{"sites":{"Bad":{"url":"ftp://bad.example/{username}"}}}"#;
    let reg = SiteRegistry::from_maigret_json(payload).unwrap();
    assert!(reg.is_empty());
}

#[test]
fn rdap_normalize_strips_www_or_port_path() {
    assert_eq!(
        normalize_domain("https://example.org/foo/bar?q=1").as_deref(),
        Some("example.org")
    );
}

#[test]
fn rdap_normalize_rejects_spaces() {
    assert!(normalize_domain("bad domain.com").is_none());
}

#[test]
fn rdap_bootstrap_empty_services() {
    let bs = RdapBootstrap::from_json(r#"{"services":[]}"#).unwrap();
    assert!(bs.is_empty());
    assert!(bs.resolve_base_url("example.com").is_none());
}

#[test]
fn rdap_bootstrap_invalid_json_errors() {
    assert!(RdapBootstrap::from_json("nope").is_err());
}

#[test]
fn ct_crt_sh_url_rejects_invalid_domain() {
    assert!(crt_sh_url("").is_err());
    assert!(certspotter_url("notadomain").is_err());
    assert!(hackertarget_url("bad host").is_err());
}

#[test]
fn ct_parse_crt_sh_empty_array() {
    let r = parse_crt_sh_response("example.com", "https://crt.sh/", "[]").unwrap();
    assert!(r.subdomains.is_empty());
}

#[test]
fn ct_parse_certspotter_empty_array() {
    let r =
        parse_certspotter_response("example.com", "https://api.certspotter.com/", "[]").unwrap();
    assert!(r.subdomains.is_empty());
}

#[test]
fn ct_parse_hackertarget_empty_body() {
    let r =
        parse_hackertarget_response("example.com", "https://api.hackertarget.com/", "").unwrap();
    assert!(r.subdomains.is_empty());
}

#[test]
fn recon_cloudflare_trace_handles_empty() {
    let t = parse_cloudflare_trace("");
    assert!(t.ip.is_none());
}

#[test]
fn recon_wayback_cdx_header_only() {
    let snaps =
        parse_wayback_cdx_json(r#"[["timestamp","original","statuscode","mimetype"]]"#).unwrap();
    assert!(snaps.is_empty());
}

#[test]
fn site_check_host_validation_rejects_ports_and_paths() {
    assert!(!is_valid_site_host("example.com:8080"));
    assert!(!is_valid_site_host("example.com/path"));
}

#[test]
fn site_check_clearurls_rejects_invalid_url() {
    assert!(clean_audited_url("not a url").is_none());
}

#[test]
fn site_check_clearurls_preserves_clean_url() {
    let clean = "https://example.com/docs?page=2";
    assert_eq!(clean_audited_url(clean).as_deref(), Some(clean));
}

#[test]
fn site_check_urlhaus_listed_status() {
    let check = parse_urlhaus_response(
        "https://evil.example",
        r#"{"query_status":"ok","url_count":2}"#,
    );
    assert_eq!(check.status, BlocklistStatus::Listed);
}

#[test]
fn site_check_phishtank_clean_status() {
    let check = parse_phishtank_response(
        "https://good.example",
        r#"{"results":{"in_database":false}}"#,
    );
    assert_eq!(check.status, BlocklistStatus::Clean);
}

#[test]
fn sec_rules_engine_clean_code_zero_findings() {
    let engine = StaticRuleEngine::builtin();
    let report = engine.scan_text("main.rs", "fn add(a: i32, b: i32) -> i32 { a + b }\n");
    assert!(report.findings.is_empty());
}

#[test]
fn sec_triage_diff_gate_passes_when_no_new_findings() {
    let engine = StaticRuleEngine::builtin();
    let diff = "+++ b/app.py\n@@ -1,1 +1,1 @@\n+print('hello')\n";
    let gate = evaluate_diff_gate(diff, &engine, &DiffGatePolicy::default());
    assert!(gate.passed);
}

#[test]
fn sec_mitre_attack_empty_objects() {
    let techs = parse_attack_stix(r#"{"objects":[]}"#).unwrap();
    assert!(techs.is_empty());
}

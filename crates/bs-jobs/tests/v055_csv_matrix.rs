#![forbid(unsafe_code)]
//! v0.5.5 comprehensive macro-expanded CSV formula-injection neutralization matrix tests.

use bs_jobs::csv_export::{CSV_HEADERS, escape_csv_field, jobs_to_csv, normalize_for_export};
use bs_jobs::types::{JobRecord, JobTier};

macro_rules! csv_escape_cases {
    ($($name:ident => ($input:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(escape_csv_field($input), $expected, "input={:?}", $input);
            }
        )+
    };
}

// ===========================================================================
// 1. Formula injection neutralization & RFC 4180 escaping matrix
// ===========================================================================

csv_escape_cases! {
    // Direct leading formula triggers
    csv_eq_simple => ("=1+1", "'=1+1");
    csv_eq_cmd => ("=cmd|' /C calc'!A0", "'=cmd|' /C calc'!A0");
    csv_eq_sum_comma => ("=SUM(A1,B1)", "\"'=SUM(A1,B1)\"");
    csv_eq_quote => ("=CONCAT(\"a\",\"b\")", "\"'=CONCAT(\"\"a\"\",\"\"b\"\")\"");
    csv_plus_simple => ("+1+1", "'+1+1");
    csv_plus_cmd => ("+cmd|' /C calc'!A0", "'+cmd|' /C calc'!A0");
    csv_plus_phone => ("+1-800-555-0199", "'+1-800-555-0199");
    csv_minus_simple => ("-1+1", "'-1+1");
    csv_minus_cmd => ("-2+3+cmd|' /C calc'!A0", "'-2+3+cmd|' /C calc'!A0");
    csv_at_simple => ("@SUM(1+1)", "'@SUM(1+1)");
    csv_at_handle => ("@evil", "'@evil");
    csv_tab_eq => ("\t=1+1", "'\t=1+1");
    csv_tab_plain => ("\tplain", "'\tplain");
    csv_cr_eq => ("\r=1+1", "\"'\r=1+1\"");
    csv_cr_plain => ("\rplain", "\"'\rplain\"");

    // Leading spaces before formula triggers
    csv_space_eq => (" =1+1", "' =1+1");
    csv_spaces_eq => ("   =SUM(A1:A2)", "'   =SUM(A1:A2)");
    csv_space_plus => (" +1+1", "' +1+1");
    csv_spaces_plus => ("  +cmd", "'  +cmd");
    csv_space_minus => (" -1+1", "' -1+1");
    csv_spaces_minus => ("   -5", "'   -5");
    csv_space_at => (" @SUM(A1)", "' @SUM(A1)");
    csv_spaces_at => ("  @evil", "'  @evil");

    // Leading newlines / mixed whitespace before formula triggers
    csv_lf_eq => ("\n=1+1", "\"'\n=1+1\"");
    csv_lf_plus => ("\n+1+1", "\"'\n+1+1\"");
    csv_lf_minus => ("\n-1+1", "\"'\n-1+1\"");
    csv_lf_at => ("\n@evil", "\"'\n@evil\"");
    csv_crlf_eq => ("\r\n=1+1", "\"'\r\n=1+1\"");
    csv_space_tab_eq => (" \t=1+1", "' \t=1+1");
    csv_tab_space_at => ("\t @evil", "'\t @evil");
    csv_lf_space_minus => ("\n -1", "\"'\n -1\"");

    // Safe strings (must NOT be prefixed with apostrophe)
    csv_empty => ("", "");
    csv_plain => ("Senior Rust Engineer", "Senior Rust Engineer");
    csv_spaces_only => ("   ", "   ");
    csv_safe_with_inner_eq => ("a=b", "a=b");
    csv_safe_with_inner_plus => ("C++ Developer", "C++ Developer");
    csv_safe_with_inner_minus => ("full-time", "full-time");
    csv_safe_with_inner_at => ("alice@example.com", "alice@example.com");
    csv_safe_url => ("https://example.com/jobs/1?a=1", "https://example.com/jobs/1?a=1");

    // RFC 4180 quoting rules (commas, quotes, newlines)
    csv_comma => ("San Francisco, CA", "\"San Francisco, CA\"");
    csv_quote => ("say \"hi\"", "\"say \"\"hi\"\"\"");
    csv_comma_and_quote => ("\"Acme\", Inc.", "\"\"\"Acme\"\", Inc.\"");
    csv_newline_only => ("line1\nline2", "\"line1\nline2\"");
    csv_crlf_only => ("line1\r\nline2", "\"line1\r\nline2\"");
    csv_only_quotes => ("\"\"", "\"\"\"\"\"\"");

    // Unicode safety
    csv_unicode_plain => ("Développeur Rust à Montréal", "Développeur Rust à Montréal");
    csv_unicode_cjk => ("シニアエンジニア", "シニアエンジニア");
    csv_unicode_emoji => ("Rust 🦀", "Rust 🦀");
    csv_unicode_comma => ("東京, 日本", "\"東京, 日本\"");
    csv_unicode_space_eq => ("\u{00a0}=1+1", "'\u{00a0}=1+1");
}

// ===========================================================================
// 2. jobs_to_csv & normalize_for_export integration matrix
// ===========================================================================

fn sample_job(title: &str, company: &str, url: &str, tier: JobTier, score: f64) -> JobRecord {
    JobRecord {
        title: title.to_string(),
        company: company.to_string(),
        location: "Remote, Global".to_string(),
        country: "GLOBAL".to_string(),
        remote: true,
        salary_min: Some(120_000),
        salary_max: Some(180_000),
        currency: Some("USD".to_string()),
        posted: Some("2025-06-01".to_string()),
        apply_url: url.to_string(),
        source: "greenhouse:test".to_string(),
        tier,
        score,
        snippet: None,
        work_mode: Some("remote".to_string()),
        seniority: Some("senior".to_string()),
        category: Some("backend".to_string()),
        skills: vec!["rust".to_string(), "tokio".to_string()],
        employment_type: Some("full_time".to_string()),
    }
}

#[test]
fn jobs_to_csv_empty_emits_only_exact_header() {
    let csv = jobs_to_csv(&[]);
    assert_eq!(csv, format!("{}\n", CSV_HEADERS.join(",")));
}

#[test]
fn normalize_for_export_dedups_and_maps_tiers_and_rounds_score() {
    let j_ats = sample_job(
        "Role A",
        "Co One",
        "https://example.com/1?utm_source=x",
        JobTier::Ats,
        0.123456,
    );
    let j_dup = sample_job(
        "Role A",
        "Co One",
        "https://example.com/1",
        JobTier::Feed,
        0.9,
    );
    let j_feed = sample_job(
        "Role B",
        "Co Two",
        "https://example.com/2",
        JobTier::Feed,
        0.5,
    );
    let j_dork = sample_job(
        "Role C",
        "Co Three",
        "https://example.com/3",
        JobTier::Dork,
        0.77777,
    );

    let rows = normalize_for_export(&[j_ats, j_dup, j_feed, j_dork]);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].tier, "ats");
    assert_eq!(rows[0].score, 0.1235);
    assert!(!rows[0].apply_url.contains("utm_source"));
    assert_eq!(rows[0].skills, "rust; tokio");
    assert_eq!(rows[1].tier, "feed");
    assert_eq!(rows[2].tier, "dork");
    assert_eq!(rows[2].score, 0.7778);
}

#[test]
fn jobs_to_csv_neutralizes_formula_injection_in_job_fields() {
    let evil = sample_job(
        "=HYPERLINK(\"http://evil\",\"Click\")",
        "  @Evil Corp",
        "https://example.com/apply",
        JobTier::Ats,
        1.0,
    );
    let csv = jobs_to_csv(&[evil]);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(
        lines[1].starts_with("\"'=HYPERLINK(\"\"http://evil\"\",\"\"Click\"\")\",'@Evil Corp,")
    );
}

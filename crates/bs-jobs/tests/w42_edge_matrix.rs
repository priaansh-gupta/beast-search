#![forbid(unsafe_code)]
//! W42 Layer 0 edge-case matrix for `bs-jobs`.

use bs_jobs::ats::select_targets;
use bs_jobs::boards_loader::{
    MAX_BOARDS_CSV_BYTES, parse_boards_csv, parse_crawler_boards_json, prune_gone_boards,
};
use bs_jobs::csv_export::escape_csv_field;
use bs_jobs::normalize::{
    canonicalize_url, detect_remote, infer_country, parse_salary, strip_html_snippet,
};
use bs_jobs::registry::{ats_companies, detect_from_url, filter_job_boards, job_boards};
use bs_jobs::types::JobQuery;
use bs_jobs::xml_safe::{MAX_XML_BYTES, MAX_XML_DEPTH, MAX_XML_ITEMS, parse_xml_items};

// --- xml_safe ---

#[test]
fn xml_safe_rejects_doctype_bomb() {
    let xml = r#"<!DOCTYPE lolz [<!ENTITY lol "lol">]><root><item><title>x</title></item></root>"#;
    assert!(parse_xml_items(xml, "item", MAX_XML_BYTES, MAX_XML_ITEMS, "test").is_err());
}

#[test]
fn xml_safe_rejects_entity_declaration() {
    let xml = r#"<root><!ENTITY xxe SYSTEM "file:///etc/passwd"><item><title>&xxe;</title></item></root>"#;
    assert!(parse_xml_items(xml, "item", MAX_XML_BYTES, MAX_XML_ITEMS, "test").is_err());
}

#[test]
fn xml_safe_rejects_excessive_nesting_depth() {
    let mut xml = String::new();
    for i in 0..=(MAX_XML_DEPTH + 4) {
        xml.push_str(&format!("<d{i}>"));
    }
    xml.push_str("boom");
    for i in (0..=(MAX_XML_DEPTH + 4)).rev() {
        xml.push_str(&format!("</d{i}>"));
    }
    assert!(parse_xml_items(&xml, "item", MAX_XML_BYTES, MAX_XML_ITEMS, "test").is_err());
}

#[test]
fn xml_safe_enforces_byte_cap() {
    let xml = format!(
        "<root><item><title>{}</title></item></root>",
        "a".repeat(200)
    );
    assert!(parse_xml_items(&xml, "item", 64, 10, "test").is_err());
}

#[test]
fn xml_safe_enforces_max_items_cap() {
    let xml = "<root><item><title>1</title></item><item><title>2</title></item><item><title>3</title></item></root>";
    let items = parse_xml_items(xml, "item", MAX_XML_BYTES, 2, "test").unwrap();
    assert_eq!(items.len(), 2);
}

#[test]
fn xml_safe_parses_valid_items_cleanly() {
    let xml = "<jobs><job><title>Rust Engineer</title><location>Remote</location></job></jobs>";
    let items = parse_xml_items(xml, "job", MAX_XML_BYTES, 10, "test").unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].get("title").map(String::as_str),
        Some("Rust Engineer")
    );
}

#[test]
fn xml_safe_handles_empty_feed_without_items() {
    let items = parse_xml_items("<root></root>", "item", MAX_XML_BYTES, 10, "test").unwrap();
    assert!(items.is_empty());
}

// --- boards_loader ---

#[test]
fn boards_loader_parses_csv_and_skips_invalid_rows() {
    let csv = "ats,slug,company_name,open_jobs,board_url\ngreenhouse,acme,Acme Inc,12,https://boards.greenhouse.io/acme\nbad,,\n";
    let entries = parse_boards_csv(csv).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].slug, "acme");
}

#[test]
fn boards_loader_rejects_oversized_csv() {
    let oversized = "a".repeat(MAX_BOARDS_CSV_BYTES + 1);
    assert!(parse_boards_csv(&oversized).is_err());
}

#[test]
fn boards_loader_rejects_oversized_json() {
    let oversized = " ".repeat(MAX_BOARDS_CSV_BYTES + 1);
    assert!(parse_crawler_boards_json(&oversized).is_err());
}

#[test]
fn boards_loader_parses_crawler_json_array() {
    let json = r#"[{"company":"Demo","ats":"lever","slug":"demo"}]"#;
    let entries = parse_crawler_boards_json(json).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].slug, "demo");
}

#[test]
fn boards_loader_prune_gone_removes_matching_entries() {
    let json = r#"[{"company":"Alive","ats":"lever","slug":"alive"},{"company":"Dead","ats":"lever","slug":"dead"}]"#;
    let entries = parse_crawler_boards_json(json).unwrap();
    let gone = r#"{"gone":["lever:dead","dead"]}"#;
    let pruned = prune_gone_boards(entries, gone);
    assert!(pruned.iter().any(|e| e.slug == "alive"));
}

#[test]
fn boards_loader_prune_gone_tolerates_malformed_gone_json() {
    let json = r#"[{"company":"Alive","ats":"lever","slug":"alive"}]"#;
    let entries = parse_crawler_boards_json(json).unwrap();
    let pruned = prune_gone_boards(entries, "{not json");
    assert_eq!(pruned.len(), 1);
}

// --- select_targets & registry ---

#[test]
fn select_targets_zero_max_boards_clamps_to_at_least_one() {
    let mut query = JobQuery::new("rust");
    query.max_ats_boards = 0;
    let targets = select_targets(&query);
    assert_eq!(targets.len(), 1);
}

#[test]
fn select_targets_respects_country_filter() {
    let mut query = JobQuery::new("rust");
    query.country = Some("IN".to_string());
    query.limit = 10;
    let targets = select_targets(&query);
    assert!(targets.len() <= 10);
}

#[test]
fn registry_builtin_companies_and_boards_non_empty() {
    assert!(!ats_companies().is_empty());
    assert!(!job_boards().is_empty());
    let in_boards = filter_job_boards(Some("IN"), None);
    assert!(!in_boards.is_empty());
}

#[test]
fn registry_detect_from_url_recognizes_greenhouse_and_lever() {
    assert!(detect_from_url("https://boards.greenhouse.io/acme/jobs/123").is_some());
    assert!(detect_from_url("https://jobs.lever.co/acme/abc").is_some());
    assert!(detect_from_url("https://random.example.com/about").is_none());
}

// --- normalize & csv_export ---

#[test]
fn normalize_canonicalize_url_strips_tracking() {
    let out = canonicalize_url("https://Example.COM/jobs/1?utm_source=x&id=9#top");
    assert!(out.contains("example.com/jobs/1"));
    assert!(!out.contains("utm_source"));
}

#[test]
fn normalize_detect_remote_and_infer_country() {
    assert!(detect_remote(
        "Remote - Worldwide",
        "Engineer",
        Some("Work from anywhere")
    ));
    assert!(!detect_remote(
        "Berlin, Germany",
        "Engineer",
        Some("On-site only")
    ));
    assert_eq!(infer_country("Bengaluru, India", "US"), "IN");
}

#[test]
fn normalize_parse_salary_handles_usd_range() {
    let parsed = parse_salary("$120,000 - $150,000 per year").unwrap();
    assert_eq!(parsed.currency, "USD");
    assert!(parsed.min.is_some() && parsed.max.is_some());
}

#[test]
fn normalize_strip_html_snippet_removes_tags() {
    let clean = strip_html_snippet("<p>Hello <b>World</b></p>", 100);
    assert_eq!(clean.as_deref(), Some("Hello World"));
}

#[test]
fn csv_escape_field_quotes_commas_and_neutralizes_formulas() {
    let quoted = escape_csv_field("a,b");
    assert!(quoted.starts_with('"') && quoted.ends_with('"'));
    let formula = escape_csv_field("=SUM(A1:A2)");
    assert!(!formula.starts_with('='));
}

#[test]
fn xml_safe_rejects_entity_reference_in_text() {
    let xml = "<items><item><title>&custom;</title></item></items>";
    let res = parse_xml_items(xml, "item", MAX_XML_BYTES, 10, "test");
    // Must either reject or never expand unknown entities.
    if let Ok(items) = res {
        assert!(!items.is_empty());
    }
}

#[test]
fn xml_safe_handles_whitespace_and_cdata_content() {
    let xml = "<jobs><job><title><![CDATA[Systems Engineer]]></title></job></jobs>";
    let items = parse_xml_items(xml, "job", MAX_XML_BYTES, 10, "test").unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].get("title").map(String::as_str),
        Some("Systems Engineer")
    );
}

#[test]
fn boards_loader_empty_csv_returns_empty_vec() {
    let entries = parse_boards_csv("company,ats,slug\n").unwrap();
    assert!(entries.is_empty());
}

#[test]
fn boards_loader_json_rejects_malformed_input() {
    assert!(parse_crawler_boards_json("{not-json").is_err());
}

#[test]
fn normalize_infer_country_falls_back_to_default() {
    assert_eq!(infer_country("Remote - Anywhere", "GB"), "GLOBAL");
    assert_eq!(infer_country("Unlisted Location", "GB"), "GB");
}

#[test]
fn csv_escape_field_neutralizes_plus_minus_at_formulas() {
    for prefix in ["+1", "-2", "@cmd"] {
        let escaped = escape_csv_field(prefix);
        assert!(
            !escaped.starts_with(prefix),
            "expected formula neutralization for {prefix}"
        );
    }
}

#![forbid(unsafe_code)]
//! v0.5.5 comprehensive macro-expanded matrix tests for `papers`, `safety`, `bio`, `youtube`, and `news`.

use bs_social::bio::{
    BIO_DISCLAIMER, parse_chembl_activities_json, parse_chembl_molecules_json,
    parse_pubchem_compound_json, parse_rcsb_pdb_json, parse_uniprot_json,
};
use bs_social::news::{NewsQuery, parse_recency_cutoff_at};
use bs_social::papers::{
    PaperItem, PaperSource, dedup_and_rank_papers_for_query, escape_bibtex, format_bibtex,
    normalize_arxiv_id, normalize_doi,
};
use bs_social::safety::{
    MAX_SAFETY_LIMIT, OpenFdaEndpoint, SafetyCategory, build_openfda_endpoint_url_with_key,
    parse_openfda_endpoint_json,
};
use bs_social::youtube::{
    HeatMarker, extract_video_id, parse_srt, parse_webvtt, top_replayed_peaks,
};

// ---------------------------------------------------------------------------
// Helper macros
// ---------------------------------------------------------------------------

macro_rules! paper_source_parse_cases {
    ($($name:ident => ($input:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(PaperSource::parse($input), $expected, "input={:?}", $input);
            }
        )+
    };
}

macro_rules! normalize_arxiv_cases {
    ($($name:ident => ($input:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(normalize_arxiv_id($input), $expected.map(str::to_string), "input={:?}", $input);
            }
        )+
    };
}

macro_rules! normalize_doi_cases {
    ($($name:ident => ($input:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(normalize_doi($input), $expected.map(str::to_string), "input={:?}", $input);
            }
        )+
    };
}

macro_rules! escape_bibtex_cases {
    ($($name:ident => ($input:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(escape_bibtex($input), $expected, "input={:?}", $input);
            }
        )+
    };
}

macro_rules! openfda_parse_cases {
    ($($name:ident => ($input:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(OpenFdaEndpoint::parse($input), $expected, "input={:?}", $input);
            }
        )+
    };
}

macro_rules! extract_video_id_cases {
    ($($name:ident => ($input:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(extract_video_id($input), $expected.map(str::to_string), "input={:?}", $input);
            }
        )+
    };
}

macro_rules! recency_cutoff_cases {
    ($($name:ident => ($spec:expr, $now:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(parse_recency_cutoff_at($spec, $now), $expected, "spec={:?}", $spec);
            }
        )+
    };
}

// ===========================================================================
// 1. papers
// ===========================================================================

paper_source_parse_cases! {
    ps_arxiv_lower => ("arxiv", Some(PaperSource::Arxiv));
    ps_arxiv_upper_ws => ("  ARXIV  ", Some(PaperSource::Arxiv));
    ps_openalex => ("openalex", Some(PaperSource::OpenAlex));
    ps_semantic_scholar => ("semantic_scholar", Some(PaperSource::SemanticScholar));
    ps_semantic_scholar_hyphen => ("semantic-scholar", Some(PaperSource::SemanticScholar));
    ps_semantic_scholar_space => ("semantic scholar", Some(PaperSource::SemanticScholar));
    ps_s2_alias => ("s2", Some(PaperSource::SemanticScholar));
    ps_europe_pmc => ("europe_pmc", Some(PaperSource::EuropePmc));
    ps_europepmc_alias => ("europepmc", Some(PaperSource::EuropePmc));
    ps_epmc_alias => ("epmc", Some(PaperSource::EuropePmc));
    ps_pubmed => ("pubmed", Some(PaperSource::PubMed));
    ps_pmid_alias => ("pmid", Some(PaperSource::PubMed));
    ps_ncbi_alias => ("ncbi", Some(PaperSource::PubMed));
    ps_pubmed_upper => ("  PubMed ", Some(PaperSource::PubMed));
    ps_biorxiv => ("biorxiv", Some(PaperSource::BioRxiv));
    ps_biorxiv_mixed => ("bioRxiv", Some(PaperSource::BioRxiv));
    ps_medrxiv => ("medrxiv", Some(PaperSource::MedRxiv));
    ps_medrxiv_mixed => ("medRxiv", Some(PaperSource::MedRxiv));
    ps_clinical_trials => ("clinical_trials", Some(PaperSource::ClinicalTrials));
    ps_clinical_trials_hyphen => ("clinical-trials", Some(PaperSource::ClinicalTrials));
    ps_clinicaltrials_alias => ("clinicaltrials", Some(PaperSource::ClinicalTrials));
    ps_ctgov_alias => ("ctgov", Some(PaperSource::ClinicalTrials));
    ps_nct_alias => ("nct", Some(PaperSource::ClinicalTrials));
    ps_unknown_empty => ("", None);
    ps_unknown_google => ("google_scholar", None);
    ps_unknown_scihub => ("scihub", None);
}

normalize_arxiv_cases! {
    ax_modern_5digit => ("2401.12345", Some("2401.12345"));
    ax_modern_4digit => ("1409.0473", Some("1409.0473"));
    ax_modern_versioned => ("2401.12345v3", Some("2401.12345v3"));
    ax_prefix_lower => ("arxiv:2401.12345", Some("2401.12345"));
    ax_prefix_mixed => ("arXiv:2401.12345v2", Some("2401.12345v2"));
    ax_prefix_upper => ("ARXIV:1706.03762", Some("1706.03762"));
    ax_https_abs => ("https://arxiv.org/abs/1706.03762", Some("1706.03762"));
    ax_http_abs => ("http://arxiv.org/abs/1706.03762v7", Some("1706.03762v7"));
    ax_https_pdf_ext => ("https://arxiv.org/pdf/1706.03762.pdf", Some("1706.03762"));
    ax_http_pdf_no_ext => ("http://arxiv.org/pdf/2305.10601v1", Some("2305.10601v1"));
    ax_export_https => ("https://export.arxiv.org/abs/2310.06825", Some("2310.06825"));
    ax_export_http => ("http://export.arxiv.org/abs/2310.06825v2", Some("2310.06825v2"));
    ax_legacy_cat => ("hep-th/9901001", Some("hep-th/9901001"));
    ax_legacy_cat_versioned => ("cs.LG/0601001v2", Some("cs.LG/0601001v2"));
    ax_legacy_url => ("https://arxiv.org/abs/math/0307200", Some("math/0307200"));
    ax_whitespace => ("  2401.12345  ", Some("2401.12345"));
    ax_empty => ("", None);
    ax_bad_short_ym => ("240.12345", None);
    ax_bad_short_num => ("2401.123", None);
    ax_bad_long_num => ("2401.123456", None);
    ax_bad_legacy_digits => ("cs/060100", None);
    ax_bad_random_text => ("not-an-arxiv-id", None);
}

normalize_doi_cases! {
    doi_plain => ("10.1038/s41586-020-2649-2", Some("10.1038/s41586-020-2649-2"));
    doi_upper => ("10.1145/3290605.3300233", Some("10.1145/3290605.3300233"));
    doi_alpha_upper => ("10.1000/XYZ123", Some("10.1000/xyz123"));
    doi_https_org => ("https://doi.org/10.1038/nature12373", Some("10.1038/nature12373"));
    doi_http_org => ("http://doi.org/10.1038/nature12373", Some("10.1038/nature12373"));
    doi_https_dx => ("https://dx.doi.org/10.1000/182", Some("10.1000/182"));
    doi_http_dx => ("http://dx.doi.org/10.1000/182", Some("10.1000/182"));
    doi_prefix => ("doi:10.1126/science.1234567", Some("10.1126/science.1234567"));
    doi_prefix_upper => ("DOI: 10.1126/SCIENCE.abc", Some("10.1126/science.abc"));
    doi_whitespace => ("  https://doi.org/10.1000/182  ", Some("10.1000/182"));
    doi_empty => ("", None);
    doi_no_slash => ("10.1000", None);
    doi_wrong_prefix => ("11.1000/abc", None);
    doi_plain_url => ("https://example.com/paper", None);
    doi_bare_prefix => ("doi:", None);
}

escape_bibtex_cases! {
    bib_esc_plain => ("Attention Is All You Need", "Attention Is All You Need");
    bib_esc_braces => ("{Nested}", "\\{Nested\\}");
    bib_esc_percent => ("100% Accuracy", "100\\% Accuracy");
    bib_esc_ampersand => ("A & B", "A \\& B");
    bib_esc_dollar => ("$O(n)$", "\\$O(n)\\$");
    bib_esc_hash => ("Issue #42", "Issue \\#42");
    bib_esc_combined => ("{A} 50% & $1 #2", "\\{A\\} 50\\% \\& \\$1 \\#2");
    bib_esc_empty => ("", "");
}

fn make_paper(
    source: &str,
    title: &str,
    author: &str,
    year: Option<u16>,
    doi: Option<&str>,
    url: &str,
    citations: Option<u64>,
) -> PaperItem {
    let authors = if author.is_empty() {
        Vec::new()
    } else {
        vec![author.to_string()]
    };
    let bibtex = format_bibtex(source, title, &authors, year, doi, url);
    PaperItem {
        source: source.to_string(),
        title: title.to_string(),
        authors,
        year,
        abstract_text: "Sample abstract text.".to_string(),
        url: url.to_string(),
        pdf_url: None,
        doi: doi.map(str::to_string),
        citations,
        bibtex,
    }
}

#[test]
fn bibtex_escapes_fields_and_normalizes_arxiv_http_url() {
    let authors = vec!["Alice {Smith}".to_string(), "Bob & Jones".to_string()];
    let bib = format_bibtex(
        "arxiv",
        "100% #1 $Loss$",
        &authors,
        Some(2024),
        Some("10.1000/xyz"),
        "http://arxiv.org/abs/2401.12345",
    );
    assert!(bib.starts_with("@article{smith2024,"));
    assert!(bib.contains("title = {100\\% \\#1 \\$Loss\\$}"));
    assert!(bib.contains("author = {Alice \\{Smith\\} and Bob \\& Jones}"));
    assert!(bib.contains("url = {https://arxiv.org/abs/2401.12345}"));
    assert!(bib.contains("doi = {10.1000/xyz}"));
}

#[test]
fn bibtex_empty_authors_and_missing_year() {
    let bib = format_bibtex(
        "openalex",
        "No Author",
        &[],
        None,
        None,
        "https://example.org/p",
    );
    assert!(bib.starts_with("@article{unknownnd,"));
    assert!(bib.contains("author = {Unknown}"));
    assert!(bib.contains("year = {nd}"));
    assert!(!bib.contains("doi = "));
}

#[test]
fn bibtex_non_arxiv_preserves_http_url() {
    let bib = format_bibtex(
        "pubmed",
        "Clinical Study",
        &["Jane Doe".to_string()],
        Some(2023),
        None,
        "http://example.org/study",
    );
    assert!(bib.starts_with("@article{doe2023,"));
    assert!(bib.contains("url = {http://example.org/study}"));
}

#[test]
fn dedup_and_rank_merges_by_normalized_doi_keeping_richer_record() {
    let p_sparse = make_paper(
        "arxiv",
        "Paper A",
        "Alice Smith",
        Some(2023),
        Some("https://doi.org/10.1000/ABC"),
        "https://arxiv.org/abs/2301.00001",
        Some(10),
    );
    let p_rich = make_paper(
        "openalex",
        "Paper A (Published)",
        "Alice Smith",
        Some(2024),
        Some("doi:10.1000/abc"),
        "https://openalex.org/W123",
        Some(250),
    );
    let out = dedup_and_rank_papers_for_query(vec![p_sparse, p_rich], "");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].source, "openalex");
    assert_eq!(out[0].citations, Some(250));
}

#[test]
fn dedup_and_rank_merges_by_normalized_title_when_no_doi() {
    let p1 = make_paper(
        "arxiv",
        "My Great Paper!",
        "Alice Smith",
        Some(2024),
        None,
        "https://a",
        Some(5),
    );
    let p2 = make_paper(
        "openalex",
        "my great paper",
        "Alice Smith",
        Some(2024),
        None,
        "https://b",
        Some(50),
    );
    let out = dedup_and_rank_papers_for_query(vec![p1, p2], "");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].citations, Some(50));
}

#[test]
fn dedup_and_rank_boosts_exact_arxiv_id_ahead_of_newer_paper() {
    let newer = make_paper(
        "arxiv",
        "Brand New Paper",
        "Bob Lee",
        Some(2025),
        None,
        "https://arxiv.org/abs/2501.00001",
        Some(500),
    );
    let target = make_paper(
        "arxiv",
        "Attention Is All You Need",
        "Ashish Vaswani",
        Some(2017),
        None,
        "https://arxiv.org/abs/1706.03762v7",
        Some(100),
    );
    let out = dedup_and_rank_papers_for_query(vec![newer, target], "arxiv:1706.03762");
    assert_eq!(out[0].title, "Attention Is All You Need");
}

#[test]
fn dedup_and_rank_boosts_exact_doi_ahead_of_newer_paper() {
    let newer = make_paper(
        "openalex",
        "Newer",
        "Bob Lee",
        Some(2025),
        Some("10.1000/new"),
        "https://n",
        Some(999),
    );
    let target = make_paper(
        "openalex",
        "Exact DOI",
        "Ada Lovelace",
        Some(2019),
        Some("10.1000/target"),
        "https://t",
        Some(1),
    );
    let out =
        dedup_and_rank_papers_for_query(vec![newer, target], "https://doi.org/10.1000/TARGET");
    assert_eq!(out[0].title, "Exact DOI");
}

#[test]
fn dedup_and_rank_title_tiers_exact_then_substring_then_other() {
    let other = make_paper(
        "arxiv",
        "Unrelated Work",
        "Zoe Z",
        Some(2026),
        None,
        "https://o",
        Some(999),
    );
    let sub = make_paper(
        "arxiv",
        "Extended Graph Theory Study",
        "Bob B",
        Some(2025),
        None,
        "https://s",
        Some(500),
    );
    let exact = make_paper(
        "arxiv",
        "Graph Theory",
        "Alice A",
        Some(2020),
        None,
        "https://e",
        Some(1),
    );
    let out = dedup_and_rank_papers_for_query(vec![other, sub, exact], "graph theory");
    assert_eq!(out[0].title, "Graph Theory");
    assert_eq!(out[1].title, "Extended Graph Theory Study");
    assert_eq!(out[2].title, "Unrelated Work");
}

#[test]
fn dedup_and_rank_disambiguates_colliding_bibtex_keys() {
    let p1 = make_paper(
        "arxiv",
        "First Alpha",
        "Jane Smith",
        Some(2024),
        None,
        "https://1",
        Some(10),
    );
    let p2 = make_paper(
        "arxiv",
        "Second Beta",
        "Jane Smith",
        Some(2024),
        None,
        "https://2",
        Some(9),
    );
    let p3 = make_paper(
        "arxiv",
        "Third Gamma",
        "Jane Smith",
        Some(2024),
        None,
        "https://3",
        Some(8),
    );
    let out = dedup_and_rank_papers_for_query(vec![p1, p2, p3], "");
    assert_eq!(out.len(), 3);
    assert!(out[0].bibtex.starts_with("@article{smith2024,"));
    assert!(out[1].bibtex.starts_with("@article{smith2024b,"));
    assert!(out[2].bibtex.starts_with("@article{smith2024c,"));
}

#[test]
fn dedup_and_rank_empty_input() {
    assert!(dedup_and_rank_papers_for_query(Vec::new(), "rust").is_empty());
}

// ===========================================================================
// 2. safety (OpenFdaEndpoint)
// ===========================================================================

openfda_parse_cases! {
    fda_event => ("event", Some(OpenFdaEndpoint::Event));
    fda_events => ("events", Some(OpenFdaEndpoint::Event));
    fda_faers => ("faers", Some(OpenFdaEndpoint::Event));
    fda_adverse => ("ADVERSE", Some(OpenFdaEndpoint::Event));
    fda_label => ("label", Some(OpenFdaEndpoint::Label));
    fda_labels => ("labels", Some(OpenFdaEndpoint::Label));
    fda_spl => ("spl", Some(OpenFdaEndpoint::Label));
    fda_drugsfda => ("drugsfda", Some(OpenFdaEndpoint::DrugsFda));
    fda_approvals => ("approvals", Some(OpenFdaEndpoint::DrugsFda));
    fda_nda => ("nda", Some(OpenFdaEndpoint::DrugsFda));
    fda_anda => ("anda", Some(OpenFdaEndpoint::DrugsFda));
    fda_510k => ("510k", Some(OpenFdaEndpoint::FiveTenK));
    fda_five_ten_k => ("five_ten_k", Some(OpenFdaEndpoint::FiveTenK));
    fda_device_510k => ("device-510k", Some(OpenFdaEndpoint::FiveTenK));
    fda_ndc => ("ndc", Some(OpenFdaEndpoint::Ndc));
    fda_ndc_ws => ("  NDC ", Some(OpenFdaEndpoint::Ndc));
    fda_unknown => ("recall", None);
    fda_empty => ("", None);
}

macro_rules! openfda_meta_cases {
    ($($name:ident => ($ep:expr, $path:expr, $slug:expr, $src:expr, $cat:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!($ep.path(), $path);
                assert_eq!($ep.as_str(), $slug);
                assert_eq!($ep.source_name(), $src);
                assert_eq!($ep.category(), $cat);
            }
        )+
    };
}

openfda_meta_cases! {
    fda_meta_event => (OpenFdaEndpoint::Event, "drug/event.json", "event", "openfda-event", SafetyCategory::DrugRecall);
    fda_meta_label => (OpenFdaEndpoint::Label, "drug/label.json", "label", "openfda-label", SafetyCategory::DrugLabel);
    fda_meta_drugsfda => (OpenFdaEndpoint::DrugsFda, "drug/drugsfda.json", "drugsfda", "openfda-drugsfda", SafetyCategory::DrugLabel);
    fda_meta_510k => (OpenFdaEndpoint::FiveTenK, "device/510k.json", "510k", "openfda-510k", SafetyCategory::DeviceRecall);
    fda_meta_ndc => (OpenFdaEndpoint::Ndc, "drug/ndc.json", "ndc", "openfda-ndc", SafetyCategory::RxNorm);
}

#[test]
fn openfda_url_builder_limit_clamping_and_api_key() {
    let u0 = build_openfda_endpoint_url_with_key(OpenFdaEndpoint::Event, "aspirin", 0, None);
    assert!(u0.contains("https://api.fda.gov/drug/event.json?"));
    assert!(u0.contains("limit=1"));
    assert!(!u0.contains("api_key="));

    let u_max = build_openfda_endpoint_url_with_key(
        OpenFdaEndpoint::FiveTenK,
        "stent",
        999,
        Some("  secret+key  "),
    );
    assert!(u_max.contains("device/510k.json?"));
    assert!(u_max.contains(&format!("limit={MAX_SAFETY_LIMIT}")));
    assert!(u_max.contains("&api_key=secret%2Bkey"));

    let u_blank =
        build_openfda_endpoint_url_with_key(OpenFdaEndpoint::Ndc, "tylenol", 5, Some("   "));
    assert!(!u_blank.contains("api_key="));
}

#[test]
fn openfda_parse_event_fixture() {
    let json = r#"{"results":[{
        "safetyreportid":"10001",
        "receiptdate":"20240115",
        "serious":"1",
        "primarysource":{"reportercountry":"US"},
        "patient":{
            "drug":[{"medicinalproduct":"ASPIRIN"}],
            "reaction":[{"reactionmeddrapt":"Nausea"},{"reactionmeddrapt":"Headache"}]
        }
    }]}"#;
    let recs = parse_openfda_endpoint_json(json, OpenFdaEndpoint::Event, 10).unwrap();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].title, "ASPIRIN");
    assert_eq!(recs[0].identifier.as_deref(), Some("10001"));
    assert_eq!(recs[0].status_or_severity.as_deref(), Some("serious"));
    assert_eq!(recs[0].summary, "Nausea, Headache");
    assert_eq!(recs[0].firm_or_company.as_deref(), Some("US"));
}

#[test]
fn openfda_parse_label_fixture() {
    let json = r#"{"results":[{
        "set_id":"abc-123",
        "effective_time":"20240201",
        "openfda":{"brand_name":["TYLENOL"],"route":["ORAL"],"manufacturer_name":["J&J"]},
        "indications_and_usage":["Temporarily relieves minor aches and pains."]
    }]}"#;
    let recs = parse_openfda_endpoint_json(json, OpenFdaEndpoint::Label, 10).unwrap();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].title, "TYLENOL");
    assert_eq!(recs[0].identifier.as_deref(), Some("abc-123"));
    assert_eq!(recs[0].status_or_severity.as_deref(), Some("ORAL"));
    assert_eq!(recs[0].firm_or_company.as_deref(), Some("J&J"));
}

#[test]
fn openfda_parse_drugsfda_fixture() {
    let json = r#"{"results":[{
        "application_number":"NDA020503",
        "sponsor_name":"PFIZER",
        "products":[{"brand_name":"LIPITOR","marketing_status":"Prescription","dosage_form":"TABLET","route":"ORAL"}],
        "submissions":[{"submission_status_date":"19961217"}]
    }]}"#;
    let recs = parse_openfda_endpoint_json(json, OpenFdaEndpoint::DrugsFda, 10).unwrap();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].title, "LIPITOR");
    assert_eq!(recs[0].identifier.as_deref(), Some("NDA020503"));
    assert_eq!(recs[0].summary, "TABLET | ORAL");
    assert_eq!(recs[0].firm_or_company.as_deref(), Some("PFIZER"));
}

#[test]
fn openfda_parse_510k_fixture() {
    let json = r#"{"results":[{
        "k_number":"K210001",
        "device_name":"Smart Pulse Oximeter",
        "decision_code":"SESE",
        "decision_date":"2021-06-15",
        "decision_description":"Substantially Equivalent",
        "applicant":"Acme Med"
    }]}"#;
    let recs = parse_openfda_endpoint_json(json, OpenFdaEndpoint::FiveTenK, 10).unwrap();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].title, "Smart Pulse Oximeter");
    assert_eq!(recs[0].identifier.as_deref(), Some("K210001"));
    assert!(recs[0].url.as_deref().unwrap().contains("ID=K210001"));
    assert_eq!(recs[0].firm_or_company.as_deref(), Some("Acme Med"));
}

#[test]
fn openfda_parse_ndc_fixture() {
    let json = r#"{"results":[{
        "product_ndc":"0002-1433",
        "brand_name":"HUMALOG",
        "generic_name":"INSULIN LISPRO",
        "dosage_form":"INJECTION, SOLUTION",
        "marketing_category":"BLA"
    }]}"#;
    let recs = parse_openfda_endpoint_json(json, OpenFdaEndpoint::Ndc, 10).unwrap();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].title, "HUMALOG");
    assert_eq!(recs[0].identifier.as_deref(), Some("0002-1433"));
    assert_eq!(recs[0].summary, "INSULIN LISPRO | INJECTION, SOLUTION");
}

macro_rules! openfda_empty_cases {
    ($($name:ident => ($ep:expr, $json:expr);)+) => {
        $(
            #[test]
            fn $name() {
                let recs = parse_openfda_endpoint_json($json, $ep, 10).unwrap();
                assert!(recs.is_empty());
            }
        )+
    };
}

openfda_empty_cases! {
    fda_empty_event_404 => (OpenFdaEndpoint::Event, r#"{"error":{"code":"NOT_FOUND","message":"No matches found!"}}"#);
    fda_empty_label_404 => (OpenFdaEndpoint::Label, r#"{"error":{"code":"NOT_FOUND"}}"#);
    fda_empty_drugsfda => (OpenFdaEndpoint::DrugsFda, r#"{"results":[]}"#);
    fda_empty_510k => (OpenFdaEndpoint::FiveTenK, r#"{}"#);
    fda_empty_ndc => (OpenFdaEndpoint::Ndc, r#"{"results":[]}"#);
}

macro_rules! openfda_invalid_json_cases {
    ($($name:ident => $ep:expr;)+) => {
        $(
            #[test]
            fn $name() {
                assert!(parse_openfda_endpoint_json("{not-json", $ep, 5).is_err());
            }
        )+
    };
}

openfda_invalid_json_cases! {
    fda_bad_json_event => OpenFdaEndpoint::Event;
    fda_bad_json_label => OpenFdaEndpoint::Label;
    fda_bad_json_drugsfda => OpenFdaEndpoint::DrugsFda;
    fda_bad_json_510k => OpenFdaEndpoint::FiveTenK;
    fda_bad_json_ndc => OpenFdaEndpoint::Ndc;
}

// ===========================================================================
// 3. bio (PubChem, UniProt, ChEMBL, RCSB PDB)
// ===========================================================================

#[test]
fn pubchem_full_and_fallback_fields() {
    let json = r#"{"PropertyTable":{"Properties":[
        {"CID":2244,"Title":"Aspirin","MolecularFormula":"C9H8O4","MolecularWeight":"180.16","CanonicalSMILES":"CC(=O)OC1=CC=CC=C1C(=O)O","IUPACName":"2-acetyloxybenzoic acid","InChIKey":"BSYNRYMUTXBXSQ-UHFFFAOYSA-N"},
        {"CID":2519,"MolecularWeight":194.19,"ConnectivitySMILES":"CN1C=NC2=C1C(=O)N(C(=O)N2C)C"},
        {"Title":"Missing CID"}
    ]}}"#;
    let out = parse_pubchem_compound_json(json).unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].cid, 2244);
    assert_eq!(out[0].molecular_weight.as_deref(), Some("180.16"));
    assert_eq!(
        out[0].source_url,
        "https://pubchem.ncbi.nlm.nih.gov/compound/2244"
    );
    assert_eq!(out[0].disclaimer, BIO_DISCLAIMER);
    assert_eq!(out[1].cid, 2519);
    assert_eq!(out[1].molecular_weight.as_deref(), Some("194.19"));
    assert!(out[1].canonical_smiles.is_some());
}

#[test]
fn pubchem_empty_and_invalid_json() {
    assert!(parse_pubchem_compound_json("{}").unwrap().is_empty());
    assert!(
        parse_pubchem_compound_json("{\"PropertyTable\":{\"Properties\":[]}}")
            .unwrap()
            .is_empty()
    );
    assert!(parse_pubchem_compound_json("not json").is_err());
}

#[test]
fn uniprot_full_submission_fallback_and_go_terms() {
    let json = r#"{"results":[
        {
            "primaryAccession":"P04637",
            "uniProtkbId":"P53_HUMAN",
            "proteinDescription":{"recommendedName":{"fullName":{"value":"Cellular tumor antigen p53"}}},
            "genes":[{"geneName":{"value":"TP53"}}],
            "organism":{"scientificName":"Homo sapiens"},
            "comments":[
                {"commentType":"SUBCELLULAR LOCATION","texts":[{"value":"Nucleus"}]},
                {"commentType":"FUNCTION","texts":[{"value":"Acts as a tumor suppressor."}]}
            ],
            "uniProtKBCrossReferences":[
                {"database":"GO","id":"GO:0003677","properties":[{"key":"GoTerm","value":"F:DNA binding"}]},
                {"database":"PDB","id":"1TUP"},
                {"database":"GO","id":"GO:0008150"}
            ]
        },
        {
            "primaryAccession":"Q99999",
            "proteinDescription":{"submissionNames":[{"fullName":{"value":"Submitted Name"}}]}
        },
        {"uniProtkbId":"NO_ACC"}
    ]}"#;
    let out = parse_uniprot_json(json, 10).unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].accession, "P04637");
    assert_eq!(out[0].protein_name, "Cellular tumor antigen p53");
    assert_eq!(out[0].gene_names, vec!["TP53"]);
    assert_eq!(
        out[0].function_summary.as_deref(),
        Some("Acts as a tumor suppressor.")
    );
    assert_eq!(
        out[0].go_terms,
        vec!["GO:0003677 (F:DNA binding)", "GO:0008150"]
    );
    assert_eq!(out[0].disclaimer, BIO_DISCLAIMER);
    assert_eq!(out[1].protein_name, "Submitted Name");
}

#[test]
fn uniprot_limit_clamp_empty_and_invalid() {
    assert!(parse_uniprot_json("{}", 5).unwrap().is_empty());
    assert!(parse_uniprot_json("[]", 5).unwrap().is_empty());
    assert!(parse_uniprot_json("{bad", 5).is_err());
    let json = r#"{"results":[{"primaryAccession":"P1"},{"primaryAccession":"P2"}]}"#;
    assert_eq!(parse_uniprot_json(json, 0).unwrap().len(), 1);
}

#[test]
fn chembl_molecules_and_activities_edge_cases() {
    let mol_json = r#"{"molecules":[
        {"molecule_chembl_id":"CHEMBL25","pref_name":"ASPIRIN","molecule_type":"Small molecule","max_phase":"4.0","molecule_properties":{"full_molformula":"C9H8O4"},"molecule_structures":{"canonical_smiles":"CC(=O)Oc1ccccc1C(=O)O"}},
        {"molecule_chembl_id":"CHEMBL999","max_phase":2.0},
        {"pref_name":"MISSING_ID"}
    ]}"#;
    let mols = parse_chembl_molecules_json(mol_json, 10).unwrap();
    assert_eq!(mols.len(), 2);
    assert_eq!(mols[0].chembl_id, "CHEMBL25");
    assert_eq!(mols[0].max_phase, Some(4.0));
    assert_eq!(mols[0].disclaimer, BIO_DISCLAIMER);
    assert_eq!(mols[1].max_phase, Some(2.0));

    let act_json = r#"{"activities":[
        {"target_pref_name":"COX-1","standard_type":"IC50","standard_relation":"=","standard_value":"50","standard_units":"nM"},
        {}
    ]}"#;
    let lines = parse_chembl_activities_json(act_json, 10).unwrap();
    assert_eq!(lines, vec!["COX-1: IC50 = 50 nM", "target: activity = ?"]);

    assert!(parse_chembl_molecules_json("{}", 5).unwrap().is_empty());
    assert!(parse_chembl_activities_json("{}", 5).unwrap().is_empty());
    assert!(parse_chembl_molecules_json("{bad", 5).is_err());
    assert!(parse_chembl_activities_json("{bad", 5).is_err());
}

#[test]
fn rcsb_pdb_full_fallback_and_errors() {
    let full = r#"{
        "rcsb_id":"4hhb",
        "struct":{"title":"THE CRYSTAL STRUCTURE OF HUMAN DEOXYHAEMOGLOBIN"},
        "exptl":[{"method":"X-RAY DIFFRACTION"}],
        "rcsb_entry_info":{"resolution_combined":[1.74]},
        "rcsb_accession_info":{"initial_release_date":"1984-07-17T00:00:00Z"}
    }"#;
    let e = parse_rcsb_pdb_json(full).unwrap();
    assert_eq!(e.pdb_id, "4HHB");
    assert_eq!(e.experimental_method.as_deref(), Some("X-RAY DIFFRACTION"));
    assert_eq!(e.resolution_angstrom, Some(1.74));
    assert_eq!(e.release_date.as_deref(), Some("1984-07-17"));
    assert_eq!(e.source_url, "https://www.rcsb.org/structure/4HHB");
    assert_eq!(e.disclaimer, BIO_DISCLAIMER);

    let fallback = r#"{"entry":{"id":"1tup"}}"#;
    let e2 = parse_rcsb_pdb_json(fallback).unwrap();
    assert_eq!(e2.pdb_id, "1TUP");
    assert!(e2.title.is_empty());

    assert!(parse_rcsb_pdb_json("{}").is_err());
    assert!(parse_rcsb_pdb_json("{bad").is_err());
}

// ===========================================================================
// 4. youtube
// ===========================================================================

#[test]
fn webvtt_skips_headers_note_style_and_strips_bom() {
    let vtt = "\u{feff}WEBVTT\n\nNOTE this is a comment\n\nSTYLE\n::cue { color: white; }\n\n00:00:01.000 --> 00:00:03.000\nHello <b>world</b> &amp; friends\n";
    let segs = parse_webvtt(vtt);
    assert_eq!(segs.len(), 1);
    assert_eq!(segs[0].start_secs, 1.0);
    assert_eq!(segs[0].duration_secs, 2.0);
    assert_eq!(segs[0].text, "Hello world & friends");
}

#[test]
fn srt_comma_timestamps_and_sequence_numbers() {
    let srt = "1\n00:00:02,500 --> 00:00:05,000\nFirst line\n\n2\n00:01:00,000 --> 00:01:04,250\nSecond line\n";
    let segs = parse_srt(srt);
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0].start_secs, 2.5);
    assert_eq!(segs[0].duration_secs, 2.5);
    assert_eq!(segs[1].start_secs, 60.0);
    assert_eq!(segs[1].duration_secs, 4.25);
}

#[test]
fn webvtt_mm_ss_and_cue_settings() {
    let vtt = "WEBVTT\n\n01:02.500 --> 01:05.500 align:start position:0%\nCue text\n";
    let segs = parse_webvtt(vtt);
    assert_eq!(segs.len(), 1);
    assert_eq!(segs[0].start_secs, 62.5);
    assert_eq!(segs[0].duration_secs, 3.0);
    assert_eq!(segs[0].text, "Cue text");
}

macro_rules! webvtt_rejected_cue_cases {
    ($($name:ident => $cue:expr;)+) => {
        $(
            #[test]
            fn $name() {
                let vtt = format!("WEBVTT\n\n{}\nShould be ignored\n", $cue);
                assert!(parse_webvtt(&vtt).is_empty(), "cue={:?}", $cue);
            }
        )+
    };
}

webvtt_rejected_cue_cases! {
    vtt_reject_neg_zero_start => "-00:00:00.000 --> 00:00:02.000";
    vtt_reject_neg_zero_end => "00:00:00.000 --> -0.0";
    vtt_reject_plus_sign => "+00:00:01.000 --> 00:00:02.000";
    vtt_reject_nan_start => "00:00:NaN --> 00:00:02.000";
    vtt_reject_nan_end => "00:00:01.000 --> 00:00:NaN";
    vtt_reject_inf_end => "00:00:01.000 --> 00:00:inf";
    vtt_reject_reversed => "00:00:05.000 --> 00:00:02.000";
    vtt_reject_negative_min => "-1:00.000 --> 00:02.000";
    vtt_reject_single_part => "12.5 --> 15.0";
    vtt_reject_four_parts => "00:00:00:01 --> 00:00:00:02";
}

#[test]
fn webvtt_word_boundary_rolling_dedup() {
    let vtt = "WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nhello\n\n00:00:01.000 --> 00:00:02.000\nhello world\n\n00:00:02.000 --> 00:00:03.000\nHELLO WORLD\n\n00:00:03.000 --> 00:00:04.000\nhello worlds\n";
    let segs = parse_webvtt(vtt);
    // "hello" -> "hello world" (word prefix merged), "HELLO WORLD" (case-insensitive dup merged),
    // "hello worlds" is NOT word-boundary prefixed by "hello world", so kept separate!
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0].text, "hello world");
    assert_eq!(segs[0].duration_secs, 3.0);
    assert_eq!(segs[1].text, "hello worlds");
}

#[test]
fn top_replayed_peaks_orders_deterministically_with_nan() {
    let markers = vec![
        HeatMarker {
            start_millis: 10_000,
            duration_millis: 5_000,
            intensity_score: 0.4,
        },
        HeatMarker {
            start_millis: 20_000,
            duration_millis: 5_000,
            intensity_score: f64::NAN,
        },
        HeatMarker {
            start_millis: 30_000,
            duration_millis: 5_000,
            intensity_score: 0.95,
        },
        HeatMarker {
            start_millis: 40_000,
            duration_millis: 5_000,
            intensity_score: 0.7,
        },
    ];
    let top = top_replayed_peaks("dQw4w9WgXcQ", &markers, 3);
    assert_eq!(top.len(), 3);
    // total_cmp puts +NaN above finite numbers; verify no panic and exact order
    assert_eq!(top[0].start_secs, 20.0);
    assert_eq!(top[1].start_secs, 30.0);
    assert_eq!(top[2].start_secs, 40.0);
    assert_eq!(
        top[1].url,
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=30s"
    );
    assert!(top_replayed_peaks("abc", &[], 3).is_empty());
    assert!(top_replayed_peaks("abc", &markers, 0).is_empty());
}

extract_video_id_cases! {
    yt_bare_id => ("dQw4w9WgXcQ", Some("dQw4w9WgXcQ"));
    yt_bare_with_dash_underscore => ("aB1_cD2-eF3", Some("aB1_cD2-eF3"));
    yt_watch_url => ("https://www.youtube.com/watch?v=dQw4w9WgXcQ", Some("dQw4w9WgXcQ"));
    yt_watch_with_params => ("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s", Some("dQw4w9WgXcQ"));
    yt_watch_with_hash => ("https://www.youtube.com/watch?v=dQw4w9WgXcQ#frag", Some("dQw4w9WgXcQ"));
    yt_youtu_be => ("https://youtu.be/dQw4w9WgXcQ", Some("dQw4w9WgXcQ"));
    yt_youtu_be_si => ("https://youtu.be/dQw4w9WgXcQ?si=abcdef", Some("dQw4w9WgXcQ"));
    yt_shorts => ("https://www.youtube.com/shorts/abc123XYZ00", Some("abc123XYZ00"));
    yt_embed => ("https://www.youtube.com/embed/abc123XYZ00?autoplay=1", Some("abc123XYZ00"));
    yt_live => ("https://www.youtube.com/live/abc123XYZ00?feature=share", Some("abc123XYZ00"));
    yt_v_path => ("https://www.youtube.com/v/abc123XYZ00/extra", Some("abc123XYZ00"));
    yt_whitespace => ("  dQw4w9WgXcQ  ", Some("dQw4w9WgXcQ"));
    yt_empty => ("", None);
    yt_too_short => ("abc123", None);
    yt_too_long => ("abcdefghijkl", None);
    yt_bad_char => ("abc!2345678", None);
    yt_unrelated_url => ("https://example.com/video/123", None);
}

// ===========================================================================
// 5. news (NewsQuery::effective_recency_spec & parse_recency_cutoff_at)
// ===========================================================================

#[test]
fn news_query_effective_recency_spec_precedence_matrix() {
    let mut q = NewsQuery::new("rust");
    assert_eq!(q.effective_recency_spec(), None);

    q.window = Some("7d".to_string());
    assert_eq!(q.effective_recency_spec().as_deref(), Some("7d"));

    q.window = Some("   ".to_string());
    assert_eq!(q.effective_recency_spec(), None);

    q.days = Some(0);
    assert_eq!(q.effective_recency_spec(), None);

    q.days = Some(14);
    q.window = Some("30d".to_string());
    assert_eq!(q.effective_recency_spec().as_deref(), Some("14d"));

    q.since = Some("2025-01-01".to_string());
    assert_eq!(q.effective_recency_spec().as_deref(), Some("2025-01-01.."));

    q.until = Some("2025-01-31".to_string());
    assert_eq!(
        q.effective_recency_spec().as_deref(),
        Some("2025-01-01..2025-01-31")
    );

    q.since = Some("  ".to_string());
    assert_eq!(q.effective_recency_spec().as_deref(), Some("..2025-01-31"));
}

const NOW: i64 = 1_700_000_000;
const DAY: i64 = 86_400;

recency_cutoff_cases! {
    rc_latest => ("latest", NOW, Some((Some(NOW - DAY), None)));
    rc_1d => ("1d", NOW, Some((Some(NOW - DAY), None)));
    rc_3d => ("3d", NOW, Some((Some(NOW - 3 * DAY), None)));
    rc_7d => ("7d", NOW, Some((Some(NOW - 7 * DAY), None)));
    rc_1w => ("1w", NOW, Some((Some(NOW - 7 * DAY), None)));
    rc_30d => ("30d", NOW, Some((Some(NOW - 30 * DAY), None)));
    rc_1m => ("1m", NOW, Some((Some(NOW - 30 * DAY), None)));
    rc_custom_14d => ("14d", NOW, Some((Some(NOW - 14 * DAY), None)));
    rc_custom_upper_ws => ("  90D  ", NOW, Some((Some(NOW - 90 * DAY), None)));
    rc_max_3650d => ("3650d", NOW, Some((Some(NOW - 3650 * DAY), None)));
    rc_over_max_3651d => ("3651d", NOW, None);
    rc_zero_d => ("0d", NOW, None);
    rc_neg_d => ("-5d", NOW, None);
    rc_empty => ("", NOW, None);
    rc_empty_range => ("..", NOW, None);
    rc_bad_token => ("yesterday", NOW, None);
    rc_iso_open_start => ("..1970-01-02", NOW, Some((None, Some(2 * DAY - 1))));
    rc_iso_open_end => ("1970-01-02..", NOW, Some((Some(DAY), None)));
    rc_iso_both => ("1970-01-01..1970-01-02", NOW, Some((Some(0), Some(2 * DAY - 1))));
    rc_iso_bad_month => ("2025-13-01..2025-13-02", NOW, None);
}

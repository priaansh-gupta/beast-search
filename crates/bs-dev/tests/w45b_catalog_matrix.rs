//! W45b deterministic matrix tests for `bs-dev`:
//! - `audit`: `RULE_CATALOG`, `evaluate_rules` pass/fail fixtures across SEO/GEO/AEO/a11y/security/perf,
//!   `check_a11y`, `analyze_aeo`, `evaluate_cro`, `cro_checklist`, `robots` AI bot matrix,
//!   `seo_checks` (hreflang, simhash, redirect chain, fragment anchors), `keywords`, `sarif`.
//! - `pkg`: `sbom` (purl, CycloneDX 1.5, SPDX 2.3), `policy` (SPDX evaluation, typosquat,
//!   Damerau-Levenshtein), `actions_lint` (GHA001–GHA004).
//! - `git`: `skeleton`, `forges`, `anatomy` (cache, token savings receipt), `redact`.
//! - `free_llm`, `dataset`, `apis`, `ui`, `fonts`, `colors`, `design`, `docs`, `skill_search`.

use std::collections::{BTreeMap, BTreeSet};

use bs_dev::apis::{ApiSearchRequest, list_api_categories, load_api_catalog, search_apis};
use bs_dev::audit::a11y::{A11yIssueKind, check_a11y};
use bs_dev::audit::aeo::analyze_aeo;
use bs_dev::audit::keywords::{
    QUESTION_MODIFIERS, QuestionCategory, SuggestEngine, categorize_question,
    cluster_by_serp_overlap, expand_seed_queries, heading_gap_from_texts, parse_suggest_response,
    parse_wikimedia_pageviews,
};
use bs_dev::audit::robots::{
    AI_BOT_MATRIX, AI_BOTS, BotAccessStatus, GeoEndpointStatus, GeoEndpointsReport, RobotsAudit,
    RobotsRules, analyze_ai_bot_matrix, check_ai_discovery_content, has_any_geo_endpoint,
};
use bs_dev::audit::rules::{RULE_CATALOG, RuleCategory, Severity, evaluate_rules};
use bs_dev::audit::sarif::{build_sarif, format_sarif};
use bs_dev::audit::seo_checks::{
    HreflangEntry, HreflangIssueKind, RedirectHop, check_fragment_anchors,
    check_hreflang_reciprocity, compute_simhash64, detect_near_duplicates, extract_hreflang_links,
    simhash_hamming_distance, summarize_redirect_chain,
};
use bs_dev::audit::{AuditIssue, AuditReport, cro_checklist, evaluate_cro};
use bs_dev::colors::{
    HarmonyScheme, Rgb, contrast, convert, diff, get_palette, harmony, hsl_to_rgb, list_palettes,
    mix, oklab_to_oklch, oklch_to_oklab, palette_count, parse_color, relative_luminance,
    rgb_to_hex, rgb_to_hsl, rgb_to_oklab, rgb_to_oklch,
};
use bs_dev::dataset::{
    DatasetSource, curated_extended_dataset_catalogs, data_europa_search_url,
    gbif_dataset_search_url,
};
use bs_dev::design::{extract_static_design, lint_design_md, synthesize_design_md};
use bs_dev::docs::{
    DocEcosystem, DocFormat, detect_doc_format, detect_ecosystem, is_openapi_spec,
    openapi_to_markdown, parse_llms_txt, parse_package_spec,
};
use bs_dev::fonts::{
    FontCategory, FontSource, font_count, get_font, search_fonts, suggest_pairings,
};
use bs_dev::free::free_llm::{
    curated_free_llm_apis, filter_free_llm_apis, parse_awesome_free_llm_json,
};
use bs_dev::git::anatomy::{ContentFingerprintCache, content_fingerprint, estimate_tokens_saved};
use bs_dev::git::forges::{GitForge, parse_forge_repo};
use bs_dev::git::redact::{is_likely_high_entropy_secret, redact_secrets};
use bs_dev::git::skeleton::{diff_source_entities, extract_skeleton_symbols, skeletonize_source};
use bs_dev::pkg::PkgEcosystem;
use bs_dev::pkg::actions_lint::{LintSeverity, lint_github_workflow};
use bs_dev::pkg::policy::{
    LicenseCategory, LicenseDecision, LicensePolicy, check_typosquat, damerau_levenshtein,
    evaluate_license,
};
use bs_dev::pkg::sbom::{
    SbomComponent, emit_cyclonedx_1_5, emit_cyclonedx_1_5_json, emit_spdx_2_3, emit_spdx_2_3_json,
    package_purl,
};
use bs_dev::skill_search::pinning::{compare_snapshots, compute_snapshot_from_text};
use bs_dev::skill_search::{Verdict, parse_target};
use bs_dev::ui::{
    UiSearchRequest, cro_prompt_pack, list_cro_frameworks, list_themes, list_ui_categories,
    load_ui_catalog, lookup_cro_framework, lookup_theme, search_ui,
};
use bs_extract::Selector;

const SAMPLE_URL: &str = "https://example.com/guide";

fn default_robots_allowed() -> RobotsAudit {
    RobotsRules::parse_multi(
        "User-agent: *\nAllow: /\nSitemap: https://example.com/sitemap.xml\n",
        AI_BOTS,
    )
}

fn default_geo_present() -> GeoEndpointsReport {
    GeoEndpointsReport {
        llms_txt: GeoEndpointStatus::Present,
        llms_full_txt: GeoEndpointStatus::Present,
        ai_json: GeoEndpointStatus::Present,
    }
}

fn default_geo_missing() -> GeoEndpointsReport {
    GeoEndpointsReport {
        llms_txt: GeoEndpointStatus::Missing,
        llms_full_txt: GeoEndpointStatus::Missing,
        ai_json: GeoEndpointStatus::Missing,
    }
}

fn full_headers() -> Vec<(String, String)> {
    vec![
        (
            "strict-transport-security".to_string(),
            "max-age=31536000; includeSubDomains".to_string(),
        ),
        (
            "content-security-policy".to_string(),
            "default-src 'self'".to_string(),
        ),
        ("x-content-type-options".to_string(), "nosniff".to_string()),
        ("x-frame-options".to_string(), "DENY".to_string()),
        (
            "referrer-policy".to_string(),
            "strict-origin-when-cross-origin".to_string(),
        ),
        ("content-encoding".to_string(), "br".to_string()),
        (
            "cache-control".to_string(),
            "public, max-age=3600".to_string(),
        ),
    ]
}

fn eval_html(
    url: &str,
    html: &str,
    headers: &[(String, String)],
    robots: &RobotsAudit,
    geo: &GeoEndpointsReport,
) -> Vec<AuditIssue> {
    let sel = Selector::parse_bytes(html.as_bytes(), url, None);
    let aeo = analyze_aeo(&sel);
    evaluate_rules(url, html, headers, &sel, robots, geo, &aeo)
}

fn has_code(issues: &[AuditIssue], code: &str) -> bool {
    issues.iter().any(|i| i.code == code)
}

fn rich_passing_html() -> String {
    let filler = "Search engine optimization, generative engine visibility, and answer engine \
        readiness require semantic HTML, clear headings, descriptive alt text, and structured data. \
        This comprehensive guide explains 42 practical checks that teams can run locally with zero \
        external API keys and deterministic offline outputs. ";
    let body_p = filler.repeat(3);
    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Complete Guide to Technical SEO and AEO</title>
  <meta name="description" content="Learn 42 practical checks for technical SEO, generative engine optimization, accessibility, and structured data without external API keys.">
  <meta name="keywords" content="seo, geo, aeo, accessibility">
  <meta name="author" content="Beast Team">
  <link rel="canonical" href="https://example.com/guide">
  <link rel="alternate" hreflang="en" href="https://example.com/guide">
  <link rel="alternate" type="application/rss+xml" href="https://example.com/feed.xml">
  <link rel="icon" href="/favicon.ico">
  <link rel="preconnect" href="https://fonts.example.com">
  <meta property="og:title" content="Complete Guide to Technical SEO">
  <meta property="og:description" content="Practical checks for SEO, GEO, and AEO.">
  <meta property="og:image" content="https://example.com/og.png">
  <meta property="og:url" content="https://example.com/guide">
  <meta property="og:type" content="article">
  <meta name="twitter:card" content="summary_large_image">
  <meta name="twitter:title" content="Complete Guide to Technical SEO">
  <script type="application/ld+json">{{
    "@context": "https://schema.org",
    "@graph": [
      {{ "@type": "Organization", "name": "Beast" }},
      {{ "@type": "BreadcrumbList", "itemListElement": [] }},
      {{ "@type": "TechArticle", "datePublished": "2026-01-01", "dateModified": "2026-06-01", "author": "Alice", "speakable": {{ "@type": "SpeakableSpecification" }} }},
      {{ "@type": "FAQPage" }},
      {{ "@type": "HowTo" }},
      {{ "@type": "QAPage" }}
    ]
  }}</script>
</head>
<body>
  <a href="#main">Skip to main content</a>
  <header><nav><a href="/about">About</a></nav></header>
  <main id="main">
    <article>
      <h1>Complete Guide to Technical SEO</h1>
      <h2>What is Technical SEO?</h2>
      <p>Technical SEO improves crawlability, indexability, and page speed across modern web apps so both search engines and answer engines can retrieve accurate facts.</p>
      <p>{body_p}</p>
      <ul><li>Crawl budget</li><li>Structured data</li></ul>
      <dl><dt>AEO</dt><dd>Answer Engine Optimization</dd></dl>
      <time datetime="2026-06-01">June 1, 2026</time>
      <blockquote><cite>Web Standards</cite> Clean markup matters.</blockquote>
      <p><abbr title="Search Engine Optimization">SEO</abbr> supports discovery.</p>
      <details><summary>FAQ</summary><p>Yes, deterministic checks are fast.</p></details>
      <pre><code>curl https://example.com/llms.txt</code></pre>
      <img src="https://example.com/hero.png" alt="SEO diagram" width="600" height="400" loading="lazy">
      <a href="https://other.example.org" rel="noopener noreferrer">External Reference</a>
      <button type="button">Subscribe</button>
      <label for="email">Email</label><input id="email" type="email">
      <table><thead><tr><th>Rule</th><th>Weight</th></tr></thead><tbody><tr><td>Title</td><td>10</td></tr></tbody></table>
    </article>
  </main>
  <footer><p>Copyright 2026 Beast</p></footer>
</body>
</html>"##
    )
}

// ============================================================================
// 1. AUDIT: RULE_CATALOG invariants & rule pass/fail fixtures (40 tests)
// ============================================================================

#[test]
fn audit_catalog_has_at_least_120_unique_screaming_snake_rules() {
    assert!(RULE_CATALOG.len() >= 120);
    let mut seen = BTreeSet::new();
    for rule in RULE_CATALOG {
        assert!(seen.insert(rule.code), "duplicate rule code: {}", rule.code);
        assert!(!rule.message.trim().is_empty());
        assert!(
            rule.code
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'),
            "rule code not SCREAMING_SNAKE_CASE: {}",
            rule.code
        );
    }
}

#[test]
fn audit_catalog_covers_all_six_categories() {
    let mut cats = BTreeSet::new();
    for rule in RULE_CATALOG {
        cats.insert(format!("{:?}", rule.category));
    }
    for expected in [
        "Seo",
        "Geo",
        "Aeo",
        "Security",
        "Performance",
        "Accessibility",
    ] {
        assert!(cats.contains(expected), "missing category {expected}");
    }
}

#[test]
fn audit_catalog_covers_all_three_severities() {
    assert!(
        RULE_CATALOG
            .iter()
            .any(|r| r.severity == Severity::Critical)
    );
    assert!(RULE_CATALOG.iter().any(|r| r.severity == Severity::Warning));
    assert!(RULE_CATALOG.iter().any(|r| r.severity == Severity::Notice));
}

#[test]
fn audit_rich_page_passes_core_seo_rules() {
    let html = rich_passing_html();
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    for code in [
        "TITLE_MISSING",
        "TITLE_EMPTY",
        "TITLE_TOO_SHORT",
        "TITLE_TOO_LONG",
        "TITLE_DUPLICATE_TAG",
        "META_DESCRIPTION_MISSING",
        "META_DESCRIPTION_EMPTY",
        "META_CHARSET_MISSING",
        "META_VIEWPORT_MISSING",
        "META_ROBOTS_NOINDEX",
        "CANONICAL_MISSING",
        "CANONICAL_RELATIVE",
        "H1_MISSING",
        "H1_MULTIPLE",
        "H2_MISSING",
        "HTML_LANG_MISSING",
        "DOCTYPE_MISSING",
        "HTTPS_NOT_USED",
        "HSTS_HEADER_MISSING",
        "CSP_HEADER_MISSING",
        "X_CONTENT_TYPE_OPTIONS_MISSING",
        "X_FRAME_OPTIONS_MISSING",
        "REFERRER_POLICY_MISSING",
        "COMPRESSION_HEADER_MISSING",
        "CACHE_CONTROL_MISSING",
    ] {
        assert!(!has_code(&issues, code), "unexpectedly triggered {code}");
    }
}

#[test]
fn audit_rule_title_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head></head><body><h1>Hi</h1></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "TITLE_MISSING"));
}

#[test]
fn audit_rule_title_empty_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>   </title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "TITLE_EMPTY"));
}

#[test]
fn audit_rule_title_too_short_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Short</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "TITLE_TOO_SHORT"));
}

#[test]
fn audit_rule_title_too_long_triggers() {
    let long_title = "A".repeat(75);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>{long_title}</title></head><body></body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "TITLE_TOO_LONG"));
}

#[test]
fn audit_rule_title_duplicate_tag_triggers() {
    let html = "<!doctype html><html lang='en'><head><title>First Title Here</title><title>Second Title Here</title></head><body></body></html>";
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "TITLE_DUPLICATE_TAG"));
}

#[test]
fn audit_rule_meta_robots_directives_trigger() {
    let html = r#"<!doctype html><html lang="en"><head>
        <title>Robots Directives Test Page</title>
        <meta name="robots" content="noindex, nofollow, noarchive, nosnippet">
    </head><body></body></html>"#;
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_ROBOTS_NOINDEX"));
    assert!(has_code(&issues, "META_ROBOTS_NOFOLLOW"));
    assert!(has_code(&issues, "META_ROBOTS_NOARCHIVE"));
    assert!(has_code(&issues, "META_ROBOTS_NOSNIPPET"));
}

#[test]
fn audit_rule_meta_refresh_and_doctype_missing() {
    let html = r#"<html><head><meta http-equiv="refresh" content="5;url=/next"></head><body></body></html>"#;
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_REFRESH_REDIRECT"));
    assert!(has_code(&issues, "DOCTYPE_MISSING"));
    assert!(has_code(&issues, "HTML_LANG_MISSING"));
}

#[test]
fn audit_rule_h1_multiple_and_too_long() {
    let long_h1 = "H".repeat(80);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><h1>{long_h1}</h1><h1>Second</h1></body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "H1_MULTIPLE"));
    assert!(has_code(&issues, "H1_TOO_LONG"));
}

#[test]
fn audit_rule_deprecated_tags_and_iframe_trigger() {
    let html = "<!doctype html><html lang='en'><head><title>Deprecated Tags Page</title></head><body><font>Old</font><center>Mid</center><iframe src='https://x.com'></iframe><p></p></body></html>";
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "DEPRECATED_FONT_TAG"));
    assert!(has_code(&issues, "DEPRECATED_CENTER_TAG"));
    assert!(has_code(&issues, "IFRAME_PRESENT"));
    assert!(has_code(&issues, "EMPTY_PARAGRAPH_TAG"));
}

#[test]
fn audit_rule_canonical_relative_and_multiple() {
    let html = r#"<!doctype html><html lang="en"><head>
        <title>Canonical Issues Test Page</title>
        <link rel="canonical" href="/relative">
        <link rel="canonical" href="https://example.com/other">
    </head><body></body></html>"#;
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "CANONICAL_RELATIVE"));
    assert!(has_code(&issues, "CANONICAL_MULTIPLE"));
}

#[test]
fn audit_rule_missing_table_headers() {
    let html = "<!doctype html><html lang='en'><head><title>Table Without Headers</title></head><body><table><tr><td>A</td></tr></table></body></html>";
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "MISSING_TABLE_HEADERS"));
}

#[test]
fn audit_rule_security_headers_missing_and_http_url() {
    let html = "<!doctype html><html lang='en'><head><title>Insecure Page Example</title></head><body></body></html>";
    let issues = eval_html(
        "http://example.com/",
        html,
        &[],
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "HTTPS_NOT_USED"));
    assert!(has_code(&issues, "CSP_HEADER_MISSING"));
    assert!(has_code(&issues, "X_CONTENT_TYPE_OPTIONS_MISSING"));
    assert!(has_code(&issues, "X_FRAME_OPTIONS_MISSING"));
    assert!(has_code(&issues, "REFERRER_POLICY_MISSING"));
    assert!(has_code(&issues, "COMPRESSION_HEADER_MISSING"));
    assert!(has_code(&issues, "CACHE_CONTROL_MISSING"));
    assert!(!has_code(&issues, "HSTS_HEADER_MISSING"));
}

#[test]
fn audit_rule_mixed_content_script_and_render_blocking() {
    let html = r#"<!doctype html><html lang="en"><head>
        <title>Mixed Content Script Test</title>
        <script src="http://cdn.example.com/app.js"></script>
    </head><body></body></html>"#;
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "MIXED_CONTENT_SCRIPT"));
    assert!(has_code(&issues, "RENDER_BLOCKING_SCRIPT"));
}

#[test]
fn audit_rule_geo_endpoints_missing_and_present() {
    let html = rich_passing_html();
    let issues_missing = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_missing(),
    );
    assert!(has_code(&issues_missing, "GEO_LLMS_TXT_MISSING"));
    assert!(has_code(&issues_missing, "GEO_LLMS_FULL_TXT_MISSING"));
    assert!(has_code(&issues_missing, "GEO_AI_JSON_MISSING"));
    assert!(!has_any_geo_endpoint(&default_geo_missing()));
    assert!(has_any_geo_endpoint(&default_geo_present()));
}

#[test]
fn audit_rule_ai_bots_blocked_in_robots() {
    let robots = RobotsRules::parse_multi(
        "User-agent: GPTBot\nDisallow: /\nUser-agent: ClaudeBot\nDisallow: /\nUser-agent: PerplexityBot\nDisallow: /\n",
        AI_BOTS,
    );
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_GPTBOT_BLOCKED"));
    assert!(has_code(&issues, "AI_BOT_CLAUDEBOT_BLOCKED"));
    assert!(has_code(&issues, "AI_BOT_PERPLEXITYBOT_BLOCKED"));
    assert!(!has_code(&issues, "AI_BOT_OAI_SEARCHBOT_BLOCKED"));
}

#[test]
fn audit_rule_robots_wildcard_disallow_all_and_sitemap_missing() {
    let robots = RobotsRules::parse_multi("User-agent: *\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "ROBOTS_WILDCARD_DISALLOW_ALL"));
    assert!(has_code(&issues, "ROBOTS_SITEMAP_MISSING"));
}

#[test]
fn audit_rule_aeo_schema_missing_triggers() {
    let html = "<!doctype html><html lang='en'><head><title>No Schema Page Here</title></head><body><h1>Plain</h1></body></html>";
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "SCHEMA_ORG_MISSING"));
    assert!(has_code(&issues, "SCHEMA_FAQ_MISSING"));
    assert!(has_code(&issues, "SCHEMA_HOWTO_MISSING"));
    assert!(has_code(&issues, "SCHEMA_QA_MISSING"));
    assert!(has_code(&issues, "AEO_QUESTION_HEADINGS_MISSING"));
    assert!(has_code(&issues, "AEO_SNIPPET_READINESS_LOW"));
    assert!(has_code(&issues, "AEO_NO_DEFINITION_LIST"));
    assert!(has_code(&issues, "AEO_NO_TIME_ELEMENT"));
    assert!(has_code(&issues, "AEO_NO_BLOCKQUOTE_CITATION"));
    assert!(has_code(&issues, "AEO_NO_ABBR_DEFINITIONS"));
    assert!(has_code(&issues, "AEO_NO_SUMMARY_DETAILS"));
    assert!(has_code(&issues, "AEO_MISSING_SPEAKABLE"));
}

#[test]
fn audit_rule_a11y_empty_button_and_missing_skip_link() {
    let html = "<!doctype html><html lang='en'><head><title>A11y Failure Page</title></head><body><button></button></body></html>";
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "SKIP_LINK_MISSING"));
    assert!(has_code(&issues, "BUTTON_EMPTY_LABEL"));
}

#[test]
fn audit_check_a11y_clean_document() {
    let html = r#"<html lang="en"><body>
        <h1>Title</h1><h2>Section</h2>
        <img src="a.png" alt="Diagram">
        <label for="u">User</label><input id="u" type="text">
    </body></html>"#;
    let sel = Selector::parse_bytes(html.as_bytes(), SAMPLE_URL, None);
    let report = check_a11y(&sel);
    assert!(report.is_clean());
    assert!(report.has_html_lang);
    assert_eq!(report.missing_alt_count, 0);
    assert_eq!(report.heading_skip_count, 0);
    assert_eq!(report.unlabeled_input_count, 0);
    assert!(report.duplicate_ids.is_empty());
}

#[test]
fn audit_check_a11y_detects_all_five_issue_kinds() {
    let html = r#"<html><body>
        <h1 id="dup">Top</h1><h3 id="dup">Skipped</h3>
        <img src="x.png">
        <input type="text" name="unlabeled">
    </body></html>"#;
    let sel = Selector::parse_bytes(html.as_bytes(), SAMPLE_URL, None);
    let report = check_a11y(&sel);
    assert!(!report.is_clean());
    let kinds: BTreeSet<A11yIssueKind> = report.findings.iter().map(|f| f.kind).collect();
    assert!(kinds.contains(&A11yIssueKind::MissingHtmlLang));
    assert!(kinds.contains(&A11yIssueKind::MissingImgAlt));
    assert!(kinds.contains(&A11yIssueKind::HeadingLevelSkip));
    assert!(kinds.contains(&A11yIssueKind::UnlabeledFormInput));
    assert!(kinds.contains(&A11yIssueKind::DuplicateId));
}

#[test]
fn audit_analyze_aeo_extracts_graph_types_and_readiness() {
    let sel = Selector::parse_bytes(rich_passing_html().as_bytes(), SAMPLE_URL, None);
    let aeo = analyze_aeo(&sel);
    assert!(aeo.schema_org.found);
    assert!(aeo.schema_org.has_faq_schema);
    assert!(aeo.schema_org.has_howto_schema);
    assert!(aeo.schema_org.has_qa_schema);
    assert_eq!(aeo.schema_org.date_published.as_deref(), Some("2026-01-01"));
    assert_eq!(aeo.schema_org.date_modified.as_deref(), Some("2026-06-01"));
    assert!(aeo.schema_org.authors.iter().any(|a| a == "Alice"));
    assert!(!aeo.question_headings.is_empty());
    assert!(aeo.snippet_readiness >= 0.9);
}

#[test]
fn audit_analyze_aeo_handles_invalid_json_ld_gracefully() {
    let html = r#"<html><head><script type="application/ld+json">{ not valid json </script></head><body></body></html>"#;
    let sel = Selector::parse_bytes(html.as_bytes(), SAMPLE_URL, None);
    let aeo = analyze_aeo(&sel);
    assert!(!aeo.schema_org.found);
    assert_eq!(aeo.snippet_readiness, 0.0);
}

#[test]
fn audit_cro_checklist_and_domain_filter() {
    let all = cro_checklist(None);
    assert!(all.len() >= 10);
    let copy = cro_checklist(Some("copywriting"));
    assert!(!copy.is_empty());
    assert!(
        copy.iter()
            .all(|e| e.domain.to_ascii_lowercase().contains("copywriting"))
    );
}

#[test]
fn audit_evaluate_cro_matches_signals() {
    let html = r#"<html><body>
        <h1>Stop wasting hours — try free with a 30-day guarantee</h1>
        <p>Trusted by 10,000 teams. Read testimonials, pricing, and FAQ.</p>
        <button>Start Free Trial</button>
    </body></html>"#;
    let report = evaluate_cro(html, SAMPLE_URL);
    assert_eq!(report.url, SAMPLE_URL);
    assert!(report.total_frameworks >= 10);
    assert!(report.frameworks_with_signals >= 3);
}

#[test]
fn audit_ai_bot_matrix_distinguishes_search_vs_training() {
    assert_eq!(AI_BOT_MATRIX.len(), 22);
    let robots = "User-agent: GPTBot\nDisallow: /\nUser-agent: OAI-SearchBot\nAllow: /\n";
    let report = analyze_ai_bot_matrix(robots);
    assert!(report.found);
    assert_eq!(report.entries.len(), 22);
    let gpt = report.entries.iter().find(|e| e.token == "GPTBot").unwrap();
    let search = report
        .entries
        .iter()
        .find(|e| e.token == "OAI-SearchBot")
        .unwrap();
    assert_eq!(gpt.status, BotAccessStatus::Blocked);
    assert_eq!(search.status, BotAccessStatus::Allowed);
    assert!(report.training_blocked >= 1);
    assert!(report.search_allowed >= 1);
}

#[test]
fn audit_check_ai_discovery_content_rejects_empty_and_html() {
    let ok = check_ai_discovery_content(Some("# Docs\n- [Home](https://example.com)"), None);
    let empty = check_ai_discovery_content(Some("   "), None);
    let html_fallback =
        check_ai_discovery_content(Some("<!DOCTYPE html><html><body>404</body></html>"), None);
    assert!(ok.llms_txt_present);
    assert!(ok.llms_txt_has_heading);
    assert!(!empty.llms_txt_present);
    assert!(!html_fallback.llms_txt_has_heading);
}

#[test]
fn audit_sarif_build_and_format_emits_valid_2_1_0() {
    let report = AuditReport {
        url: SAMPLE_URL.to_string(),
        robots_txt: default_robots_allowed(),
        geo_endpoints: default_geo_present(),
        aeo: Default::default(),
        pagerank: BTreeMap::new(),
        issues: vec![AuditIssue {
            code: "TITLE_MISSING".to_string(),
            severity: Severity::Critical,
            category: RuleCategory::Seo,
            message: "Missing <title> element".to_string(),
        }],
        critical_count: 1,
        warning_count: 0,
        notice_count: 0,
        score: 80,
    };
    let sarif = build_sarif(&report);
    assert_eq!(sarif.runs.len(), 1);
    let json = format_sarif(&report);
    assert_eq!(json["version"], "2.1.0");
    assert_eq!(json["runs"][0]["results"][0]["ruleId"], "TITLE_MISSING");
    assert_eq!(json["runs"][0]["results"][0]["level"], "error");
}

#[test]
fn audit_seo_checks_hreflang_extraction_and_reciprocity() {
    let en_html = r#"<html><head>
        <link rel="alternate" hreflang="en" href="https://example.com/en">
        <link rel="alternate" hreflang="fr" href="https://example.com/fr">
    </head></html>"#;
    let fr_html = r#"<html><head>
        <link rel="alternate" hreflang="fr" href="https://example.com/fr">
        <link rel="alternate" hreflang="en" href="https://example.com/en">
    </head></html>"#;
    let en_sel = Selector::parse_bytes(en_html.as_bytes(), "https://example.com/en", None);
    let fr_sel = Selector::parse_bytes(fr_html.as_bytes(), "https://example.com/fr", None);
    let mut pages = BTreeMap::new();
    pages.insert(
        "https://example.com/en".to_string(),
        extract_hreflang_links(&en_sel, "https://example.com/en"),
    );
    pages.insert(
        "https://example.com/fr".to_string(),
        extract_hreflang_links(&fr_sel, "https://example.com/fr"),
    );
    let report = check_hreflang_reciprocity(&pages);
    assert_eq!(report.total_links, 4);
    assert_eq!(report.reciprocal_pairs, 1);
    assert!(report.issues.is_empty());
}

#[test]
fn audit_seo_checks_hreflang_invalid_and_missing_return() {
    let mut pages = BTreeMap::new();
    pages.insert(
        "https://example.com/en".to_string(),
        vec![
            HreflangEntry {
                page_url: "https://example.com/en".to_string(),
                lang: "invalid_code_123".to_string(),
                href: "https://example.com/de".to_string(),
            },
            HreflangEntry {
                page_url: "https://example.com/en".to_string(),
                lang: "fr".to_string(),
                href: "https://example.com/fr".to_string(),
            },
        ],
    );
    pages.insert("https://example.com/fr".to_string(), Vec::new());
    let report = check_hreflang_reciprocity(&pages);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == HreflangIssueKind::InvalidLangCode)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == HreflangIssueKind::SelfReferenceMissing)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == HreflangIssueKind::MissingReturnTag)
    );
}

#[test]
fn audit_seo_checks_simhash_near_duplicates() {
    let text_a = "the quick brown fox jumps over the lazy dog in the sunny park today";
    let text_b = "the quick brown fox jumps over the lazy dog in the sunny park tomorrow";
    let text_c = "quantum entanglement photons interferometer bell inequality experiment lab";
    let h_a = compute_simhash64(text_a);
    let h_b = compute_simhash64(text_b);
    let h_c = compute_simhash64(text_c);
    assert_eq!(simhash_hamming_distance(h_a, h_a), 0);
    assert!(simhash_hamming_distance(h_a, h_b) < simhash_hamming_distance(h_a, h_c));
    let docs = vec![
        ("https://a.example".to_string(), text_a.to_string()),
        ("https://b.example".to_string(), text_b.to_string()),
    ];
    let pairs = detect_near_duplicates(&docs, 10);
    assert_eq!(pairs.len(), 1);
}

#[test]
fn audit_seo_checks_redirect_chain_summary() {
    let hops = vec![
        RedirectHop {
            url: "http://example.com/".to_string(),
            status: 301,
        },
        RedirectHop {
            url: "https://www.example.com/".to_string(),
            status: 302,
        },
        RedirectHop {
            url: "https://example.com/final".to_string(),
            status: 200,
        },
    ];
    let summary = summarize_redirect_chain(&hops);
    assert_eq!(summary.hops, 2);
    assert_eq!(summary.final_status, 200);
    assert!(!summary.has_loop);
}

#[test]
fn audit_seo_checks_fragment_anchors() {
    let html = r##"<html><body>
        <a href="#intro">Intro</a>
        <a href="#missing">Missing</a>
        <h2 id="intro">Introduction</h2>
    </body></html>"##;
    let sel = Selector::parse_bytes(html.as_bytes(), SAMPLE_URL, None);
    let report = check_fragment_anchors(&sel);
    assert_eq!(report.total_fragment_links, 2);
    assert!(
        report
            .broken_anchors
            .iter()
            .any(|a| a == "missing" || a == "#missing")
    );
    assert!(
        !report
            .broken_anchors
            .iter()
            .any(|a| a == "intro" || a == "#intro")
    );
}

#[test]
fn audit_keywords_suggest_urls_and_modifiers() {
    assert_eq!(SuggestEngine::ALL.len(), 5);
    assert!(QUESTION_MODIFIERS.contains(&"how"));
    for engine in SuggestEngine::ALL {
        let u = engine.suggest_url("rust async");
        assert!(u.starts_with("https://"));
        assert!(!engine.as_str().is_empty());
    }
}

#[test]
fn audit_keywords_categorize_question_intents() {
    assert_eq!(
        categorize_question("what is rust"),
        Some(QuestionCategory::Definitions)
    );
    assert_eq!(
        categorize_question("how to install rust"),
        Some(QuestionCategory::HowTo)
    );
    assert_eq!(
        categorize_question("rust vs go"),
        Some(QuestionCategory::Comparisons)
    );
    assert_eq!(
        categorize_question("free seo tool"),
        Some(QuestionCategory::PricingFree)
    );
    assert_eq!(
        categorize_question("rust error fix"),
        Some(QuestionCategory::Troubleshooting)
    );
    assert_eq!(
        categorize_question("elastic alternative"),
        Some(QuestionCategory::Alternatives)
    );
}

#[test]
fn audit_keywords_expand_parse_cluster_and_heading_gap() {
    let opts = bs_dev::audit::KeywordDiscoveryOptions::default();
    let expanded = expand_seed_queries("rust", &opts);
    assert!(expanded.len() >= 2);

    let parsed = parse_suggest_response(r#"["rust", ["rust lang", "rust book"]]"#);
    assert_eq!(parsed, vec!["rust lang", "rust book"]);

    let views = parse_wikimedia_pageviews("Rust", r#"{"items":[{"views":120},{"views":80}]}"#);
    assert_eq!(views.total_views, 200);

    let mut serp = BTreeMap::new();
    serp.insert(
        "rust async".to_string(),
        vec!["https://a.com".to_string(), "https://b.com".to_string()],
    );
    serp.insert(
        "async rust".to_string(),
        vec!["https://a.com".to_string(), "https://b.com".to_string()],
    );
    let clusters = cluster_by_serp_overlap(&serp, 1);
    assert_eq!(clusters.len(), 1);

    let gap = heading_gap_from_texts(
        &["What is Rust?".to_string()],
        &["What is Rust?".to_string(), "How to use Tokio?".to_string()],
    );
    assert_eq!(gap.missing_questions.len(), 1);
}

// ============================================================================
// 2. PKG: SBOM, License Policy, Typosquat, Actions Lint (28 tests)
// ============================================================================

#[test]
fn pkg_sbom_purl_all_ecosystems() {
    assert_eq!(
        package_purl(PkgEcosystem::CratesIo, "serde", Some("1.0.210")),
        "pkg:cargo/serde@1.0.210"
    );
    assert_eq!(
        package_purl(PkgEcosystem::Npm, "lodash", Some("4.17.21")),
        "pkg:npm/lodash@4.17.21"
    );
    assert_eq!(
        package_purl(PkgEcosystem::Pypi, "requests", Some("2.32.0")),
        "pkg:pypi/requests@2.32.0"
    );
    assert_eq!(
        package_purl(
            PkgEcosystem::MavenCentral,
            "org.apache:commons",
            Some("1.2")
        ),
        "pkg:maven/org.apache/commons@1.2"
    );
    assert_eq!(
        package_purl(PkgEcosystem::Go, "github.com/gin-gonic/gin", Some("*")),
        "pkg:golang/github.com/gin-gonic/gin"
    );
    assert_eq!(
        package_purl(PkgEcosystem::RubyGems, "rails", None),
        "pkg:gem/rails"
    );
    assert_eq!(
        package_purl(PkgEcosystem::Packagist, "laravel/framework", None),
        "pkg:composer/laravel/framework"
    );
    assert_eq!(
        package_purl(PkgEcosystem::NuGet, "Newtonsoft.Json", Some("13.0.3")),
        "pkg:nuget/Newtonsoft.Json@13.0.3"
    );
    assert_eq!(
        package_purl(PkgEcosystem::Hex, "phoenix", Some("1.7.0")),
        "pkg:hex/phoenix@1.7.0"
    );
    assert_eq!(
        package_purl(PkgEcosystem::Pub, "http", Some("1.2.0")),
        "pkg:pub/http@1.2.0"
    );
    assert_eq!(
        package_purl(PkgEcosystem::CocoaPods, "Alamofire", Some("5.9.0")),
        "pkg:cocoapods/Alamofire@5.9.0"
    );
    assert_eq!(
        package_purl(PkgEcosystem::Homebrew, "ripgrep", Some("14.1.0")),
        "pkg:brew/ripgrep@14.1.0"
    );
}

#[test]
fn pkg_sbom_cyclonedx_1_5_emission() {
    let comps = vec![SbomComponent {
        ecosystem: PkgEcosystem::CratesIo,
        name: "serde".to_string(),
        version: Some("1.0.210".to_string()),
        license: Some("MIT OR Apache-2.0".to_string()),
        purl: None,
    }];
    let doc = emit_cyclonedx_1_5("beast-search", &comps);
    assert_eq!(doc["bomFormat"], "CycloneDX");
    assert_eq!(doc["specVersion"], "1.5");
    assert_eq!(doc["components"][0]["name"], "serde");
    assert_eq!(doc["components"][0]["purl"], "pkg:cargo/serde@1.0.210");
    assert_eq!(
        doc["components"][0]["licenses"][0]["expression"],
        "MIT OR Apache-2.0"
    );
    let raw = emit_cyclonedx_1_5_json("beast-search", &comps);
    assert!(raw.contains("\"CycloneDX\""));
}

#[test]
fn pkg_sbom_spdx_2_3_emission() {
    let comps = vec![SbomComponent {
        ecosystem: PkgEcosystem::Npm,
        name: "zod".to_string(),
        version: Some("3.23.0".to_string()),
        license: Some("MIT".to_string()),
        purl: None,
    }];
    let doc = emit_spdx_2_3("my-app", "https://example.com/spdx/my-app", &comps);
    assert_eq!(doc["spdxVersion"], "SPDX-2.3");
    assert_eq!(doc["name"], "my-app");
    assert!(!doc["packages"].as_array().unwrap().is_empty());
    let raw = emit_spdx_2_3_json("my-app", "https://example.com/spdx/my-app", &comps);
    assert!(raw.contains("SPDX-2.3"));
}

#[test]
fn pkg_policy_permissive_weak_and_strong_licenses() {
    let policy = LicensePolicy::default();
    let mit = evaluate_license("MIT", &policy);
    assert_eq!(mit.category, LicenseCategory::Permissive);
    assert_eq!(mit.decision, LicenseDecision::Allow);

    let mpl = evaluate_license("MPL-2.0", &policy);
    assert_eq!(mpl.category, LicenseCategory::WeakCopyleft);
    assert_eq!(mpl.decision, LicenseDecision::Allow);

    let gpl = evaluate_license("GPL-3.0-only", &policy);
    assert_eq!(gpl.category, LicenseCategory::StrongCopyleft);
    assert_eq!(gpl.decision, LicenseDecision::Deny);
}

#[test]
fn pkg_policy_compound_or_and_expressions() {
    let policy = LicensePolicy::default();
    let dual = evaluate_license("MIT OR GPL-3.0-only", &policy);
    assert_eq!(dual.decision, LicenseDecision::Allow);

    let both = evaluate_license("MIT AND GPL-3.0-only", &policy);
    assert_eq!(both.decision, LicenseDecision::Deny);
}

#[test]
fn pkg_policy_explicit_deny_and_allow_overrides() {
    let policy = LicensePolicy {
        allow: vec!["GPL-3.0-only".to_string()],
        deny: vec!["MIT".to_string()],
        allow_weak_copyleft: false,
        allow_strong_copyleft: false,
        warn_on_unknown: true,
    };
    assert_eq!(
        evaluate_license("MIT", &policy).decision,
        LicenseDecision::Deny
    );
    assert_eq!(
        evaluate_license("GPL-3.0-only", &policy).decision,
        LicenseDecision::Allow
    );
    assert_eq!(
        evaluate_license("MPL-2.0", &policy).decision,
        LicenseDecision::Warn
    );
}

#[test]
fn pkg_policy_unknown_and_empty_license() {
    let policy = LicensePolicy::default();
    assert_eq!(
        evaluate_license("", &policy).category,
        LicenseCategory::Unknown
    );
    assert_eq!(
        evaluate_license("", &policy).decision,
        LicenseDecision::Warn
    );
    assert_eq!(
        evaluate_license("LicenseRef-Custom-Proprietary", &policy).decision,
        LicenseDecision::Warn
    );
}

#[test]
fn pkg_policy_damerau_levenshtein_properties() {
    assert_eq!(damerau_levenshtein("", ""), 0);
    assert_eq!(damerau_levenshtein("serde", "serde"), 0);
    assert_eq!(damerau_levenshtein("serde", "srede"), 1); // adjacent transposition
    assert_eq!(damerau_levenshtein("lodash", "loadsh"), 1);
    assert_eq!(damerau_levenshtein("abc", ""), 3);
    assert_eq!(damerau_levenshtein("", "xyz"), 3);
}

#[test]
fn pkg_policy_typosquat_detects_close_names_and_ignores_exact() {
    let hit = check_typosquat(PkgEcosystem::CratesIo, "srede", 2).unwrap();
    assert_eq!(hit.similar_to, "serde");
    assert_eq!(hit.distance, 1);

    assert!(check_typosquat(PkgEcosystem::CratesIo, "serde", 2).is_none());
    assert!(check_typosquat(PkgEcosystem::Npm, "lodash", 2).is_none());
    let npm_hit = check_typosquat(PkgEcosystem::Npm, "lodahs", 2).unwrap();
    assert_eq!(npm_hit.similar_to, "lodash");
}

#[test]
fn pkg_actions_lint_gha001_pr_target_checkout() {
    let wf = r#"
on: pull_request_target
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@0123456789abcdef0123456789abcdef01234567
        with:
          ref: ${{ github.event.pull_request.head.sha }}
"#;
    let findings = lint_github_workflow(wf);
    assert!(
        findings
            .iter()
            .any(|f| f.rule_id == "GHA001" && f.severity == LintSeverity::High)
    );
}

#[test]
fn pkg_actions_lint_gha002_unpinned_action() {
    let wf = r#"
on: push
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
"#;
    let findings = lint_github_workflow(wf);
    assert!(
        findings
            .iter()
            .any(|f| f.rule_id == "GHA002" && f.severity == LintSeverity::Medium)
    );
}

#[test]
fn pkg_actions_lint_gha003_write_all_permissions() {
    let wf = "on: push\npermissions: write-all\n";
    let findings = lint_github_workflow(wf);
    assert!(
        findings
            .iter()
            .any(|f| f.rule_id == "GHA003" && f.severity == LintSeverity::High)
    );
}

#[test]
fn pkg_actions_lint_gha004_untrusted_interpolation_in_run() {
    let wf = r#"
on: issues
jobs:
  greet:
    runs-on: ubuntu-latest
    steps:
      - run: echo "${{ github.event.issue.title }}"
"#;
    let findings = lint_github_workflow(wf);
    assert!(
        findings
            .iter()
            .any(|f| f.rule_id == "GHA004" && f.severity == LintSeverity::High)
    );
}

#[test]
fn pkg_actions_lint_clean_pinned_workflow_passes() {
    let wf = r#"
on: push
permissions: read-all
jobs:
  ci:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@b4ffde65f46336ab88eb53be808477a3936bae11
      - run: cargo test
"#;
    let findings = lint_github_workflow(wf);
    assert!(findings.is_empty());
}

// ============================================================================
// 3. GIT: skeleton, forges, anatomy, redact (24 tests)
// ============================================================================

#[test]
fn git_skeleton_rust_drops_bodies_keeps_signatures() {
    let src = r#"
pub struct Config { pub port: u16 }

pub fn start(cfg: &Config) -> bool {
    let secret_body_var = 42;
    println!("{secret_body_var}");
    cfg.port > 0
}
"#;
    let skel = skeletonize_source("src/main.rs", src);
    assert!(skel.contains("pub struct Config"));
    assert!(skel.contains("pub fn start"));
    assert!(!skel.contains("secret_body_var"));
}

#[test]
fn git_skeleton_extract_symbols_and_diff_entities() {
    let before = "pub fn alpha(x: i32) -> i32 { x }\npub fn beta() {}\n";
    let after = "pub fn alpha(x: i64) -> i64 { x }\npub fn gamma() {}\n";
    let syms = extract_skeleton_symbols("lib.rs", before);
    assert!(syms.contains_key("alpha"));
    assert!(syms.contains_key("beta"));

    let diff = diff_source_entities("lib.rs", before, after);
    assert_eq!(diff.added, vec!["gamma"]);
    assert_eq!(diff.removed, vec!["beta"]);
    assert_eq!(diff.changed, vec!["alpha"]);
}

#[test]
fn git_skeleton_typescript_python_go() {
    let ts = "export function greet(name: string): string {\n  return `hi ${name}`;\n}\n";
    let ts_skel = skeletonize_source("app.ts", ts);
    assert!(ts_skel.contains("greet"));

    let py = "def compute(x: int) -> int:\n    internal_val = x * 2\n    return internal_val\n";
    let py_skel = skeletonize_source("calc.py", py);
    assert!(py_skel.contains("def compute"));

    let go = "func Handle(w string) error {\n\treturn nil\n}\n";
    let go_skel = skeletonize_source("srv.go", go);
    assert!(go_skel.contains("func Handle"));
}

#[test]
fn git_forges_parse_github_gitlab_codeberg_sourcehut() {
    let gh = parse_forge_repo("https://github.com/rust-lang/rust").unwrap();
    assert_eq!(gh.forge, GitForge::Github);
    assert_eq!(gh.owner, "rust-lang");
    assert_eq!(gh.name, "rust");
    assert_eq!(
        gh.api_repo_url(),
        "https://api.github.com/repos/rust-lang/rust"
    );
    assert_eq!(
        gh.change_diff_url(42, false).as_deref(),
        Some("https://github.com/rust-lang/rust/pull/42.diff")
    );
    assert_eq!(gh.change_diff_url(0, false), None);

    let gl = parse_forge_repo("https://gitlab.com/group/sub/project").unwrap();
    assert_eq!(gl.forge, GitForge::Gitlab);
    assert_eq!(gl.namespace, "group/sub/project");
    assert!(gl.api_repo_url().contains("/api/v4/projects/"));

    let cb = parse_forge_repo("https://codeberg.org/forgejo/forgejo").unwrap();
    assert_eq!(cb.forge, GitForge::Codeberg);
    assert!(cb.api_repo_url().contains("/api/v1/repos/forgejo/forgejo"));

    let sr = parse_forge_repo("https://git.sr.ht/~sircmpwn/hare").unwrap();
    assert_eq!(sr.forge, GitForge::SourceHut);
    assert_eq!(sr.owner, "sircmpwn");
    assert_eq!(sr.web_url(), "https://git.sr.ht/~sircmpwn/hare");
    assert!(sr.archive_url("master").ends_with(".tar.gz"));
}

#[test]
fn git_forges_parse_bare_slug_and_git_suffix() {
    let repo = parse_forge_repo("owner/repo.git").unwrap();
    assert_eq!(repo.forge, GitForge::Github);
    assert_eq!(repo.owner, "owner");
    assert_eq!(repo.name, "repo");
    assert_eq!(
        repo.archive_url("HEAD"),
        "https://codeload.github.com/owner/repo/zip/main"
    );
}

#[test]
fn git_anatomy_cache_hit_miss_and_invalidation() {
    let mut cache = ContentFingerprintCache::new();
    assert!(cache.is_empty());
    let (_, hit1) = cache.get_or_parse("a.rs", "fn a() {}", |_, _, fp| {
        bs_dev::git::anatomy::CachedFileAnatomy {
            fingerprint: fp,
            skeleton: "fn a() {}".to_string(),
            exported_symbols: Vec::new(),
        }
    });
    assert!(!hit1);
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.misses(), 1);

    let (_, hit2) = cache.get_or_parse("a.rs", "fn a() {}", |_, _, fp| {
        panic!("should not re-parse unchanged content (fp={fp})");
    });
    assert!(hit2);
    assert_eq!(cache.hits(), 1);

    let (_, hit3) = cache.get_or_parse("a.rs", "fn a(x: i32) {}", |_, _, fp| {
        bs_dev::git::anatomy::CachedFileAnatomy {
            fingerprint: fp,
            skeleton: "fn a(x: i32) {}".to_string(),
            exported_symbols: Vec::new(),
        }
    });
    assert!(!hit3);
    assert_eq!(cache.misses(), 2);
}

#[test]
fn git_anatomy_fingerprint_and_token_savings() {
    let fp1 = content_fingerprint("hello");
    let fp2 = content_fingerprint("hello");
    let fp3 = content_fingerprint("world");
    assert_eq!(fp1, fp2);
    assert_ne!(fp1, fp3);

    let r = estimate_tokens_saved(1000, 250);
    assert_eq!(r.estimated_tokens_saved, 750);
    assert!((r.savings_percent - 75.0).abs() < 0.01);

    let z = estimate_tokens_saved(0, 0);
    assert_eq!(z.estimated_tokens_saved, 0);
    assert_eq!(z.savings_percent, 0.0);
}

#[test]
fn git_redact_known_tokens_jwt_and_private_key() {
    let aws = "AKIAIOSFODNN7EXAMPLE";
    let gh = concat!("gh", "p_1234567890abcdefghij1234567890");
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U";
    let pem = "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA\n-----END RSA PRIVATE KEY-----";
    let input = format!("aws={aws}\ngh={gh}\njwt={jwt}\n{pem}");
    let res = redact_secrets(&input);
    assert!(res.redacted_count >= 4);
    assert!(!res.text.contains(aws));
    assert!(!res.text.contains(gh));
    assert!(!res.text.contains(jwt));
    assert!(!res.text.contains("MIIEowIBAAKCAQEA"));
}

#[test]
fn git_redact_avoids_uuid_and_hex_sha_false_positives() {
    let uuid = "550e8400-e29b-41d4-a716-446655440000";
    let sha = "a94a8fe5ccb19ba61c4c0873d391e987982fbbd3";
    assert!(!is_likely_high_entropy_secret(uuid));
    assert!(!is_likely_high_entropy_secret(sha));
    let res = redact_secrets(&format!("secret={uuid}\napi_key={sha}"));
    assert_eq!(res.redacted_count, 0);
}

// ============================================================================
// 4. FREE_LLM, DATASET, APIS (14 tests)
// ============================================================================

#[test]
fn free_llm_curated_ids_unique_and_zero_key_filter() {
    let all = curated_free_llm_apis();
    assert!(all.len() >= 8);
    let ids: BTreeSet<&str> = all.iter().map(|p| p.id).collect();
    assert_eq!(ids.len(), all.len());

    let keyless = filter_free_llm_apis(None, true);
    assert!(!keyless.is_empty());
    assert!(keyless.iter().all(|p| p.zero_key));
}

#[test]
fn free_llm_parse_json_bounds_and_rejects_http() {
    let payload = serde_json::json!({
        "providers": [
            { "name": "Good", "url": "https://good.example/keys", "baseUrl": "https://api.good.example/v1", "models": [{}, {}] },
            { "name": "Bad", "url": "http://bad.example/keys" },
            { "name": "Good2", "url": "https://good2.example/keys" }
        ]
    });
    let recs = parse_awesome_free_llm_json(&payload, 1);
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].name, "Good");
    assert_eq!(recs[0].model_count, 2);
}

#[test]
fn dataset_sources_all_and_as_str() {
    assert_eq!(DatasetSource::ALL.len(), 6);
    for src in DatasetSource::ALL {
        assert!(!src.as_str().is_empty());
    }
    let catalogs = curated_extended_dataset_catalogs();
    assert!(!catalogs.is_empty());
    assert!(data_europa_search_url("climate", 10).starts_with("https://"));
    assert!(gbif_dataset_search_url("bird", 10).starts_with("https://"));
}

#[test]
fn apis_catalog_loaded_and_categories_non_empty() {
    let catalog = load_api_catalog();
    assert!(!catalog.apis.is_empty());
    let cats = list_api_categories();
    assert!(!cats.is_empty());
}

#[test]
fn apis_search_filters_by_https_and_limit() {
    let req = ApiSearchRequest {
        query: None,
        category: None,
        auth: Some("none".to_string()),
        https: Some(true),
        cors: None,
        limit: 5,
    };
    let res = search_apis(&req);
    assert!(res.apis.len() <= 5);
    assert!(res.apis.iter().all(|a| a.https));
}

// ============================================================================
// 5. UI, FONTS, COLORS, DESIGN, DOCS, SKILL_SEARCH (38 tests)
// ============================================================================

#[test]
fn ui_catalog_themes_and_cro_frameworks() {
    let cat = load_ui_catalog();
    assert!(!cat.libraries.is_empty());
    assert!(!list_ui_categories().is_empty());
    let themes = list_themes(None);
    assert!(!themes.is_empty());
    assert!(lookup_theme(&themes[0].id).is_some());

    let fws = list_cro_frameworks(None);
    assert!(!fws.is_empty());
    assert!(lookup_cro_framework(&fws[0].id).is_some());
    assert!(cro_prompt_pack(None).len() >= fws.len());
}

#[test]
fn ui_search_returns_bounded_results() {
    let req = UiSearchRequest {
        query: Some("button".to_string()),
        limit: 5,
        ..Default::default()
    };
    let res = search_ui(&req);
    assert!(res.entries.len() <= 5);
}

#[test]
fn fonts_catalog_search_and_pairings() {
    assert!(font_count() > 0);
    assert_eq!(
        FontCategory::parse_loose("sans"),
        Some(FontCategory::SansSerif)
    );
    assert_eq!(FontCategory::parse_loose("mono"), Some(FontCategory::Mono));
    assert_eq!(
        FontSource::parse_loose("google"),
        Some(FontSource::GoogleFonts)
    );
    assert_eq!(
        FontSource::parse_loose("bunny"),
        Some(FontSource::BunnyFonts)
    );

    let res = search_fonts(None, Some(FontCategory::SansSerif), None, 5);
    assert!(!res.is_empty());
    assert!(res.len() <= 5);
    let first = get_font(&res[0].family).expect("font lookup");
    assert_eq!(first.family, res[0].family);
    assert!(!suggest_pairings(&first.family).is_empty());
}

#[test]
fn colors_parse_valid_and_invalid_formats() {
    assert_eq!(parse_color("#2563eb").unwrap(), Rgb::new(37, 99, 235));
    assert_eq!(parse_color("#fff").unwrap(), Rgb::new(255, 255, 255));
    assert_eq!(parse_color("rgb(0, 0, 0)").unwrap(), Rgb::new(0, 0, 0));
    assert!(parse_color("not-a-color").is_err());
    assert_eq!(rgb_to_hex(Rgb::new(37, 99, 235)), "#2563eb");
}

#[test]
fn colors_roundtrip_hsl_oklab_oklch() {
    let base = Rgb::new(37, 99, 235);
    let hsl = rgb_to_hsl(base);
    let back_rgb = hsl_to_rgb(hsl);
    assert!((i16::from(base.r) - i16::from(back_rgb.r)).abs() <= 1);
    assert!((i16::from(base.g) - i16::from(back_rgb.g)).abs() <= 1);
    assert!((i16::from(base.b) - i16::from(back_rgb.b)).abs() <= 1);

    let lab = rgb_to_oklab(base);
    let lch = oklab_to_oklch(lab);
    let lab2 = oklch_to_oklab(lch);
    assert!((lab.l - lab2.l).abs() < 1e-4);
    assert!((lab.a - lab2.a).abs() < 1e-4);
    assert!((lab.b - lab2.b).abs() < 1e-4);
    assert!(rgb_to_oklch(base).c > 0.0);
}

#[test]
fn colors_contrast_wcag_black_white() {
    let c = contrast("#000000", "#ffffff").unwrap();
    assert!(c.ratio >= 20.9);
    assert!(c.aa_normal && c.aa_large && c.aaa_normal && c.aaa_large);
    assert_eq!(relative_luminance(Rgb::new(0, 0, 0)), 0.0);
    assert!((relative_luminance(Rgb::new(255, 255, 255)) - 1.0).abs() < 1e-6);
}

#[test]
fn colors_convert_diff_mix_harmony_and_palettes() {
    let c = convert("#10b981").unwrap();
    assert_eq!(c.hex, "#10b981");
    let d = diff("#000000", "#ffffff").unwrap();
    assert!(d.oklab_delta_e > 0.5);
    let m = mix("#000000", "#ffffff", 0.5).unwrap();
    assert!(m.result.rgb.r > 50 && m.result.rgb.r < 220);

    let h = harmony("#2563eb", HarmonyScheme::Complementary).unwrap();
    assert_eq!(h.colors.len(), 2);

    assert!(palette_count() > 0);
    let palettes = list_palettes(None);
    assert!(get_palette(&palettes[0].name).is_some());
}

#[test]
fn design_extract_static_synthesize_and_lint() {
    let html = r#"<!doctype html><html><head><style>
        :root { --bg: #ffffff; --fg: #111827; --accent: #2563eb; }
        body { font-family: Inter, sans-serif; font-size: 16px; color: var(--fg); background: var(--bg); }
    </style></head><body><h1>Hello</h1></body></html>"#;
    let spec = extract_static_design(SAMPLE_URL, html);
    let md = synthesize_design_md(&spec);
    assert!(md.contains("DESIGN") || md.contains("#"));
    let lint = lint_design_md(&md);
    assert!(lint.findings.len() < 100);
}

#[test]
fn docs_ecosystem_format_package_spec_and_llms_txt() {
    assert_eq!(detect_ecosystem("serde"), DocEcosystem::DocsRs);
    assert_eq!(detect_ecosystem("@scope/pkg"), DocEcosystem::Npm);
    assert_eq!(detect_ecosystem("RFC 9110"), DocEcosystem::Rfc);

    let (name, ver) = parse_package_spec("serde@1.0.210");
    assert_eq!(name, "serde");
    assert_eq!(ver.as_deref(), Some("1.0.210"));

    assert_eq!(detect_doc_format("a.md", "# Title"), DocFormat::Markdown);
    assert_eq!(detect_doc_format("a.rst", "Title\n====="), DocFormat::Rst);

    let llms = parse_llms_txt(
        "# Beast\n> Fast search\n## Docs\n- [CLI](https://example.com/cli.md): CLI guide\n",
        Some("https://example.com"),
    );
    assert_eq!(llms.title.as_deref(), Some("Beast"));
    assert_eq!(llms.entries.len(), 1);
}

#[test]
fn docs_openapi_detection_and_markdown_conversion() {
    let spec = r#"{"openapi":"3.1.0","info":{"title":"Demo","version":"1.0"},"paths":{"/ping":{"get":{"summary":"Health check"}}}}"#;
    assert!(is_openapi_spec(spec, "openapi.json", "application/json"));
    assert!(!is_openapi_spec(
        "<html>not openapi</html>",
        "index.html",
        "text/html"
    ));
    let md = openapi_to_markdown(spec).expect("openapi markdown");
    assert!(md.contains("/ping"));
    assert!(md.contains("Health check"));
}

#[test]
fn skill_search_pinning_and_target_parsing() {
    assert_eq!(Verdict::Safe.as_str(), "safe");
    assert_eq!(Verdict::Caution.as_str(), "caution");
    assert_eq!(Verdict::DoNotInstall.as_str(), "do_not_install");

    let snap_a = compute_snapshot_from_text("demo-skill", &[("SKILL.md", "hello v1")], None);
    let snap_b = compute_snapshot_from_text("demo-skill", &[("SKILL.md", "hello v2")], None);
    assert!(compare_snapshots(&snap_a, &snap_a).unchanged);
    let drift = compare_snapshots(&snap_a, &snap_b);
    assert!(!drift.unchanged);
    assert_eq!(drift.modified_files.len(), 1);

    let _target = parse_target("https://github.com/org/skill");
}

// ============================================================================
// 6. EXPANDED AUDIT RULE-BY-RULE & SUBSYSTEM MATRIX (+64 real tests)
// ============================================================================

#[test]
fn audit_rule_meta_description_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_DESCRIPTION_MISSING"));
}

#[test]
fn audit_rule_meta_description_empty_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title><meta name='description' content='   '></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_DESCRIPTION_EMPTY"));
}

#[test]
fn audit_rule_meta_description_too_short_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title><meta name='description' content='Too short'></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_DESCRIPTION_TOO_SHORT"));
}

#[test]
fn audit_rule_meta_description_too_long_triggers() {
    let long_desc = "D".repeat(175);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title><meta name='description' content='{long_desc}'></head><body></body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_DESCRIPTION_TOO_LONG"));
}

#[test]
fn audit_rule_meta_charset_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_CHARSET_MISSING"));
}

#[test]
fn audit_rule_meta_viewport_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><meta charset='utf-8'><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_VIEWPORT_MISSING"));
}

#[test]
fn audit_rule_meta_keywords_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_KEYWORDS_MISSING"));
}

#[test]
fn audit_rule_meta_author_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "META_AUTHOR_MISSING"));
}

#[test]
fn audit_rule_h1_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><p>No heading</p></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "H1_MISSING"));
}

#[test]
fn audit_rule_h1_empty_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><h1>   </h1></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "H1_EMPTY"));
}

#[test]
fn audit_rule_h2_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><h1>Main</h1></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "H2_MISSING"));
}

#[test]
fn audit_rule_heading_hierarchy_skip_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><h1>Main</h1><h3>Skipped</h3></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "HEADING_HIERARCHY_SKIP"));
}

#[test]
fn audit_rule_thin_content_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><h1>Main</h1><p>Short body.</p></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "THIN_CONTENT"));
}

#[test]
fn audit_rule_landmarks_missing_trigger() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><div>Only div</div></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "MAIN_LANDMARK_MISSING"));
    assert!(has_code(&issues, "HEADER_LANDMARK_MISSING"));
    assert!(has_code(&issues, "FOOTER_LANDMARK_MISSING"));
    assert!(has_code(&issues, "NAV_LANDMARK_MISSING"));
    assert!(has_code(&issues, "ARTICLE_SEMANTIC_MISSING"));
}

#[test]
fn audit_rule_inline_style_excessive_triggers() {
    let spans = "<span style='color:red'>x</span>".repeat(25);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body>{spans}</body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "INLINE_STYLE_EXCESSIVE"));
}

#[test]
fn audit_rule_missing_list_structure_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><p>Paragraph only</p></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "MISSING_LIST_STRUCTURE"));
}

#[test]
fn audit_rule_canonical_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "CANONICAL_MISSING"));
}

#[test]
fn audit_rule_hreflang_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "HREFLANG_MISSING"));
}

#[test]
fn audit_rule_favicon_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "FAVICON_MISSING"));
}

#[test]
fn audit_rule_rss_feed_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "RSS_FEED_MISSING"));
}

#[test]
fn audit_rule_og_tags_missing_trigger() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "OG_TITLE_MISSING"));
    assert!(has_code(&issues, "OG_DESCRIPTION_MISSING"));
    assert!(has_code(&issues, "OG_IMAGE_MISSING"));
    assert!(has_code(&issues, "OG_URL_MISSING"));
    assert!(has_code(&issues, "OG_TYPE_MISSING"));
}

#[test]
fn audit_rule_twitter_tags_missing_trigger() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "TWITTER_CARD_MISSING"));
    assert!(has_code(&issues, "TWITTER_TITLE_MISSING"));
}

#[test]
fn audit_rule_internal_links_none_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><p>No links</p></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "INTERNAL_LINKS_NONE"));
}

#[test]
fn audit_rule_anchor_text_empty_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><a href='/a'></a></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "ANCHOR_TEXT_EMPTY"));
}

#[test]
fn audit_rule_anchor_generic_text_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><a href='/a'>click here</a></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "ANCHOR_GENERIC_TEXT"));
}

#[test]
fn audit_rule_external_link_no_rel_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><a href='https://external.example.org' target='_blank'>Ext</a></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "EXTERNAL_LINK_NO_REL"));
}

#[test]
fn audit_rule_javascript_href_link_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><a href='javascript:void(0)'>Run</a></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "JAVASCRIPT_HREF_LINK"));
}

#[test]
fn audit_rule_http_link_on_https_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><a href='http://other.example.org' rel='noopener'>Old</a></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "HTTP_LINK_ON_HTTPS"));
}

#[test]
fn audit_rule_img_alt_missing_and_dimensions_missing() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><img src='https://example.com/a.png'></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "IMG_ALT_MISSING"));
    assert!(has_code(&issues, "IMG_DIMENSIONS_MISSING"));
    assert!(has_code(&issues, "IMG_LAZY_MISSING"));
}

#[test]
fn audit_rule_img_alt_empty_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><img src='https://example.com/a.png' alt='' width='10' height='10' loading='lazy'></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "IMG_ALT_EMPTY"));
}

#[test]
fn audit_rule_mixed_content_image_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><img src='http://example.com/a.png' alt='A' width='10' height='10' loading='lazy'></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "MIXED_CONTENT_IMAGE"));
}

#[test]
fn audit_rule_geo_no_summary_and_no_code_blocks() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><p>Tiny.</p></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "GEO_NO_SUMMARY_PARAGRAPH"));
    assert!(has_code(&issues, "GEO_NO_CODE_OR_DATA_BLOCKS"));
}

#[test]
fn audit_rule_aeo_long_paragraphs_triggers() {
    let long_p = "word ".repeat(170);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><p>{long_p}</p></body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AEO_LONG_PARAGRAPHS"));
}

#[test]
fn audit_rule_aeo_no_numeric_data_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><p>Alpha beta gamma delta.</p></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AEO_NO_NUMERIC_DATA"));
}

#[test]
fn audit_rule_robots_txt_missing_triggers() {
    let missing_robots = RobotsAudit {
        found: false,
        wildcard_disallow_all: false,
        ai_bot_status: BTreeMap::new(),
        sitemaps: Vec::new(),
    };
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &missing_robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "ROBOTS_TXT_MISSING"));
}

#[test]
fn audit_rule_ai_bot_amazonbot_blocked() {
    let robots = RobotsRules::parse_multi("User-agent: Amazonbot\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_AMAZONBOT_BLOCKED"));
}

#[test]
fn audit_rule_ai_bot_bytespider_blocked() {
    let robots = RobotsRules::parse_multi("User-agent: Bytespider\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_BYTESPIDER_BLOCKED"));
}

#[test]
fn audit_rule_ai_bot_ccbot_blocked() {
    let robots = RobotsRules::parse_multi("User-agent: CCBot\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_CCBOT_BLOCKED"));
}

#[test]
fn audit_rule_ai_bot_google_extended_blocked() {
    let robots = RobotsRules::parse_multi("User-agent: Google-Extended\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_GOOGLE_EXTENDED_BLOCKED"));
}

#[test]
fn audit_rule_ai_bot_googleother_blocked() {
    let robots = RobotsRules::parse_multi("User-agent: GoogleOther\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_GOOGLEOTHER_BLOCKED"));
}

#[test]
fn audit_rule_ai_bot_applebot_extended_blocked() {
    let robots = RobotsRules::parse_multi("User-agent: Applebot-Extended\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_APPLEBOT_EXTENDED_BLOCKED"));
}

#[test]
fn audit_rule_ai_bot_anthropic_ai_blocked() {
    let robots = RobotsRules::parse_multi("User-agent: anthropic-ai\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_ANTHROPIC_AI_BLOCKED"));
}

#[test]
fn audit_rule_ai_bot_chatgpt_user_blocked() {
    let robots = RobotsRules::parse_multi("User-agent: ChatGPT-User\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_CHATGPT_USER_BLOCKED"));
}

#[test]
fn audit_rule_ai_bot_oai_searchbot_blocked() {
    let robots = RobotsRules::parse_multi("User-agent: OAI-SearchBot\nDisallow: /\n", AI_BOTS);
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &full_headers(),
        &robots,
        &default_geo_present(),
    );
    assert!(has_code(&issues, "AI_BOT_OAI_SEARCHBOT_BLOCKED"));
}

#[test]
fn audit_rule_hsts_missing_on_https() {
    let issues = eval_html(
        SAMPLE_URL,
        &rich_passing_html(),
        &[],
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "HSTS_HEADER_MISSING"));
}

#[test]
fn audit_rule_preconnect_missing_triggers() {
    let issues = eval_html(
        SAMPLE_URL,
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body></body></html>",
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "PRECONNECT_MISSING"));
}

#[test]
fn audit_rule_excessive_scripts_triggers() {
    let scripts = "<script></script>".repeat(25);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body>{scripts}</body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "EXCESSIVE_SCRIPT_TAGS"));
}

#[test]
fn audit_rule_excessive_stylesheets_triggers() {
    let css = "<link rel='stylesheet' href='/a.css'>".repeat(12);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title>{css}</head><body></body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "EXCESSIVE_STYLESHEETS"));
}

#[test]
fn audit_rule_excessive_links_triggers() {
    let links = "<a href='/p'>Item</a>".repeat(205);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body>{links}</body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "EXCESSIVE_LINKS"));
}

#[test]
fn audit_rule_html_size_large_triggers() {
    let filler = "a".repeat(260 * 1024);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body><p>{filler}</p></body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "HTML_SIZE_LARGE"));
}

#[test]
fn audit_rule_low_text_html_ratio_triggers() {
    let markup = "<div class='x'></div>".repeat(100);
    let html = format!(
        "<!doctype html><html lang='en'><head><title>Valid Title Here</title></head><body>{markup}<p>Hi</p></body></html>"
    );
    let issues = eval_html(
        SAMPLE_URL,
        &html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(has_code(&issues, "LOW_TEXT_HTML_RATIO"));
}

#[test]
fn audit_rule_schema_dates_and_author_missing_when_schema_present() {
    let html = r#"<!doctype html><html lang="en"><head><title>Minimal Schema Page</title><script type="application/ld+json">{"@type":"WebPage"}</script></head><body></body></html>"#;
    let issues = eval_html(
        SAMPLE_URL,
        html,
        &full_headers(),
        &default_robots_allowed(),
        &default_geo_present(),
    );
    assert!(!has_code(&issues, "SCHEMA_ORG_MISSING"));
    assert!(has_code(&issues, "SCHEMA_DATE_PUBLISHED_MISSING"));
    assert!(has_code(&issues, "SCHEMA_DATE_MODIFIED_MISSING"));
    assert!(has_code(&issues, "SCHEMA_AUTHOR_MISSING"));
    assert!(has_code(&issues, "AEO_MISSING_BREADCRUMB_SCHEMA"));
    assert!(has_code(&issues, "AEO_MISSING_ORGANIZATION_SCHEMA"));
    assert!(has_code(&issues, "AEO_MISSING_ARTICLE_SCHEMA"));
}

#[test]
fn colors_harmony_triadic_and_analogous_counts() {
    let base = "#dc2626";
    assert_eq!(
        harmony(base, HarmonyScheme::Triadic).unwrap().colors.len(),
        3
    );
    assert_eq!(
        harmony(base, HarmonyScheme::Analogous)
            .unwrap()
            .colors
            .len(),
        3
    );
    assert_eq!(
        harmony(base, HarmonyScheme::SplitComplementary)
            .unwrap()
            .colors
            .len(),
        3
    );
}

#[test]
fn colors_parse_hsl_and_oklch_css() {
    assert!(parse_color("hsl(220, 80%, 50%)").is_ok());
    assert!(parse_color("oklch(0.6 0.2 250)").is_ok());
    assert!(parse_color("#12345").is_err());
}

#[test]
fn fonts_category_and_source_invalid_parse() {
    assert_eq!(FontCategory::parse_loose("unknown-font-kind"), None);
    assert_eq!(FontSource::parse_loose("unknown-foundry"), None);
    assert_eq!(
        FontCategory::parse_loose("editorial"),
        Some(FontCategory::Serif)
    );
    assert_eq!(
        FontCategory::parse_loose("poster"),
        Some(FontCategory::Display)
    );
    assert_eq!(
        FontCategory::parse_loose("cursive"),
        Some(FontCategory::Handwriting)
    );
}

#[test]
fn fonts_source_parse_all_aliases() {
    assert_eq!(FontSource::parse_loose("gf"), Some(FontSource::GoogleFonts));
    assert_eq!(FontSource::parse_loose("fs"), Some(FontSource::Fontshare));
    assert_eq!(FontSource::parse_loose("bf"), Some(FontSource::BunnyFonts));
    assert_eq!(
        FontSource::parse_loose("openfoundry"),
        Some(FontSource::OpenFoundry)
    );
}

#[test]
fn docs_ecosystem_detect_go_and_mdn() {
    assert_eq!(
        detect_ecosystem("github.com/gin-gonic/gin"),
        DocEcosystem::Go
    );
    assert_eq!(detect_ecosystem("web/api"), DocEcosystem::Mdn);
    let (name, ver) = parse_package_spec("tokio");
    assert_eq!(name, "tokio");
    assert!(ver.is_none());
}

#[test]
fn git_forges_invalid_inputs_return_none() {
    assert!(parse_forge_repo("").is_none());
    assert!(parse_forge_repo("just-one-segment").is_none());
    assert!(parse_forge_repo("https://github.com/only-owner").is_none());
}

#[test]
fn git_redact_handles_clean_text_without_edits() {
    let clean = "fn add(a: i32, b: i32) -> i32 { a + b }";
    let res = redact_secrets(clean);
    assert_eq!(res.redacted_count, 0);
    assert_eq!(res.text, clean);
}

#[test]
fn pkg_policy_gpl_allowed_when_configured() {
    let policy = LicensePolicy {
        allow_strong_copyleft: true,
        ..Default::default()
    };
    let ev = evaluate_license("GPL-3.0-only", &policy);
    assert_eq!(ev.decision, LicenseDecision::Allow);
}

#[test]
fn pkg_policy_agpl_and_sspl_classified_strong_copyleft() {
    let policy = LicensePolicy::default();
    assert_eq!(
        evaluate_license("AGPL-3.0-only", &policy).category,
        LicenseCategory::StrongCopyleft
    );
    assert_eq!(
        evaluate_license("SSPL-1.0", &policy).category,
        LicenseCategory::StrongCopyleft
    );
}

#[test]
fn pkg_policy_lgpl_and_epl_classified_weak_copyleft() {
    let policy = LicensePolicy::default();
    assert_eq!(
        evaluate_license("LGPL-2.1-only", &policy).category,
        LicenseCategory::WeakCopyleft
    );
    assert_eq!(
        evaluate_license("EPL-2.0", &policy).category,
        LicenseCategory::WeakCopyleft
    );
}

#[test]
fn pkg_policy_typosquat_pypi_and_go() {
    assert!(check_typosquat(PkgEcosystem::Pypi, "httxp", 2).is_some());
    assert!(check_typosquat(PkgEcosystem::Go, "github.com/gin-gonic/gin", 2).is_none());
}

#[test]
fn pkg_actions_lint_multiline_run_gha004() {
    let wf = r#"
on: pull_request
jobs:
  echo:
    runs-on: ubuntu-latest
    steps:
      - run: |
          echo "hello"
          echo "${{ github.event.pull_request.title }}"
"#;
    let findings = lint_github_workflow(wf);
    assert!(findings.iter().any(|f| f.rule_id == "GHA004"));
}

#[test]
fn pkg_actions_lint_ignores_comments_and_local_actions() {
    let wf = r#"
on: push
# permissions: write-all
jobs:
  local:
    runs-on: ubuntu-latest
    steps:
      - uses: ./actions/local
"#;
    let findings = lint_github_workflow(wf);
    assert!(findings.is_empty());
}

#![forbid(unsafe_code)]
//! W45b deterministic offline test matrix for `bs-jobs`.
//!
//! Covers Tier 1 ATS parsers, extended Tier 1 & Wave B2 parsers, `xml_safe`,
//! `boards_loader`, `normalize`, `rank` (dedup/filter/sort/RRF), `registry`,
//! `select_targets`, `build_ats_request`, and `ats_catalog`.

use bs_core::traits::HttpMethod;
use bs_jobs::ats::ats_catalog::{
    CatalogFormat, CatalogQuery, all_skipped, all_sources, deduplicate_jobs,
    expand_endpoint_template, filter_sources_by_format, find_source, format_breakdown,
    skipped_count, total_count,
};
use bs_jobs::ats::parsers_a::{
    parse_ashby, parse_greenhouse, parse_lever, parse_smartrecruiters, parse_workday,
};
use bs_jobs::ats::parsers_b::{
    parse_breezy, parse_personio_xml, parse_recruitee, parse_teamtailor_rss, parse_workable,
};
use bs_jobs::ats::tier1_ext::{
    Tier1ExtKind, build_bamboohr_url, build_join_url, build_pinpoint_url, build_tier1_ext_url,
    build_workable_xml_url, parse_bamboohr_careers, parse_join_careers, parse_pinpoint_jobs,
    parse_tier1_ext, parse_workable_xml,
};
use bs_jobs::ats::wave_b2::{
    WaveB2AtsKind, build_api_url, build_board_url, parse_comeet, parse_gem, parse_rippling,
    parse_wave_b2,
};
use bs_jobs::ats::{build_ats_request, parse_ats_response, select_targets};
use bs_jobs::boards_loader::{
    MAX_BOARDS_CSV_BYTES, parse_boards_csv, parse_crawler_boards_json, prune_gone_boards,
};
use bs_jobs::normalize::{
    canonicalize_url, decode_html_entities, decode_html_entities_fixed_point, dedup_key,
    detect_remote, infer_country, normalize_job_description, parse_salary, strip_html_snippet,
};
use bs_jobs::rank::{dedup_and_rank, passes_filters, score_job, sort_jobs};
use bs_jobs::registry::{ats_companies, detect_ats_target, detect_from_url, filter_job_boards};
use bs_jobs::types::{AtsCompany, AtsPlatform, JobQuery, JobRecord, JobSort, JobTier};
use bs_jobs::xml_safe::{
    MAX_XML_BYTES, MAX_XML_DEPTH, MAX_XML_ITEMS, parse_xml_items, parse_xml_items_any,
};

fn mk_company(ats: AtsPlatform, slug: &str, name: &str, country: &str) -> AtsCompany {
    AtsCompany {
        name: name.to_string(),
        slug: slug.to_string(),
        ats,
        board_url: format!("https://example.com/{slug}"),
        country: country.to_string(),
    }
}

fn mk_job(
    company: &str,
    title: &str,
    url: &str,
    tier: JobTier,
    country: &str,
    remote: bool,
) -> JobRecord {
    JobRecord {
        title: title.to_string(),
        company: company.to_string(),
        location: if remote {
            "Remote".to_string()
        } else {
            "Austin, TX".to_string()
        },
        country: country.to_string(),
        remote,
        salary_min: None,
        salary_max: None,
        currency: None,
        posted: None,
        apply_url: url.to_string(),
        source: format!(
            "{}:acme",
            match tier {
                JobTier::Ats => "ats",
                JobTier::Feed => "feed",
                JobTier::Dork => "dork",
            }
        ),
        tier,
        score: 0.0,
        snippet: None,
        work_mode: None,
        seniority: None,
        category: None,
        skills: Vec::new(),
        employment_type: None,
    }
}

// ============================================================================
// 1. Core ATS parsers (parsers_a & parsers_b & parse_ats_response)
// ============================================================================

#[test]
fn ats_greenhouse_parses_rich_job() {
    let co = mk_company(AtsPlatform::Greenhouse, "acme", "Acme Corp", "US");
    let body = r#"{"jobs":[{
        "title":"Staff Rust Engineer",
        "absolute_url":"https://boards.greenhouse.io/acme/jobs/123",
        "location":{"name":"Remote - San Francisco"},
        "updated_at":"2026-01-10T12:00:00Z",
        "content":"<p>Compensation: $180k - $220k</p><p>Build systems.</p>"
    }]}"#;
    let jobs = parse_greenhouse(&co, body).expect("valid greenhouse");
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].title, "Staff Rust Engineer");
    assert_eq!(jobs[0].company, "Acme Corp");
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].salary_min, Some(180_000));
    assert_eq!(jobs[0].salary_max, Some(220_000));
    assert_eq!(jobs[0].currency.as_deref(), Some("USD"));
    assert_eq!(jobs[0].country, "US");
    assert_eq!(jobs[0].source, "greenhouse:acme");
}

#[test]
fn ats_greenhouse_skips_missing_title_or_url() {
    let co = mk_company(AtsPlatform::Greenhouse, "acme", "Acme", "GLOBAL");
    let body = r#"{"jobs":[
        {"title":"No Url"},
        {"absolute_url":"https://boards.greenhouse.io/acme/jobs/1"},
        {"title":"Valid","absolute_url":"https://boards.greenhouse.io/acme/jobs/2"}
    ]}"#;
    let jobs = parse_greenhouse(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].title, "Valid");
}

#[test]
fn ats_greenhouse_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Greenhouse, "acme", "Acme", "US");
    assert!(parse_greenhouse(&co, "{broken").is_err());
}

#[test]
fn ats_greenhouse_missing_jobs_key_returns_empty() {
    let co = mk_company(AtsPlatform::Greenhouse, "acme", "Acme", "US");
    assert!(parse_greenhouse(&co, r#"{"meta":{}}"#).unwrap().is_empty());
}

#[test]
fn ats_lever_parses_salary_range_and_workplace() {
    let co = mk_company(AtsPlatform::Lever, "lev", "LevCo", "UK");
    let body = r#"[{
        "text":"Backend Engineer",
        "hostedUrl":"https://jobs.lever.co/lev/abc",
        "categories":{"location":"London, UK"},
        "workplaceType":"remote",
        "descriptionPlain":"Rust and Postgres",
        "createdAt":1700000000000,
        "salaryRange":{"min":90000,"max":120000,"currency":"gbp"}
    }]"#;
    let jobs = parse_lever(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].salary_min, Some(90_000));
    assert_eq!(jobs[0].salary_max, Some(120_000));
    assert_eq!(jobs[0].currency.as_deref(), Some("GBP"));
    assert_eq!(jobs[0].posted.as_deref(), Some("1700000000"));
    assert_eq!(jobs[0].country, "UK");
}

#[test]
fn ats_lever_non_array_returns_empty() {
    let co = mk_company(AtsPlatform::Lever, "lev", "LevCo", "US");
    assert!(parse_lever(&co, r#"{"jobs":[]}"#).unwrap().is_empty());
}

#[test]
fn ats_lever_falls_back_to_apply_url() {
    let co = mk_company(AtsPlatform::Lever, "lev", "LevCo", "US");
    let body = r#"[{"text":"SRE","applyUrl":"https://jobs.lever.co/lev/9/apply"}]"#;
    let jobs = parse_lever(&co, body).unwrap();
    assert_eq!(jobs[0].apply_url, "https://jobs.lever.co/lev/9/apply");
}

#[test]
fn ats_lever_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Lever, "lev", "LevCo", "US");
    assert!(parse_lever(&co, "not-json").is_err());
}

#[test]
fn ats_ashby_parses_compensation_summary_and_remote() {
    let co = mk_company(AtsPlatform::Ashby, "ash", "AshCo", "US");
    let body = r#"{"jobs":[{
        "title":"ML Engineer",
        "jobUrl":"https://jobs.ashbyhq.com/ash/1",
        "location":"New York",
        "isRemote":true,
        "publishedAt":"2026-02-01",
        "compensation":{"compensationTierSummary":"$150,000 - $200,000 USD"},
        "descriptionPlain":"Work on ranking."
    }]}"#;
    let jobs = parse_ashby(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].salary_min, Some(150_000));
    assert_eq!(jobs[0].salary_max, Some(200_000));
    assert_eq!(jobs[0].currency.as_deref(), Some("USD"));
}

#[test]
fn ats_ashby_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Ashby, "ash", "AshCo", "US");
    assert!(parse_ashby(&co, "[").is_err());
}

#[test]
fn ats_workday_resolves_relative_external_path() {
    let co = mk_company(AtsPlatform::Workday, "acme/wd5/External", "Acme", "US");
    let body = r#"{"jobPostings":[{
        "title":"Platform Engineer",
        "externalPath":"/job/Austin/Platform-Engineer_R123",
        "locationsText":"Austin, TX",
        "postedOn":"Posted Today",
        "bulletFields":["R123","Full time"]
    }]}"#;
    let jobs = parse_workday(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(
        jobs[0].apply_url,
        "https://example.com/acme/wd5/External/job/Austin/Platform-Engineer_R123"
    );
    assert_eq!(jobs[0].snippet.as_deref(), Some("R123 · Full time"));
}

#[test]
fn ats_workday_preserves_absolute_external_path() {
    let co = mk_company(AtsPlatform::Workday, "acme/wd5/External", "Acme", "US");
    let body = r#"{"jobPostings":[{
        "title":"Security Engineer",
        "externalPath":"https://careers.acme.example/jobs/99"
    }]}"#;
    let jobs = parse_workday(&co, body).unwrap();
    assert_eq!(jobs[0].apply_url, "https://careers.acme.example/jobs/99");
}

#[test]
fn ats_workday_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Workday, "acme/wd5/External", "Acme", "US");
    assert!(parse_workday(&co, "bad").is_err());
}

#[test]
fn ats_smartrecruiters_parses_location_and_country() {
    let co = mk_company(AtsPlatform::SmartRecruiters, "sr", "SR Inc", "GLOBAL");
    let body = r#"{"content":[{
        "name":"Data Scientist",
        "id":"743999",
        "releasedDate":"2026-01-20T00:00:00Z",
        "location":{"city":"Berlin","country":"de","remote":true}
    }]}"#;
    let jobs = parse_smartrecruiters(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].country, "DE");
    assert_eq!(jobs[0].location, "Berlin, de");
    assert!(jobs[0].remote);
    assert_eq!(
        jobs[0].apply_url,
        "https://jobs.smartrecruiters.com/sr/743999"
    );
}

#[test]
fn ats_smartrecruiters_falls_back_to_board_url_without_id() {
    let co = mk_company(AtsPlatform::SmartRecruiters, "sr", "SR Inc", "DE");
    let body = r#"{"content":[{"name":"Designer"}]}"#;
    let jobs = parse_smartrecruiters(&co, body).unwrap();
    assert_eq!(jobs[0].apply_url, co.board_url);
}

#[test]
fn ats_workable_builds_shortcode_url_when_url_missing() {
    let co = mk_company(AtsPlatform::Workable, "wk", "WorkCo", "GLOBAL");
    let body = r#"{"jobs":[{
        "title":"Frontend Dev",
        "shortcode":"AB12CD",
        "city":"Paris",
        "country":"France",
        "telecommuting":true,
        "created_at":"2026-01-01"
    }]}"#;
    let jobs = parse_workable(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].apply_url, "https://apply.workable.com/wk/j/AB12CD/");
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].country, "FR");
}

#[test]
fn ats_workable_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Workable, "wk", "WorkCo", "US");
    assert!(parse_workable(&co, "{").is_err());
}

#[test]
fn ats_recruitee_parses_country_code_and_html_salary() {
    let co = mk_company(AtsPlatform::Recruitee, "rec", "RecCo", "GLOBAL");
    let body = r#"{"offers":[{
        "title":"DevOps Engineer",
        "careers_url":"https://rec.recruitee.com/o/devops",
        "location":"Amsterdam",
        "country_code":"nl",
        "remote":false,
        "published_at":"2026-02-10",
        "description":"<p>EUR 85,000 - 105,000</p>"
    }]}"#;
    let jobs = parse_recruitee(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].country, "NL");
    assert_eq!(jobs[0].salary_min, Some(85_000));
    assert_eq!(jobs[0].salary_max, Some(105_000));
    assert_eq!(jobs[0].currency.as_deref(), Some("EUR"));
}

#[test]
fn ats_breezy_parses_remote_and_salary() {
    let co = mk_company(AtsPlatform::Breezy, "brz", "BreezyCo", "US");
    let body = r#"[{
        "name":"QA Lead",
        "url":"https://brz.breezy.hr/p/qa-lead",
        "published_date":"2026-01-05",
        "salary":"$110k - $130k",
        "location":{"name":"Toronto, Canada","is_remote":true}
    }]"#;
    let jobs = parse_breezy(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].country, "CA");
    assert_eq!(jobs[0].salary_min, Some(110_000));
    assert_eq!(jobs[0].salary_max, Some(130_000));
}

#[test]
fn ats_personio_xml_parses_positions() {
    let co = mk_company(AtsPlatform::Personio, "pers", "Pers GmbH", "DE");
    let xml = r#"<workzag-jobs>
        <position>
            <id>42</id>
            <name>Rust Systems Engineer</name>
            <office>Munich</office>
            <createdAt>2026-01-12</createdAt>
            <jobDescriptions><jobDescription><value>Remote EU possible. EUR 90k - 110k</value></jobDescription></jobDescriptions>
        </position>
    </workzag-jobs>"#;
    let jobs = parse_personio_xml(&co, xml).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].title, "Rust Systems Engineer");
    assert_eq!(jobs[0].apply_url, "https://example.com/pers/job/42");
    assert_eq!(jobs[0].country, "DE");
    assert!(jobs[0].remote);
}

#[test]
fn ats_personio_xml_rejects_doctype() {
    let co = mk_company(AtsPlatform::Personio, "pers", "Pers", "DE");
    let xml = r#"<!DOCTYPE x [<!ENTITY a "b">]><workzag-jobs/>"#;
    assert!(parse_personio_xml(&co, xml).is_err());
}

#[test]
fn ats_teamtailor_rss_parses_items() {
    let co = mk_company(AtsPlatform::Teamtailor, "tt", "TT AB", "GLOBAL");
    let xml = r#"<rss><channel><item>
        <title>Site Reliability Engineer</title>
        <link>https://tt.teamtailor.com/jobs/7</link>
        <pubDate>Mon, 12 Jan 2026 00:00:00 GMT</pubDate>
        <description><![CDATA[<p>London or remote.</p>]]></description>
    </item></channel></rss>"#;
    let jobs = parse_teamtailor_rss(&co, xml).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].country, "UK");
    assert!(jobs[0].remote);
}

#[test]
fn ats_dispatch_covers_all_ten_platforms() {
    let cases = [
        (AtsPlatform::Greenhouse, r#"{"jobs":[]}"#),
        (AtsPlatform::Lever, "[]"),
        (AtsPlatform::Ashby, r#"{"jobs":[]}"#),
        (AtsPlatform::Workday, r#"{"jobPostings":[]}"#),
        (AtsPlatform::SmartRecruiters, r#"{"content":[]}"#),
        (AtsPlatform::Workable, r#"{"jobs":[]}"#),
        (AtsPlatform::Recruitee, r#"{"offers":[]}"#),
        (AtsPlatform::Personio, "<workzag-jobs/>"),
        (AtsPlatform::Teamtailor, "<rss><channel/></rss>"),
        (AtsPlatform::Breezy, "[]"),
    ];
    for (plat, body) in cases {
        let co = mk_company(plat, "acme", "Acme", "US");
        let parsed = parse_ats_response(&co, body).expect("dispatch succeeds");
        assert!(parsed.is_empty(), "empty body for {plat:?}");
    }
}

#[test]
fn ats_build_request_workday_uses_post_json() {
    let co = mk_company(AtsPlatform::Workday, "stripe/wd5/External", "Stripe", "US");
    let req = build_ats_request(&co, "rust");
    assert_eq!(req.method, HttpMethod::Post);
    assert!(req.url.contains("stripe.wd5.myworkdayjobs.com"));
    assert_eq!(req.content_type.as_deref(), Some("application/json"));
    let body = String::from_utf8(req.body.expect("body")).unwrap();
    assert!(body.contains("rust"));
}

#[test]
fn ats_build_request_all_platforms_use_https() {
    for plat in [
        AtsPlatform::Greenhouse,
        AtsPlatform::Lever,
        AtsPlatform::Ashby,
        AtsPlatform::Workday,
        AtsPlatform::SmartRecruiters,
        AtsPlatform::Workable,
        AtsPlatform::Recruitee,
        AtsPlatform::Personio,
        AtsPlatform::Teamtailor,
        AtsPlatform::Breezy,
    ] {
        let co = mk_company(plat, "acme", "Acme", "US");
        let req = build_ats_request(&co, "engineer");
        assert!(req.url.starts_with("https://"), "bad url for {plat:?}");
    }
}

// ============================================================================
// 2. Extended Tier 1 ATS parsers & URL builders (tier1_ext)
// ============================================================================

#[test]
fn tier1_ext_kind_roundtrip_and_aliases() {
    assert_eq!(Tier1ExtKind::ALL.len(), 4);
    for kind in Tier1ExtKind::ALL {
        assert_eq!(Tier1ExtKind::from_name(kind.as_str()), Some(kind));
    }
    assert_eq!(
        Tier1ExtKind::from_name("workable-xml"),
        Some(Tier1ExtKind::WorkableXml)
    );
    assert_eq!(
        Tier1ExtKind::from_name("bamboo"),
        Some(Tier1ExtKind::BambooHr)
    );
    assert_eq!(
        Tier1ExtKind::from_name("pinpointhq"),
        Some(Tier1ExtKind::Pinpoint)
    );
    assert_eq!(
        Tier1ExtKind::from_name("join.com"),
        Some(Tier1ExtKind::Join)
    );
    assert_eq!(Tier1ExtKind::from_name("unknown"), None);
}

#[test]
fn tier1_ext_url_builders_sanitize_slug() {
    assert_eq!(
        build_workable_xml_url(" /acme corp/ "),
        "https://apply.workable.com/acmecorp/jobs.xml"
    );
    assert_eq!(
        build_bamboohr_url("my-org!"),
        "https://my-org.bamboohr.com/careers/list"
    );
    assert_eq!(
        build_pinpoint_url("org_1"),
        "https://org_1.pinpointhq.com/jobs.json"
    );
    assert_eq!(
        build_join_url("acme.io"),
        "https://join.com/companies/acme.io"
    );
    assert_eq!(
        build_tier1_ext_url(Tier1ExtKind::BambooHr, "acme"),
        "https://acme.bamboohr.com/careers/list"
    );
}

#[test]
fn tier1_ext_workable_xml_parses_job_tags_and_entities() {
    let co = mk_company(AtsPlatform::Workable, "wk", "WorkCo", "US");
    let xml = r#"<jobs><job>
        <title>R&amp;D Engineer</title>
        <shortcode>ZZ99</shortcode>
        <city>Austin</city>
        <country>United States</country>
        <telecommuting>true</telecommuting>
        <description><![CDATA[<p>Salary $140k - $170k</p>]]></description>
        <employment_type>Full-Time</employment_type>
    </job></jobs>"#;
    let jobs = parse_workable_xml(&co, xml).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].title, "R&D Engineer");
    assert_eq!(jobs[0].apply_url, "https://apply.workable.com/wk/j/ZZ99/");
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].salary_min, Some(140_000));
    assert_eq!(jobs[0].employment_type.as_deref(), Some("full-time"));
}

#[test]
fn tier1_ext_workable_xml_falls_back_to_item_tags() {
    let co = mk_company(AtsPlatform::Workable, "wk", "WorkCo", "US");
    let xml = r#"<rss><channel><item>
        <title>SRE</title>
        <link>https://apply.workable.com/wk/j/1/</link>
    </item></channel></rss>"#;
    let jobs = parse_workable_xml(&co, xml).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].title, "SRE");
}

#[test]
fn tier1_ext_bamboohr_parses_result_and_root_array() {
    let co = mk_company(AtsPlatform::Greenhouse, "bhr", "BambooCo", "US");
    let wrapped = r#"{"result":[{
        "id":101,
        "jobOpeningName":"Product Manager",
        "locationType":"Remote",
        "compensation":"$130k - $155k",
        "employmentStatusLabel":"Full-Time"
    }]}"#;
    let jobs = parse_bamboohr_careers(&co, wrapped).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].apply_url, "https://bhr.bamboohr.com/careers/101");
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].salary_min, Some(130_000));

    let array = r#"[{"id":"202","title":"Designer","jobOpeningShareUrl":"https://bhr.bamboohr.com/careers/202"}]"#;
    let jobs2 = parse_bamboohr_careers(&co, array).unwrap();
    assert_eq!(jobs2.len(), 1);
    assert_eq!(jobs2[0].title, "Designer");
}

#[test]
fn tier1_ext_pinpoint_parses_workplace_and_description() {
    let co = mk_company(AtsPlatform::Greenhouse, "pin", "PinCo", "UK");
    let body = r#"{"data":[{
        "title":"Staff Engineer",
        "url":"https://pin.pinpointhq.com/en/postings/1",
        "workplace_type":"remote",
        "employment_type":"Permanent",
        "description":"Build APIs. £95k - £120k"
    }]}"#;
    let jobs = parse_pinpoint_jobs(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].work_mode.as_deref(), Some("remote"));
    assert_eq!(jobs[0].currency.as_deref(), Some("GBP"));
}

#[test]
fn tier1_ext_join_and_dispatch_work() {
    let co = mk_company(AtsPlatform::Greenhouse, "joinco", "JoinCo", "DE");
    let body =
        r#"{"jobs":[{"title":"Account Executive","url":"https://join.com/companies/joinco/1"}]}"#;
    let jobs = parse_join_careers(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    let dispatched = parse_tier1_ext(Tier1ExtKind::Join, &co, body).unwrap();
    assert_eq!(dispatched.len(), 1);
}

// ============================================================================
// 3. Wave B2 ATS parsers & URL builders
// ============================================================================

#[test]
fn wave_b2_kind_roundtrip_and_aliases() {
    assert_eq!(WaveB2AtsKind::ALL.len(), 7);
    for kind in WaveB2AtsKind::ALL {
        assert_eq!(WaveB2AtsKind::from_name(kind.as_str()), Some(kind));
    }
    assert_eq!(
        WaveB2AtsKind::from_name("applytojob"),
        Some(WaveB2AtsKind::JazzHr)
    );
    assert_eq!(WaveB2AtsKind::from_name("missing"), None);
}

#[test]
fn wave_b2_board_and_api_urls_are_https() {
    for kind in WaveB2AtsKind::ALL {
        assert!(build_board_url(kind, "acme").starts_with("https://"));
        assert!(build_api_url(kind, "acme").starts_with("https://"));
    }
    assert!(build_api_url(WaveB2AtsKind::Comeet, "uid123/tok456").contains("token=tok456"));
    assert!(!build_api_url(WaveB2AtsKind::Comeet, "uid123").contains("token="));
}

#[test]
fn wave_b2_rippling_parses_array_and_object() {
    let co = mk_company(AtsPlatform::Greenhouse, "rip", "RipCo", "US");
    let body = r#"[{"name":"Systems Eng","uuid":"u1","workLocation":{"label":"Remote US"},"description":{"role":"Rust"}}]"#;
    let jobs = parse_rippling(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].apply_url, "https://ats.rippling.com/rip/jobs/u1");
    assert!(jobs[0].remote);

    let obj = r#"{"jobs":[{"title":"Eng Manager","url":"https://ats.rippling.com/rip/jobs/2"}]}"#;
    assert_eq!(parse_rippling(&co, obj).unwrap().len(), 1);
}

#[test]
fn wave_b2_gem_parses_graphql_shape() {
    let co = mk_company(AtsPlatform::Greenhouse, "gemco", "GemCo", "US");
    let body = r#"{"data":{"jobPosts":[{
        "title":"Security Researcher",
        "id":"g1",
        "location_type":"remote",
        "locations":[{"name":"San Francisco"}],
        "content":"AppSec"
    }]}}"#;
    let jobs = parse_gem(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].apply_url, "https://jobs.gem.com/gemco/g1");
}

#[test]
fn wave_b2_comeet_parses_nested_location_and_details() {
    let co = mk_company(AtsPlatform::Greenhouse, "cmt", "ComeetCo", "GLOBAL");
    let body = r#"{"positions":[{
        "name":"Solutions Architect",
        "url_comeet_hosted_page":"https://www.comeet.com/jobs/cmt/1",
        "location":{"city":"London","country":"UK","is_remote":true},
        "details":[{"value":"<p>Work with customers.</p>"}]
    }]}"#;
    let jobs = parse_comeet(&co, body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].country, "UK");
}

#[test]
fn wave_b2_dispatch_empty_json_variants() {
    let co = mk_company(AtsPlatform::Greenhouse, "acme", "Acme", "US");
    for kind in [
        WaveB2AtsKind::Rippling,
        WaveB2AtsKind::Gem,
        WaveB2AtsKind::Comeet,
        WaveB2AtsKind::Join,
    ] {
        assert!(parse_wave_b2(kind, &co, "[]").unwrap().is_empty());
    }
}

// ============================================================================
// 4. xml_safe
// ============================================================================

#[test]
fn xml_safe_resolves_all_five_predefined_entities() {
    let xml = r#"<root><item><title>&amp;&lt;&gt;&quot;&apos;</title></item></root>"#;
    let items = parse_xml_items(xml, "item", MAX_XML_BYTES, MAX_XML_ITEMS, "t").unwrap();
    assert_eq!(items[0].get("title").map(String::as_str), Some("&<>\"'"));
}

#[test]
fn xml_safe_resolves_decimal_and_hex_char_refs() {
    let xml = r#"<root><item><title>&#65;&#x42;&#x2014;</title></item></root>"#;
    let items = parse_xml_items(xml, "item", MAX_XML_BYTES, MAX_XML_ITEMS, "t").unwrap();
    assert_eq!(
        items[0].get("title").map(String::as_str),
        Some("AB\u{2014}")
    );
}

#[test]
fn xml_safe_rejects_custom_named_entity() {
    let xml = r#"<root><item><title>&nbsp;</title></item></root>"#;
    let err = parse_xml_items(xml, "item", MAX_XML_BYTES, MAX_XML_ITEMS, "t").unwrap_err();
    assert!(err.to_string().contains("nbsp"));
}

#[test]
fn xml_safe_item_tags_match_case_insensitively() {
    let xml = r#"<feed><JOB><title>A</title></JOB><Item><title>B</title></Item></feed>"#;
    let items = parse_xml_items_any(xml, &["job", "item"], MAX_XML_BYTES, 10, "t").unwrap();
    assert_eq!(items.len(), 2);
}

#[test]
fn xml_safe_keeps_first_non_empty_duplicate_child() {
    let xml =
        r#"<root><item><title></title><title>First</title><title>Second</title></item></root>"#;
    let items = parse_xml_items(xml, "item", MAX_XML_BYTES, 10, "t").unwrap();
    assert_eq!(items[0].get("title").map(String::as_str), Some("First"));
}

#[test]
fn xml_safe_accepts_exact_max_depth_and_rejects_over() {
    let build = |depth: usize| {
        let mut s = String::new();
        for i in 0..depth {
            s.push_str(&format!("<n{i}>"));
        }
        s.push('x');
        for i in (0..depth).rev() {
            s.push_str(&format!("</n{i}>"));
        }
        s
    };
    assert!(parse_xml_items(&build(MAX_XML_DEPTH), "item", MAX_XML_BYTES, 10, "t").is_ok());
    assert!(parse_xml_items(&build(MAX_XML_DEPTH + 1), "item", MAX_XML_BYTES, 10, "t").is_err());
}

#[test]
fn xml_safe_ignores_comments_and_pi() {
    let xml = r#"<?xml version="1.0"?><!-- comment --><root><item><title>Ok</title></item></root>"#;
    let items = parse_xml_items(xml, "item", MAX_XML_BYTES, 10, "t").unwrap();
    assert_eq!(items.len(), 1);
}

// ============================================================================
// 5. boards_loader
// ============================================================================

#[test]
fn boards_loader_csv_handles_quoted_company_name_with_comma() {
    let csv = "ats,slug,company_name,open_jobs,board_url,api_url\ngreenhouse,acme,\"Acme, Inc.\",5,https://boards.greenhouse.io/acme,https://boards-api.greenhouse.io/v1/boards/acme/jobs\n";
    let rows = parse_boards_csv(csv).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].company_name, "Acme, Inc.");
    assert_eq!(rows[0].open_jobs, 5);
}

#[test]
fn boards_loader_csv_handles_escaped_double_quotes() {
    let csv = "greenhouse,q,\"Best \"\"Rust\"\" Shop\",3,https://boards.greenhouse.io/q\n";
    let rows = parse_boards_csv(csv).unwrap();
    assert_eq!(rows[0].company_name, "Best \"Rust\" Shop");
}

#[test]
fn boards_loader_csv_rejects_non_http_board_and_api_urls() {
    let csv = "ats,slug,company_name,open_jobs,board_url,api_url\n\
        greenhouse,a,A,1,javascript:alert(1),\n\
        greenhouse,b,B,1,https://boards.greenhouse.io/b,ftp://evil/api\n\
        greenhouse,c,C,1,https://boards.greenhouse.io/c,https://api.example/c\n";
    let rows = parse_boards_csv(csv).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].slug, "c");
}

#[test]
fn boards_loader_csv_defaults_company_name_to_slug() {
    let csv = "lever,myco,,0,https://jobs.lever.co/myco\n";
    let rows = parse_boards_csv(csv).unwrap();
    assert_eq!(rows[0].company_name, "myco");
}

#[test]
fn boards_loader_csv_enforces_max_bytes() {
    let huge = "a".repeat(MAX_BOARDS_CSV_BYTES + 1);
    assert!(parse_boards_csv(&huge).is_err());
}

#[test]
fn boards_loader_json_parses_object_and_array_roots() {
    let obj = r#"{"boards":[{"ats":"ASHBY","slug":"linear","open_jobs":10}]}"#;
    let rows = parse_crawler_boards_json(obj).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].ats, "ashby");
    assert_eq!(rows[0].board_url, "https://jobs.ashbyhq.com/linear");

    let arr = r#"[{"ats":"pinpoint","slug":"org"}]"#;
    let rows2 = parse_crawler_boards_json(arr).unwrap();
    assert_eq!(rows2[0].board_url, "https://org.pinpointhq.com");
}

#[test]
fn boards_loader_json_rejects_wrong_root_type() {
    assert!(parse_crawler_boards_json(r#"{"foo":"bar"}"#).is_err());
    assert!(parse_crawler_boards_json("not json").is_err());
}

#[test]
fn boards_loader_json_enforces_max_bytes() {
    let huge = " ".repeat(MAX_BOARDS_CSV_BYTES + 1);
    assert!(parse_crawler_boards_json(&huge).is_err());
}

#[test]
fn boards_loader_prune_gone_supports_colon_map_and_grouped_arrays() {
    let entries = parse_crawler_boards_json(
        r#"{"boards":[
            {"ats":"greenhouse","slug":"dead1"},
            {"ats":"lever","slug":"dead2"},
            {"ats":"ashby","slug":"alive"}
        ]}"#,
    )
    .unwrap();
    let gone = r#"{"greenhouse:dead1":true,"lever":["dead2"]}"#;
    let kept = prune_gone_boards(entries, gone);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].slug, "alive");
}

#[test]
fn boards_loader_prune_gone_ignores_invalid_json() {
    let entries = parse_crawler_boards_json(r#"[{"ats":"lever","slug":"keep"}]"#).unwrap();
    let kept = prune_gone_boards(entries, "{bad");
    assert_eq!(kept.len(), 1);
}

// ============================================================================
// 6. normalize (salary, remote, country, canonicalize_url, dedup_key, html)
// ============================================================================

#[test]
fn normalize_salary_empty_and_non_salary_return_none() {
    assert!(parse_salary("").is_none());
    assert!(parse_salary("   ").is_none());
    assert!(parse_salary("5 years of Rust experience").is_none());
}

#[test]
fn normalize_salary_k_range_usd() {
    let s = parse_salary("$120k - $160k").unwrap();
    assert_eq!(s.min, Some(120_000));
    assert_eq!(s.max, Some(160_000));
    assert_eq!(s.currency, "USD");
}

#[test]
fn normalize_salary_k_range_eur_and_inverted_order() {
    let s = parse_salary("€95k to €75k").unwrap();
    assert_eq!(s.min, Some(75_000));
    assert_eq!(s.max, Some(95_000));
    assert_eq!(s.currency, "EUR");
}

#[test]
fn normalize_salary_full_range_gbp() {
    let s = parse_salary("£80,000 – £110,000").unwrap();
    assert_eq!(s.min, Some(80_000));
    assert_eq!(s.max, Some(110_000));
    assert_eq!(s.currency, "GBP");
}

#[test]
fn normalize_salary_lpa_inr() {
    let s = parse_salary("₹25 - 40 LPA").unwrap();
    assert_eq!(s.min, Some(2_500_000));
    assert_eq!(s.max, Some(4_000_000));
    assert_eq!(s.currency, "INR");
}

#[test]
fn normalize_salary_hourly_annualizes_at_2080() {
    let s = parse_salary("$50 - $75/hr").unwrap();
    assert_eq!(s.min, Some(104_000));
    assert_eq!(s.max, Some(156_000));
    assert_eq!(s.currency, "USD");
}

#[test]
fn normalize_salary_single_hourly() {
    let s = parse_salary("£60 per hour").unwrap();
    assert_eq!(s.min, Some(124_800));
    assert_eq!(s.max, Some(124_800));
    assert_eq!(s.currency, "GBP");
}

#[test]
fn normalize_salary_single_full_value() {
    let s = parse_salary("CAD 145,000").unwrap();
    assert_eq!(s.min, Some(145_000));
    assert_eq!(s.max, Some(145_000));
    assert_eq!(s.currency, "CAD");
}

#[test]
fn normalize_salary_below_threshold_ignored() {
    assert!(parse_salary("$5k - $10k").is_none());
    assert!(parse_salary("$15,000").is_none());
}

#[test]
fn normalize_salary_decimal_k_range() {
    let s = parse_salary("AUD 110.5k - 135.5k").unwrap();
    assert_eq!(s.min, Some(110_500));
    assert_eq!(s.max, Some(135_500));
    assert_eq!(s.currency, "AUD");
}

#[test]
fn normalize_detect_remote_positive_and_negative() {
    assert!(detect_remote("Remote", "Engineer", None));
    assert!(detect_remote("", "Engineer (WFH)", None));
    assert!(detect_remote("Anywhere", "Dev", None));
    assert!(detect_remote("", "Dev", Some("Distributed team")));
    assert!(detect_remote("", "Dev", Some("Telecommute friendly")));
    assert!(!detect_remote(
        "Austin, TX",
        "Engineer",
        Some("On-site only")
    ));
    assert!(!detect_remote(
        "Remote",
        "Engineer",
        Some("No remote allowed")
    ));
    assert!(!detect_remote("Berlin", "Backend Engineer", None));
}

#[test]
fn normalize_infer_country_major_cities_and_fallback() {
    assert_eq!(infer_country("Bengaluru", "GLOBAL"), "IN");
    assert_eq!(infer_country("Hyderabad, India", "US"), "IN");
    assert_eq!(infer_country("London, UK", "GLOBAL"), "UK");
    assert_eq!(infer_country("Berlin", "GLOBAL"), "DE");
    assert_eq!(infer_country("Paris", "GLOBAL"), "FR");
    assert_eq!(infer_country("Amsterdam", "GLOBAL"), "NL");
    assert_eq!(infer_country("Toronto", "GLOBAL"), "CA");
    assert_eq!(infer_country("Sydney", "GLOBAL"), "AU");
    assert_eq!(infer_country("Singapore", "GLOBAL"), "SG");
    assert_eq!(infer_country("Tokyo", "GLOBAL"), "JP");
    assert_eq!(infer_country("Seattle", "GLOBAL"), "US");
    assert_eq!(infer_country("Dubai", "GLOBAL"), "AE");
    assert_eq!(infer_country("Worldwide", "US"), "GLOBAL");
    assert_eq!(infer_country("Mars Colony", "ch"), "CH");
    assert_eq!(infer_country("Unknown", ""), "GLOBAL");
}

#[test]
fn normalize_canonicalize_url_strips_tracking_and_trailing_slash() {
    let raw =
        "https://example.com/jobs/1/?utm_source=x&utm_medium=y&gh_src=z&fbclid=1&role=eng#top";
    assert_eq!(
        canonicalize_url(raw),
        "https://example.com/jobs/1/?role=eng"
    );
    assert_eq!(
        canonicalize_url("https://example.com/jobs/1/?utm_source=x#top"),
        "https://example.com/jobs/1"
    );
}

#[test]
fn normalize_canonicalize_url_preserves_clean_invalid_as_lowercase() {
    assert_eq!(canonicalize_url("Not-A-URL"), "not-a-url");
}

#[test]
fn normalize_dedup_key_strips_punctuation_and_case() {
    assert_eq!(
        dedup_key("Acme, Inc.!", "Sr. Rust / Go Engineer"),
        "acme inc|sr rust go engineer"
    );
}

#[test]
fn normalize_decode_html_entities_and_fixed_point() {
    assert_eq!(decode_html_entities("A &amp; B &mdash; C"), "A & B — C");
    assert_eq!(decode_html_entities_fixed_point("&amp;lt;b&amp;gt;"), "<b>");
}

#[test]
fn normalize_strip_html_snippet_truncates_cleanly() {
    let s = strip_html_snippet("<p>Hello <b>world</b></p>", 50).unwrap();
    assert_eq!(s, "Hello world");
    assert!(strip_html_snippet("   <br/>  ", 50).is_none());
}

#[test]
fn normalize_job_description_extracts_sections_salary_remote_and_truncates() {
    let raw = "<script>alert(1)</script><h2>Requirements</h2><p>Rust 5+ years</p><h2>Benefits</h2><p>Remote friendly. $150k - $180k</p>";
    let norm = normalize_job_description(raw, 40);
    assert!(!norm.text.contains("alert"));
    assert!(norm.truncated);
    assert!(norm.text.ends_with("..."));
    assert!(norm.remote);
    assert_eq!(norm.salary.as_ref().and_then(|s| s.min), Some(150_000));
    assert!(norm.sections.iter().any(|(k, _)| k == "requirements"));
    assert!(norm.sections.iter().any(|(k, _)| k == "benefits"));
}

#[test]
fn normalize_job_description_empty_and_zero_limit() {
    let empty = normalize_job_description("   ", 100);
    assert!(empty.text.is_empty());
    assert!(!empty.truncated);
    let zero = normalize_job_description("<p>Hello</p>", 0);
    assert!(zero.text.is_empty());
    assert!(zero.truncated);
}

// ============================================================================
// 7. rank (score_job, passes_filters, dedup_and_rank, sort_jobs)
// ============================================================================

#[test]
fn rank_score_prefers_ats_over_feed_over_dork() {
    let q = JobQuery::new("rust engineer");
    let ats = mk_job(
        "A",
        "Rust Engineer",
        "https://a/1",
        JobTier::Ats,
        "US",
        false,
    );
    let feed = mk_job(
        "A",
        "Rust Engineer",
        "https://a/1",
        JobTier::Feed,
        "US",
        false,
    );
    let dork = mk_job(
        "A",
        "Rust Engineer",
        "https://a/1",
        JobTier::Dork,
        "US",
        false,
    );
    assert!(score_job(&ats, &q) > score_job(&feed, &q));
    assert!(score_job(&feed, &q) > score_job(&dork, &q));
}

#[test]
fn rank_score_rewards_salary_posted_country_and_remote() {
    let mut q = JobQuery::new("rust");
    q.country = Some("US".to_string());
    q.remote_only = true;
    let bare = mk_job("A", "Rust", "https://a/1", JobTier::Feed, "DE", false);
    let mut rich = mk_job("A", "Rust", "https://a/1", JobTier::Feed, "US", true);
    rich.salary_min = Some(150_000);
    rich.posted = Some("2026-01-01".to_string());
    assert!(score_job(&rich, &q) > score_job(&bare, &q) + 2.0);
}

#[test]
fn rank_passes_filters_checks_remote_salary_and_country() {
    let mut q = JobQuery::new("rust");
    q.remote_only = true;
    q.salary_min = Some(120_000);
    q.country = Some("US".to_string());

    let mut ok = mk_job("A", "Rust", "https://a/1", JobTier::Ats, "US", true);
    ok.salary_max = Some(150_000);
    assert!(passes_filters(&ok, &q));

    let mut ok_global = mk_job("A", "Rust", "https://a/1", JobTier::Ats, "GLOBAL", true);
    ok_global.salary_min = Some(130_000);
    assert!(passes_filters(&ok_global, &q));

    let no_salary = mk_job("A", "Rust", "https://a/1", JobTier::Ats, "US", true);
    assert!(!passes_filters(&no_salary, &q));

    let mut low_salary = ok.clone();
    low_salary.salary_min = Some(80_000);
    low_salary.salary_max = Some(100_000);
    assert!(!passes_filters(&low_salary, &q));

    let mut onsite = ok.clone();
    onsite.remote = false;
    assert!(!passes_filters(&onsite, &q));

    let mut wrong_country = ok;
    wrong_country.country = "DE".to_string();
    assert!(!passes_filters(&wrong_country, &q));
}

#[test]
fn rank_dedup_and_rank_merges_by_company_title_and_prefers_ats() {
    let q = JobQuery::new("rust");
    let mut feed = mk_job(
        "Acme",
        "Rust Dev",
        "https://feed/1",
        JobTier::Feed,
        "GLOBAL",
        false,
    );
    feed.salary_min = Some(140_000);
    feed.salary_max = Some(160_000);
    feed.currency = Some("USD".to_string());
    let mut ats = mk_job(
        "Acme!",
        "rust dev",
        "https://ats/1",
        JobTier::Ats,
        "US",
        true,
    );
    ats.posted = Some("2026-02-01".to_string());

    let out = dedup_and_rank(vec![vec![feed], vec![ats]], &q);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].tier, JobTier::Ats);
    assert_eq!(out[0].apply_url, "https://ats/1");
    assert_eq!(out[0].salary_min, Some(140_000));
    assert_eq!(out[0].posted.as_deref(), Some("2026-02-01"));
    assert!(out[0].remote);
    assert_eq!(out[0].country, "US");
}

#[test]
fn rank_dedup_and_rank_dedups_by_canonical_url() {
    let q = JobQuery::new("rust");
    let a = mk_job(
        "A",
        "Title 1",
        "https://x.com/j/1?utm_source=a",
        JobTier::Ats,
        "US",
        true,
    );
    let b = mk_job(
        "B",
        "Title 2",
        "https://x.com/j/1/?ref=b#frag",
        JobTier::Feed,
        "US",
        true,
    );
    let out = dedup_and_rank(vec![vec![a, b]], &q);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].apply_url, "https://x.com/j/1");
}

#[test]
fn rank_sort_jobs_date_and_salary() {
    let mut a = mk_job("A", "One", "https://a/1", JobTier::Ats, "US", true);
    a.posted = Some("2026-01-01".to_string());
    a.salary_max = Some(200_000);
    let mut b = mk_job("B", "Two", "https://b/2", JobTier::Ats, "US", true);
    b.posted = Some("2026-02-01".to_string());
    b.salary_max = Some(100_000);

    let mut jobs = vec![a.clone(), b.clone()];
    sort_jobs(&mut jobs, JobSort::Date);
    assert_eq!(jobs[0].title, "Two");
    sort_jobs(&mut jobs, JobSort::Salary);
    assert_eq!(jobs[0].title, "One");
}

// ============================================================================
// 8. registry, select_targets, and ats_catalog
// ============================================================================

#[test]
fn registry_detect_from_url_covers_major_platforms() {
    assert_eq!(
        detect_from_url("https://boards.greenhouse.io/stripe").map(|c| (c.ats, c.slug)),
        Some((AtsPlatform::Greenhouse, "stripe".to_string()))
    );
    assert_eq!(
        detect_from_url("https://jobs.lever.co/netlify").map(|c| (c.ats, c.slug)),
        Some((AtsPlatform::Lever, "netlify".to_string()))
    );
    assert_eq!(
        detect_from_url("https://jobs.ashbyhq.com/linear").map(|c| (c.ats, c.slug)),
        Some((AtsPlatform::Ashby, "linear".to_string()))
    );
    assert_eq!(
        detect_from_url("https://nvidia.wd5.myworkdayjobs.com/NVIDIAExternalCareerSite")
            .map(|c| (c.ats, c.slug)),
        Some((
            AtsPlatform::Workday,
            "nvidia/wd5/NVIDIAExternalCareerSite".to_string()
        ))
    );
    assert_eq!(
        detect_from_url("https://jobs.smartrecruiters.com/Visa").map(|c| (c.ats, c.slug)),
        Some((AtsPlatform::SmartRecruiters, "Visa".to_string()))
    );
    assert_eq!(
        detect_from_url("https://apply.workable.com/acme").map(|c| (c.ats, c.slug)),
        Some((AtsPlatform::Workable, "acme".to_string()))
    );
    assert!(detect_from_url("https://random.example.org/careers").is_none());
}

#[test]
fn registry_detect_ats_target_empty_returns_none() {
    assert!(detect_ats_target("   ").is_none());
    assert!(detect_ats_target("https://boards.greenhouse.io/openai").is_some());
}

#[test]
fn registry_companies_and_boards_are_populated() {
    assert!(ats_companies().len() >= 100);
    let global = filter_job_boards(Some("GLOBAL"), None);
    assert!(!global.is_empty());
    assert!(
        global
            .iter()
            .all(|b| b.country.eq_ignore_ascii_case("GLOBAL"))
    );
}

#[test]
fn ats_select_targets_explicit_companies_and_country_filter() {
    let mut q = JobQuery::new("rust");
    q.companies = vec![
        "https://boards.greenhouse.io/acme".to_string(),
        "https://jobs.lever.co/beta".to_string(),
    ];
    let targets = select_targets(&q);
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].ats, AtsPlatform::Greenhouse);
    assert_eq!(targets[1].ats, AtsPlatform::Lever);

    let mut q2 = JobQuery::new("rust");
    q2.country = Some("IN".to_string());
    q2.max_ats_boards = 5;
    let in_targets = select_targets(&q2);
    assert!(in_targets.len() <= 5);
    assert!(
        in_targets
            .iter()
            .all(|c| c.country.eq_ignore_ascii_case("IN")
                || c.country.eq_ignore_ascii_case("GLOBAL"))
    );
}

#[test]
fn catalog_format_parse_aliases_and_roundtrip() {
    assert_eq!(CatalogFormat::parse("json"), Some(CatalogFormat::JsonApi));
    assert_eq!(CatalogFormat::parse("gql"), Some(CatalogFormat::GraphQl));
    assert_eq!(CatalogFormat::parse("xml"), Some(CatalogFormat::XmlFeed));
    assert_eq!(CatalogFormat::parse("atom"), Some(CatalogFormat::RssFeed));
    assert_eq!(
        CatalogFormat::parse("sitemap"),
        Some(CatalogFormat::Sitemap)
    );
    assert_eq!(CatalogFormat::parse("json-ld"), Some(CatalogFormat::JsonLd));
    assert_eq!(
        CatalogFormat::parse("__next_data__"),
        Some(CatalogFormat::NextData)
    );
    assert_eq!(
        CatalogFormat::parse("html"),
        Some(CatalogFormat::StaticHtml)
    );
    assert_eq!(CatalogFormat::parse("nope"), None);
    assert_eq!(CatalogFormat::JsonApi.as_str(), "JsonApi");
}

#[test]
fn catalog_expand_endpoint_template_encodes_and_sanitizes() {
    let q = CatalogQuery {
        query: Some("rust dev".to_string()),
        company_slug: Some("ac/me!_1".to_string()),
        location: Some("New York".to_string()),
        limit: Some(15),
    };
    let expanded = expand_endpoint_template(
        "https://api.example/{company_slug}?q={query}&loc={location}&limit={limit}",
        &q,
    );
    assert_eq!(
        expanded,
        "https://api.example/acme_1?q=rust%20dev&loc=New%20York&limit=15"
    );
}

#[test]
fn catalog_counts_breakdown_filter_and_lookup() {
    let sources = all_sources();
    assert_eq!(sources.len(), total_count());
    assert_eq!(all_skipped().len(), skipped_count());
    assert!(total_count() > 300);

    let first = sources[0];
    assert_eq!(find_source(&first.0.to_ascii_uppercase()), Some(first));
    assert!(find_source("__no_such_source__").is_none());

    let breakdown = format_breakdown(&sources);
    let sum: usize = breakdown.values().sum();
    assert_eq!(sum, sources.len());

    let json_sources = filter_sources_by_format(&sources, "JsonApi");
    assert!(!json_sources.is_empty());
    assert!(
        json_sources
            .iter()
            .all(|s| s.1.eq_ignore_ascii_case("JsonApi"))
    );
}

#[test]
fn catalog_deduplicate_jobs_preserves_first_occurrence() {
    let a = mk_job(
        "Acme",
        "Rust Dev",
        "https://example.com/1?utm_source=x",
        JobTier::Feed,
        "US",
        true,
    );
    let b = mk_job(
        "Acme",
        "Rust Dev",
        "https://other.com/2",
        JobTier::Ats,
        "US",
        true,
    );
    let c = mk_job(
        "Beta",
        "Go Dev",
        "https://example.com/1",
        JobTier::Feed,
        "US",
        true,
    );
    let d = mk_job(
        "Gamma",
        "Py Dev",
        "https://gamma.com/3",
        JobTier::Feed,
        "US",
        true,
    );
    let out = deduplicate_jobs(vec![a, b, c, d]);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].company, "Acme");
    assert_eq!(out[1].company, "Gamma");
}

// ============================================================================
// 9. facets (work_mode, seniority, category, employment_type, skills, analytics)
// ============================================================================

#[test]
fn facets_classify_work_mode_variants() {
    use bs_jobs::facets::classify_work_mode;
    assert_eq!(
        classify_work_mode("Engineer", "Remote", "", true).as_deref(),
        Some("remote")
    );
    assert_eq!(
        classify_work_mode("Engineer", "Austin (Hybrid)", "", false).as_deref(),
        Some("hybrid")
    );
    assert_eq!(
        classify_work_mode("Engineer", "New York, NY", "On-site", false).as_deref(),
        Some("onsite")
    );
}

#[test]
fn facets_classify_seniority_levels() {
    use bs_jobs::facets::classify_seniority;
    assert_eq!(
        classify_seniority("Software Engineering Intern", "").as_deref(),
        Some("intern")
    );
    assert_eq!(
        classify_seniority("Junior Backend Developer", "").as_deref(),
        Some("junior")
    );
    assert_eq!(
        classify_seniority("Senior Rust Engineer", "").as_deref(),
        Some("senior")
    );
    assert_eq!(
        classify_seniority("Staff Systems Engineer", "").as_deref(),
        Some("staff")
    );
    assert_eq!(
        classify_seniority("Principal Architect", "").as_deref(),
        Some("principal")
    );
    assert_eq!(
        classify_seniority("Director of Engineering", "").as_deref(),
        Some("director")
    );
    assert_eq!(
        classify_seniority("Tech Lead - Platform", "").as_deref(),
        Some("lead")
    );
}

#[test]
fn facets_classify_category_domains() {
    use bs_jobs::facets::classify_category;
    assert_eq!(
        classify_category("Backend Engineer", "").as_deref(),
        Some("backend")
    );
    assert_eq!(
        classify_category("Frontend Engineer", "").as_deref(),
        Some("frontend")
    );
    assert_eq!(
        classify_category("Full Stack Developer", "").as_deref(),
        Some("fullstack")
    );
    assert_eq!(
        classify_category("Machine Learning Engineer", "").as_deref(),
        Some("ml")
    );
    assert_eq!(
        classify_category("DevOps Engineer", "").as_deref(),
        Some("devops")
    );
    assert_eq!(
        classify_category("iOS Mobile Engineer", "").as_deref(),
        Some("mobile")
    );
    assert_eq!(
        classify_category("Security Engineer", "").as_deref(),
        Some("security")
    );
    assert_eq!(
        classify_category("Data Engineer", "").as_deref(),
        Some("data")
    );
    assert_eq!(
        classify_category("Product Designer", "").as_deref(),
        Some("design")
    );
    assert_eq!(
        classify_category("Product Manager", "").as_deref(),
        Some("product")
    );
}

#[test]
fn facets_classify_employment_type_variants() {
    use bs_jobs::facets::classify_employment_type;
    assert_eq!(
        classify_employment_type("Engineer", "Full-time position").as_deref(),
        Some("full_time")
    );
    assert_eq!(
        classify_employment_type("Tutor", "Part-time role").as_deref(),
        Some("part_time")
    );
    assert_eq!(
        classify_employment_type("Contractor", "6-month contract").as_deref(),
        Some("contract")
    );
    assert_eq!(
        classify_employment_type("Summer Internship", "").as_deref(),
        Some("internship")
    );
}

#[test]
fn facets_extract_skills_normalizes_aliases() {
    use bs_jobs::facets::extract_skills;
    let skills = extract_skills("Senior Golang Engineer", "Rust, PostgreSQL, TypeScript, C#");
    assert!(skills.contains(&"go".to_string()));
    assert!(skills.contains(&"rust".to_string()));
    assert!(skills.contains(&"postgres".to_string()));
    assert!(skills.contains(&"typescript".to_string()));
    assert!(skills.contains(&"csharp".to_string()));
}

#[test]
fn facets_enrich_job_facets_populates_empty_fields() {
    use bs_jobs::facets::enrich_job_facets;
    let mut job = mk_job(
        "Acme",
        "Senior Backend Engineer",
        "https://acme/1",
        JobTier::Ats,
        "US",
        true,
    );
    job.snippet = Some("Full-time Rust and Postgres".to_string());
    enrich_job_facets(&mut job);
    assert_eq!(job.work_mode.as_deref(), Some("remote"));
    assert_eq!(job.seniority.as_deref(), Some("senior"));
    assert_eq!(job.category.as_deref(), Some("backend"));
    assert_eq!(job.employment_type.as_deref(), Some("full_time"));
    assert!(job.skills.contains(&"rust".to_string()));
}

#[test]
fn facets_analyze_jobs_aggregates_counts_and_salary_stats() {
    use bs_jobs::facets::{analyze_jobs, enrich_job_facets};
    let mut j1 = mk_job(
        "A",
        "Senior Rust Engineer",
        "https://a/1",
        JobTier::Ats,
        "US",
        true,
    );
    j1.salary_min = Some(100_000);
    j1.salary_max = Some(140_000);
    enrich_job_facets(&mut j1);
    let mut j2 = mk_job(
        "B",
        "Staff Rust Engineer",
        "https://b/2",
        JobTier::Ats,
        "US",
        false,
    );
    j2.salary_min = Some(160_000);
    j2.salary_max = Some(200_000);
    enrich_job_facets(&mut j2);

    let report = analyze_jobs(&[j1, j2]);
    assert_eq!(report.total_jobs, 2);
    assert_eq!(
        report.top_skills.first().map(|(s, c)| (s.as_str(), *c)),
        Some(("rust", 2))
    );
    let stats = report.salary_stats.expect("salary stats");
    assert_eq!(stats.count, 2);
    assert_eq!(stats.min, 100_000);
    assert_eq!(stats.max, 200_000);
    assert_eq!(stats.mean, 150_000);
}

#[test]
fn facets_analyze_jobs_empty_slice() {
    use bs_jobs::facets::analyze_jobs;
    let report = analyze_jobs(&[]);
    assert_eq!(report.total_jobs, 0);
    assert!(report.salary_stats.is_none());
    assert!(report.top_skills.is_empty());
}

// ============================================================================
// 10. csv_export
// ============================================================================

#[test]
fn csv_export_escape_quotes_commas_newlines_and_quotes() {
    use bs_jobs::csv_export::escape_csv_field;
    assert_eq!(escape_csv_field("plain"), "plain");
    assert_eq!(escape_csv_field("a,b"), "\"a,b\"");
    assert_eq!(escape_csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
    assert_eq!(escape_csv_field("line1\nline2"), "\"line1\nline2\"");
}

#[test]
fn csv_export_jobs_to_csv_emits_header_and_dedups() {
    use bs_jobs::csv_export::{CSV_HEADERS, jobs_to_csv, normalize_for_export};
    let a = mk_job(
        "Acme",
        "Rust Dev",
        "https://acme/1?utm_source=x",
        JobTier::Ats,
        "US",
        true,
    );
    let b = mk_job(
        "Acme",
        "Rust Dev",
        "https://acme/1",
        JobTier::Feed,
        "US",
        true,
    );
    let rows = normalize_for_export(&[a.clone(), b.clone()]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].apply_url, "https://acme/1");
    let csv = jobs_to_csv(&[a, b]);
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some(CSV_HEADERS.join(",").as_str()));
    assert!(lines.next().is_some());
    assert!(lines.next().is_none());
}

// ============================================================================
// 11. match_score & intel
// ============================================================================

#[test]
fn match_score_resume_jd_calculates_overlap_and_compact_json() {
    use bs_jobs::match_score::score_resume_jd;
    let report = score_resume_jd(
        "Rust, Postgres, Kubernetes",
        "Seeking Rust, Postgres, Python, Docker",
    );
    assert_eq!(report.total_jd_skills, 4);
    assert_eq!(report.score, 50);
    assert!(report.matched_skills.contains(&"rust".to_string()));
    assert!(report.missing_skills.contains(&"python".to_string()));
    assert!(
        report
            .extra_resume_skills
            .contains(&"kubernetes".to_string())
    );
    let json = report.to_compact_json();
    assert!(!json.contains('\n'));
    assert!(json.contains("\"score\":50"));
}

#[test]
fn match_score_resume_for_job_handles_no_jd_skills() {
    use bs_jobs::match_score::score_resume_for_job;
    let job = mk_job(
        "Acme",
        "Office Manager",
        "https://acme/1",
        JobTier::Ats,
        "US",
        false,
    );
    let report = score_resume_for_job("Rust, Go", &job);
    assert_eq!(report.score, 0);
    assert_eq!(report.total_jd_skills, 0);
}

#[test]
fn intel_score_cv_match_returns_bounded_bm25_score() {
    use bs_jobs::intel::score_cv_match;
    let res = score_cv_match(
        "Experienced Rust distributed systems engineer using Postgres and Tokio",
        "Staff Rust Engineer",
        "Build distributed systems in Rust with Postgres",
    );
    assert!(res.score > 0 && res.score <= 100);
    assert!(res.matched_terms.contains(&"rust".to_string()));
    let empty = score_cv_match("", "Rust", "Rust");
    assert_eq!(empty.score, 0);
}

#[test]
fn intel_classify_authenticity_detects_fake_remote_stale_and_repost() {
    use bs_jobs::intel::{AuthenticityFlag, classify_job_authenticity, repost_key};
    use std::collections::HashSet;

    let mut job = mk_job(
        "Acme",
        "Remote Rust Dev",
        "https://acme/1",
        JobTier::Ats,
        "US",
        true,
    );
    job.snippet = Some("Must be in-office 3 days per week in Austin.".to_string());
    job.posted = Some("2020-01-01".to_string());
    let mut seen = HashSet::new();
    seen.insert(repost_key(&job));

    let auth = classify_job_authenticity(&job, 1_770_000_000, &seen);
    assert!(auth.is_suspicious);
    assert_eq!(auth.risk_score, 100);
    assert!(auth.flags.contains(&AuthenticityFlag::FakeRemote));
    assert!(auth.flags.contains(&AuthenticityFlag::StalePosting));
    assert!(auth.flags.contains(&AuthenticityFlag::DuplicateRepost));
}

#[test]
fn intel_classify_authenticity_respects_negated_hybrid() {
    use bs_jobs::intel::classify_job_authenticity;
    use std::collections::HashSet;

    let mut job = mk_job(
        "Acme",
        "Remote Rust Dev",
        "https://acme/1",
        JobTier::Ats,
        "US",
        true,
    );
    job.snippet = Some("This role is not hybrid and not onsite.".to_string());
    job.posted = Some("1769999000".to_string());
    let auth = classify_job_authenticity(&job, 1_770_000_000, &HashSet::new());
    assert!(!auth.is_suspicious);
    assert_eq!(auth.risk_score, 0);
}

#[test]
fn intel_diff_job_snapshots_partitions_ids() {
    use bs_jobs::intel::diff_job_snapshots;
    let prev = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let curr = vec!["b".to_string(), "c".to_string(), "d".to_string()];
    let diff = diff_job_snapshots(&prev, &curr);
    assert_eq!(diff.new_ids, vec!["d".to_string()]);
    assert_eq!(diff.removed_ids, vec!["a".to_string()]);
    assert_eq!(diff.unchanged_ids, vec!["b".to_string(), "c".to_string()]);
}

// ============================================================================
// 12. simplify, dorks, and feeds::regional
// ============================================================================

#[test]
fn simplify_parses_active_visible_listings_and_skips_inactive() {
    use bs_jobs::simplify::parse_simplify_feed;
    let json = r#"[
        {"company_name":"Stripe","title":"SWE Intern","url":"https://stripe.com/j/1?utm_source=s","locations":["Remote"],"terms":["Summer 2026"],"active":true,"is_visible":true,"date_posted":1700000000},
        {"company_name":"Old","title":"Closed","url":"https://old/1","active":false},
        {"company_name":"Hidden","title":"Hidden","url":"https://hid/1","is_visible":false},
        {"company_name":"","title":"Bad","url":"https://bad/1"}
    ]"#;
    let jobs = parse_simplify_feed(json, "simplify").unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].company, "Stripe");
    assert_eq!(jobs[0].apply_url, "https://stripe.com/j/1");
    assert!(jobs[0].remote);
}

#[test]
fn simplify_invalid_json_errors() {
    use bs_jobs::simplify::parse_simplify_feed;
    assert!(parse_simplify_feed("{bad", "simplify").is_err());
}

#[test]
fn dorks_plan_dorks_builds_site_queries_with_remote_and_location() {
    use bs_jobs::dorks::plan_dorks;
    let mut q = JobQuery::new("rust");
    q.remote_only = true;
    q.location = Some("Berlin".to_string());
    q.max_dork_queries = 3;
    let plans = plan_dorks(&q);
    assert!(!plans.is_empty() && plans.len() <= 3);
    assert!(plans[0].search_query.starts_with("site:"));
    assert!(plans[0].search_query.contains("rust remote Berlin"));
}

#[test]
fn dorks_hit_to_job_record_extracts_salary_and_remote() {
    use bs_core::traits::SearchHit;
    use bs_jobs::dorks::hit_to_job_record;
    use bs_jobs::types::JobBoardEntry;
    let board = JobBoardEntry {
        name: "Example Board".to_string(),
        domain: "example.jobs".to_string(),
        country: "US".to_string(),
        region: "na".to_string(),
        dual_listed: false,
    };
    let hit = SearchHit {
        title: "Staff Rust Engineer at Acme - Example Board".to_string(),
        url: "https://example.jobs/1?utm_source=x".to_string(),
        snippet: "Remote US. $180k - $210k".to_string(),
        engine: "mock".to_string(),
        score: 1.0,
    };
    let rec = hit_to_job_record(hit, &board);
    assert_eq!(rec.tier, JobTier::Dork);
    assert!(rec.remote);
    assert_eq!(rec.salary_min, Some(180_000));
}

#[test]
fn regional_feeds_urls_and_filtering() {
    use bs_jobs::feeds::regional::{
        build_arbeitsagentur_search_url, build_jobtech_search_url, filter_regional_feeds,
        regional_feeds,
    };
    assert!(!regional_feeds().is_empty());
    let aa = build_arbeitsagentur_search_url("rust dev", 10);
    assert!(aa.contains("rest.arbeitsagentur.de"));
    assert!(aa.contains("size=10"));
    let jt = build_jobtech_search_url("rust dev", 20);
    assert!(jt.contains("jobsearch.api.jobtechdev.se"));
    assert!(jt.contains("limit=20"));
    let eu = filter_regional_feeds(None, Some("europe"));
    assert!(!eu.is_empty());
    let de = filter_regional_feeds(Some("DE"), None);
    assert!(de.iter().any(|f| f.id == "arbeitsagentur"));
}

#[test]
fn regional_parse_remoteintech_companies_works() {
    use bs_jobs::feeds::regional::parse_remoteintech_companies;
    let json = r#"[
        {"name":"Acme Remote","website":"https://acme.example","region":"Worldwide"}
    ]"#;
    let companies = parse_remoteintech_companies(json);
    assert_eq!(companies.len(), 1);
    assert_eq!(companies[0].name, "Acme Remote");
}

// ============================================================================
// 13. jsonld extraction
// ============================================================================

#[test]
fn jsonld_extracts_single_job_posting() {
    use bs_jobs::jsonld::extract_jsonld_jobs;
    let html = r#"<html><head><script type="application/ld+json">
    {"@context":"https://schema.org","@type":"JobPosting","title":"Rust Engineer","hiringOrganization":{"name":"Acme"},"jobLocation":{"address":{"addressLocality":"Austin","addressCountry":"US"}},"url":"https://acme.example/j/1","datePosted":"2026-01-10"}
    </script></head></html>"#;
    let jobs = extract_jsonld_jobs(html, "https://acme.example", "test");
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].title, "Rust Engineer");
    assert_eq!(jobs[0].company, "Acme");
    assert_eq!(jobs[0].country, "US");
}

#[test]
fn jsonld_extracts_graph_array_job_postings() {
    use bs_jobs::jsonld::extract_jsonld_jobs;
    let html = r#"<script type="application/ld+json">
    {"@graph":[
        {"@type":"Organization","name":"Acme"},
        {"@type":"JobPosting","title":"Go Dev","hiringOrganization":{"name":"Acme"},"url":"https://acme.example/go"},
        {"@type":"JobPosting","title":"Py Dev","hiringOrganization":{"name":"Acme"},"url":"https://acme.example/py"}
    ]}</script>"#;
    let jobs = extract_jsonld_jobs(html, "https://acme.example", "test");
    assert_eq!(jobs.len(), 2);
}

#[test]
fn jsonld_detects_telecommute_job_location_type() {
    use bs_jobs::jsonld::extract_jsonld_jobs;
    let html = r#"<script type="application/ld+json">
    {"@type":"JobPosting","title":"Backend Dev","hiringOrganization":{"name":"Rem"},"jobLocationType":"TELECOMMUTE","url":"https://rem.example/1"}
    </script>"#;
    let jobs = extract_jsonld_jobs(html, "https://rem.example", "test");
    assert_eq!(jobs.len(), 1);
    assert!(jobs[0].remote);
}

#[test]
fn jsonld_ignores_malformed_or_non_job_scripts() {
    use bs_jobs::jsonld::extract_jsonld_jobs;
    let html = r#"<script type="application/ld+json">{bad json</script>
        <script type="application/ld+json">{"@type":"FAQPage"}</script>"#;
    assert!(extract_jsonld_jobs(html, "https://example.com", "t").is_empty());
}

// ============================================================================
// 14. Additional normalize, registry, boards_loader, rank & ATS edge cases
// ============================================================================

#[test]
fn normalize_salary_sgd_chf_and_jpy_currencies() {
    assert_eq!(parse_salary("SGD 120k - 150k").unwrap().currency, "SGD");
    assert_eq!(
        parse_salary("CHF 130,000 - 160,000").unwrap().currency,
        "CHF"
    );
    assert_eq!(parse_salary("JPY 800k - 950k").unwrap().currency, "JPY");
}

#[test]
fn normalize_salary_lpa_decimal_and_lakhs_phrase() {
    let s = parse_salary("18.5 to 24.5 lakhs per annum").unwrap();
    assert_eq!(s.min, Some(1_850_000));
    assert_eq!(s.max, Some(2_450_000));
    assert_eq!(s.currency, "INR");
}

#[test]
fn normalize_salary_comma_decimal_k_range() {
    let s = parse_salary("€65,5k - €85,5k").unwrap();
    assert_eq!(s.min, Some(65_500));
    assert_eq!(s.max, Some(85_500));
    assert_eq!(s.currency, "EUR");
}

#[test]
fn normalize_salary_hourly_eur_range() {
    let s = parse_salary("€40 - €60/hour").unwrap();
    assert_eq!(s.min, Some(83_200));
    assert_eq!(s.max, Some(124_800));
    assert_eq!(s.currency, "EUR");
}

#[test]
fn normalize_salary_single_full_below_20k_ignored() {
    assert!(parse_salary("USD 19,999").is_none());
    assert_eq!(parse_salary("USD 20,000").unwrap().min, Some(20_000));
}

#[test]
fn normalize_detect_remote_work_from_home_phrase() {
    assert!(detect_remote(
        "US",
        "Support",
        Some("Work from home flexibility")
    ));
}

#[test]
fn normalize_detect_remote_onsite_only_overrides_remote_keyword() {
    assert!(!detect_remote(
        "Remote",
        "Engineer",
        Some("Role is onsite only")
    ));
}

#[test]
fn normalize_infer_country_india_cities() {
    for city in [
        "Mumbai",
        "Pune",
        "Chennai",
        "Gurgaon",
        "Noida",
        "Delhi",
        "Bangalore",
    ] {
        assert_eq!(infer_country(city, "US"), "IN", "city={city}");
    }
}

#[test]
fn normalize_infer_country_uk_cities() {
    assert_eq!(infer_country("Manchester", "US"), "UK");
    assert_eq!(infer_country("Edinburgh", "US"), "UK");
    assert_eq!(infer_country("Bristol, UK", "US"), "UK");
}

#[test]
fn normalize_infer_country_germany_cities() {
    assert_eq!(infer_country("Munich", "US"), "DE");
    assert_eq!(infer_country("Hamburg", "US"), "DE");
    assert_eq!(infer_country("Frankfurt, Germany", "US"), "DE");
}

#[test]
fn normalize_infer_country_canada_cities() {
    assert_eq!(infer_country("Vancouver", "US"), "CA");
    assert_eq!(infer_country("Montreal", "US"), "CA");
}

#[test]
fn normalize_infer_country_australia_cities() {
    assert_eq!(infer_country("Melbourne", "US"), "AU");
    assert_eq!(infer_country("Brisbane, Australia", "US"), "AU");
}

#[test]
fn normalize_infer_country_us_cities_and_uae() {
    assert_eq!(infer_country("San Francisco", "DE"), "US");
    assert_eq!(infer_country("New York", "DE"), "US");
    assert_eq!(infer_country("Austin", "DE"), "US");
    assert_eq!(infer_country("Portland, US", "DE"), "US");
    assert_eq!(infer_country("Dubai", "DE"), "AE");
    assert_eq!(infer_country("Abu Dhabi, UAE", "DE"), "AE");
}

#[test]
fn normalize_canonicalize_url_strips_all_tracking_keys() {
    let raw = "https://acme.io/jobs/9?source=a&lever-source=b&trk=c&trackingId=d&gclid=e&keep=1";
    assert_eq!(canonicalize_url(raw), "https://acme.io/jobs/9?keep=1");
}

#[test]
fn normalize_canonicalize_url_removes_trailing_slashes_only_after_scheme() {
    assert_eq!(
        canonicalize_url("https://acme.io/jobs/9///"),
        "https://acme.io/jobs/9"
    );
}

#[test]
fn normalize_dedup_key_empty_inputs() {
    assert_eq!(dedup_key("", ""), "|");
    assert_eq!(dedup_key("Acme", ""), "acme|");
}

#[test]
fn normalize_decode_html_entities_passthrough_when_no_ampersand() {
    assert_eq!(decode_html_entities("plain text"), "plain text");
}

#[test]
fn normalize_decode_html_entities_numeric_and_hex() {
    assert_eq!(decode_html_entities("&#65;&#x42;&#x2026;"), "AB…");
}

#[test]
fn normalize_strip_html_snippet_truncates_with_ellipsis() {
    let long = format!("<p>{}</p>", "word ".repeat(30));
    let out = strip_html_snippet(&long, 20).unwrap();
    assert!(out.chars().count() <= 20);
}

#[test]
fn normalize_job_description_recognizes_responsibilities_and_nice_to_have() {
    let raw = "<h3>About Us</h3><p>Fast startup.</p><h3>Responsibilities</h3><p>Ship code.</p><h3>Nice to have</h3><p>WASM</p>";
    let norm = normalize_job_description(raw, 500);
    assert!(norm.sections.iter().any(|(k, _)| k == "about"));
    assert!(norm.sections.iter().any(|(k, _)| k == "responsibilities"));
    assert!(norm.sections.iter().any(|(k, _)| k == "nice_to_have"));
    assert!(!norm.truncated);
}

#[test]
fn registry_detect_from_url_eu_lever_and_job_boards_greenhouse() {
    assert_eq!(
        detect_from_url("https://jobs.eu.lever.co/euroco").map(|c| (c.ats, c.slug)),
        Some((AtsPlatform::Lever, "euroco".to_string()))
    );
    assert_eq!(
        detect_from_url("https://job-boards.greenhouse.io/newco").map(|c| (c.ats, c.slug)),
        Some((AtsPlatform::Greenhouse, "newco".to_string()))
    );
}

#[test]
fn registry_detect_from_url_rejects_missing_slug() {
    assert!(detect_from_url("https://boards.greenhouse.io/").is_none());
    assert!(detect_from_url("https://jobs.lever.co").is_none());
    assert!(detect_from_url("not-a-url").is_none());
}

#[test]
fn registry_filter_job_boards_region_and_country_prioritizes_local() {
    let boards = filter_job_boards(Some("IN"), Some("apac"));
    assert!(!boards.is_empty());
    if boards.iter().any(|b| b.country.eq_ignore_ascii_case("IN")) {
        assert!(boards[0].country.eq_ignore_ascii_case("IN"));
    }
}

#[test]
fn registry_parse_ats_companies_valid_and_invalid() {
    use bs_jobs::registry::parse_ats_companies;
    let valid = r#"[{"name":"Test","slug":"test","ats":"greenhouse","board_url":"https://boards.greenhouse.io/test","country":"US"}]"#;
    let parsed = parse_ats_companies(valid).unwrap();
    assert_eq!(parsed.len(), 1);
    assert!(parse_ats_companies("{bad").is_err());
}

#[test]
fn boards_loader_csv_skips_short_rows_and_empty_ats() {
    let csv = "ats,slug,company_name,open_jobs,board_url\n\
        only,two\n\
        ,slug,Co,1,https://example.com\n\
        greenhouse,,Co,1,https://example.com\n\
        ashby,ok,OkCo,notanumber,https://jobs.ashbyhq.com/ok\n";
    let rows = parse_boards_csv(csv).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].slug, "ok");
    assert_eq!(rows[0].open_jobs, 0);
}

#[test]
fn boards_loader_json_fills_default_urls_for_all_known_ats() {
    let json = r#"[
        {"ats":"greenhouse","slug":"g"},
        {"ats":"lever","slug":"l"},
        {"ats":"workable","slug":"w"},
        {"ats":"smartrecruiters","slug":"s"},
        {"ats":"recruitee","slug":"r"},
        {"ats":"bamboohr","slug":"b"},
        {"ats":"join","slug":"j"},
        {"ats":"personio","slug":"p"},
        {"ats":"teamtailor","slug":"t"},
        {"ats":"breezy","slug":"z"}
    ]"#;
    let rows = parse_crawler_boards_json(json).unwrap();
    assert_eq!(rows.len(), 10);
    assert!(rows.iter().all(|r| r.board_url.starts_with("https://")));
}

#[test]
fn boards_loader_prune_gone_supports_array_of_objects() {
    let entries = parse_crawler_boards_json(
        r#"[{"ats":"lever","slug":"goneco"},{"ats":"lever","slug":"stayco"}]"#,
    )
    .unwrap();
    let gone = r#"[{"ats":"lever","slug":"goneco"}]"#;
    let kept = prune_gone_boards(entries, gone);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].slug, "stayco");
}

#[test]
fn ats_select_targets_max_ats_boards_clamps_minimum_one() {
    let mut q = JobQuery::new("rust");
    q.max_ats_boards = 0;
    let targets = select_targets(&q);
    assert_eq!(targets.len(), 1);
}

#[test]
fn ats_select_targets_unknown_country_returns_only_global_boards() {
    let mut q = JobQuery::new("rust");
    q.country = Some("ZZ".to_string());
    q.max_ats_boards = 5;
    let targets = select_targets(&q);
    assert!(
        targets
            .iter()
            .all(|c| c.country.eq_ignore_ascii_case("GLOBAL"))
    );
}

#[test]
fn ats_workday_malformed_slug_uses_default_shard_and_site() {
    let co = mk_company(AtsPlatform::Workday, "onlytenant", "Only", "US");
    let req = build_ats_request(&co, "go");
    assert!(
        req.url
            .contains("onlytenant.wd5.myworkdayjobs.com/wday/cxs/onlytenant/External/jobs")
    );
}

#[test]
fn ats_greenhouse_uses_first_published_when_updated_at_missing() {
    let co = mk_company(AtsPlatform::Greenhouse, "gh", "GH", "US");
    let body = r#"{"jobs":[{"title":"Dev","absolute_url":"https://gh/1","first_published":"2026-01-03"}]}"#;
    let jobs = parse_greenhouse(&co, body).unwrap();
    assert_eq!(jobs[0].posted.as_deref(), Some("2026-01-03"));
}

#[test]
fn ats_lever_skips_missing_url_and_title() {
    let co = mk_company(AtsPlatform::Lever, "lev", "Lev", "US");
    let body = r#"[{"text":"NoUrl"},{"hostedUrl":"https://lev/1"}]"#;
    assert!(parse_lever(&co, body).unwrap().is_empty());
}

#[test]
fn ats_recruitee_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Recruitee, "rec", "Rec", "US");
    assert!(parse_recruitee(&co, "nope").is_err());
}

#[test]
fn ats_breezy_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Breezy, "brz", "Brz", "US");
    assert!(parse_breezy(&co, "{").is_err());
}

#[test]
fn ats_teamtailor_rss_rejects_doctype() {
    let co = mk_company(AtsPlatform::Teamtailor, "tt", "TT", "US");
    let xml = r#"<!DOCTYPE rss [<!ENTITY a "b">]><rss><channel/></rss>"#;
    assert!(parse_teamtailor_rss(&co, xml).is_err());
}

#[test]
fn ats_smartrecruiters_invalid_json_errors() {
    let co = mk_company(AtsPlatform::SmartRecruiters, "sr", "SR", "US");
    assert!(parse_smartrecruiters(&co, "invalid").is_err());
}

#[test]
fn ats_ashby_skips_entries_without_job_url() {
    let co = mk_company(AtsPlatform::Ashby, "ash", "Ash", "US");
    let body = r#"{"jobs":[{"title":"Missing URL"}]}"#;
    assert!(parse_ashby(&co, body).unwrap().is_empty());
}

#[test]
fn ats_workday_missing_job_postings_returns_empty() {
    let co = mk_company(AtsPlatform::Workday, "t/wd5/Ext", "T", "US");
    assert!(parse_workday(&co, r#"{"total":0}"#).unwrap().is_empty());
}

#[test]
fn ats_workable_missing_jobs_returns_empty() {
    let co = mk_company(AtsPlatform::Workable, "wk", "WK", "US");
    assert!(parse_workable(&co, r#"{}"#).unwrap().is_empty());
}

#[test]
fn ats_breezy_non_array_returns_empty() {
    let co = mk_company(AtsPlatform::Breezy, "brz", "Brz", "US");
    assert!(parse_breezy(&co, r#"{}"#).unwrap().is_empty());
}

#[test]
fn ats_recruitee_missing_offers_returns_empty() {
    let co = mk_company(AtsPlatform::Recruitee, "rec", "Rec", "US");
    assert!(parse_recruitee(&co, r#"{}"#).unwrap().is_empty());
}

#[test]
fn tier1_ext_workable_xml_rejects_doctype() {
    let co = mk_company(AtsPlatform::Workable, "wk", "WK", "US");
    let xml = r#"<!DOCTYPE jobs [<!ENTITY x "y">]><jobs/>"#;
    assert!(parse_workable_xml(&co, xml).is_err());
}

#[test]
fn tier1_ext_bamboohr_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Greenhouse, "bhr", "BHR", "US");
    assert!(parse_bamboohr_careers(&co, "bad").is_err());
}

#[test]
fn tier1_ext_pinpoint_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Greenhouse, "pin", "PIN", "US");
    assert!(parse_pinpoint_jobs(&co, "bad").is_err());
}

#[test]
fn wave_b2_rippling_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Greenhouse, "rip", "Rip", "US");
    assert!(parse_rippling(&co, "bad").is_err());
}

#[test]
fn wave_b2_gem_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Greenhouse, "gem", "Gem", "US");
    assert!(parse_gem(&co, "bad").is_err());
}

#[test]
fn wave_b2_comeet_invalid_json_errors() {
    let co = mk_company(AtsPlatform::Greenhouse, "cmt", "Cmt", "US");
    assert!(parse_comeet(&co, "bad").is_err());
}

#[test]
fn rank_passes_filters_global_query_accepts_any_country() {
    let mut q = JobQuery::new("rust");
    q.country = Some("GLOBAL".to_string());
    let jp = mk_job("A", "Rust", "https://a/1", JobTier::Ats, "JP", false);
    assert!(passes_filters(&jp, &q));
}

#[test]
fn rank_dedup_and_rank_merges_snippet_and_location_from_duplicate() {
    let q = JobQuery::new("rust");
    let first = JobRecord {
        location: String::new(),
        snippet: None,
        ..mk_job(
            "Acme",
            "Rust Dev",
            "https://a/1",
            JobTier::Ats,
            "GLOBAL",
            false,
        )
    };
    let mut second = mk_job("Acme", "Rust Dev", "https://a/2", JobTier::Feed, "CA", true);
    second.location = "Toronto".to_string();
    second.snippet = Some("Great role".to_string());

    let out = dedup_and_rank(vec![vec![first], vec![second]], &q);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].location, "Toronto");
    assert_eq!(out[0].snippet.as_deref(), Some("Great role"));
    assert_eq!(out[0].country, "CA");
}

#[test]
fn rank_sort_jobs_relevance_puts_higher_score_first() {
    let mut low = mk_job("A", "Low", "https://a/1", JobTier::Feed, "US", false);
    low.score = 1.0;
    let mut high = mk_job("B", "High", "https://b/2", JobTier::Ats, "US", true);
    high.score = 9.0;
    let mut list = vec![low, high];
    sort_jobs(&mut list, JobSort::Relevance);
    assert_eq!(list[0].title, "High");
}

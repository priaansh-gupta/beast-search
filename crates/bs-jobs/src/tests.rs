#![forbid(unsafe_code)]
//! Unit and fixture-based parser tests for `bs-jobs`.

use std::sync::Arc;

use bs_core::traits::SearchHit;

use crate::JobService;
use crate::ats::{build_ats_request, parse_ats_response};
use crate::dorks::{fetch_dork_jobs, hit_to_job_record, plan_dorks, url_matches_board_domain};
use crate::feeds::{json_feeds, linkedin_guest, xml_hn_feeds};
use crate::normalize::{canonicalize_url, dedup_key, detect_remote, infer_country, parse_salary};
use crate::rank::dedup_and_rank;
use crate::registry::{
    ats_companies, detect_ats_target, detect_from_url, filter_job_boards, job_boards,
};
use crate::test_support::{MockFetcher, MockSearchProvider};
use crate::types::{AtsCompany, AtsPlatform, JobQuery, JobRecord, JobSort, JobTier, TierMask};

fn sample_company(ats: AtsPlatform, slug: &str, board_url: &str) -> AtsCompany {
    AtsCompany {
        name: "Acme Corp".to_string(),
        slug: slug.to_string(),
        ats,
        board_url: board_url.to_string(),
        country: "US".to_string(),
    }
}

#[test]
fn embedded_registries_meet_scale_targets() {
    assert!(
        ats_companies().len() >= 100,
        "expected >= 100 ATS companies, got {}",
        ats_companies().len()
    );
    assert!(
        job_boards().len() >= 100,
        "expected >= 100 job boards, got {}",
        job_boards().len()
    );
    assert!(filter_job_boards(Some("IN"), None).len() >= 12);
    assert!(filter_job_boards(None, Some("india")).len() >= 12);
    assert!(job_boards().iter().filter(|b| b.region == "global").count() >= 15);
    assert!(job_boards().iter().filter(|b| b.region == "europe").count() >= 25);
    assert!(job_boards().iter().filter(|b| b.region == "apac").count() >= 20);
    assert!(
        job_boards()
            .iter()
            .any(|b| b.dual_listed && b.domain.contains("linkedin.com"))
    );
}

#[test]
fn auto_detect_ats_from_urls_and_names() {
    assert_eq!(
        detect_ats_target("Stripe").map(|c| (c.ats, c.slug)),
        Some((AtsPlatform::Greenhouse, "stripe".to_string()))
    );
    assert_eq!(
        detect_from_url("https://jobs.lever.co/spotify/123").map(|c| (c.ats, c.slug)),
        Some((AtsPlatform::Lever, "spotify".to_string()))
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
        detect_from_url("https://jobs.smartrecruiters.com/BoschGroup").map(|c| c.ats),
        Some(AtsPlatform::SmartRecruiters)
    );
    assert_eq!(
        detect_from_url("https://apply.workable.com/huggingface").map(|c| c.ats),
        Some(AtsPlatform::Workable)
    );
    assert_eq!(
        detect_from_url("https://miro.recruitee.com").map(|c| c.ats),
        Some(AtsPlatform::Recruitee)
    );
    assert_eq!(
        detect_from_url("https://celonis.jobs.personio.de").map(|c| c.ats),
        Some(AtsPlatform::Personio)
    );
    assert_eq!(
        detect_from_url("https://careers.teamtailor.com").map(|c| c.ats),
        Some(AtsPlatform::Teamtailor)
    );
    assert_eq!(
        detect_from_url("https://axon.breezy.hr").map(|c| c.ats),
        Some(AtsPlatform::Breezy)
    );
}

#[test]
fn salary_and_location_normalization() {
    let s1 = parse_salary("Compensation: $160,000 - $210,000 USD").expect("full range");
    assert_eq!(
        (s1.min, s1.max, s1.currency.as_str()),
        (Some(160_000), Some(210_000), "USD")
    );

    let s2 = parse_salary("Pay: €90k - €120k per year").expect("k range");
    assert_eq!(
        (s2.min, s2.max, s2.currency.as_str()),
        (Some(90_000), Some(120_000), "EUR")
    );

    let s3 = parse_salary("CTC: 25 - 40 LPA").expect("lpa range");
    assert_eq!(
        (s3.min, s3.max, s3.currency.as_str()),
        (Some(2_500_000), Some(4_000_000), "INR")
    );

    let s4 = parse_salary("Rate: $80 - $100 / hour").expect("hourly");
    assert_eq!(s4.min, Some(166_400));
    assert_eq!(s4.max, Some(208_000));

    assert!(detect_remote("Remote - US", "Rust Engineer", None));
    assert!(!detect_remote(
        "Berlin, Germany",
        "Rust Engineer",
        Some("onsite only")
    ));
    assert_eq!(infer_country("Bengaluru, India", "GLOBAL"), "IN");
    assert_eq!(infer_country("London, UK", "GLOBAL"), "UK");
    assert_eq!(
        canonicalize_url("https://boards.greenhouse.io/acme/jobs/1?utm_source=x&gh_src=y/"),
        "https://boards.greenhouse.io/acme/jobs/1"
    );
    assert_eq!(
        dedup_key("Acme, Inc.", "Senior Rust Engineer"),
        "acme inc|senior rust engineer"
    );
}

#[test]
fn tier1_greenhouse_lever_ashby_workday_smartrecruiters() {
    let gh = parse_ats_response(
        &sample_company(AtsPlatform::Greenhouse, "acme", "https://boards.greenhouse.io/acme"),
        r#"{"jobs":[{"title":"Senior Rust Engineer","absolute_url":"https://boards.greenhouse.io/acme/jobs/1","location":{"name":"Remote - US"},"updated_at":"2026-12-01T00:00:00Z","content":"<p>$180,000 - $220,000 USD</p>"}]}"#,
    )
    .expect("gh");
    assert_eq!(gh.len(), 1);
    assert!(gh[0].remote);
    assert_eq!(gh[0].salary_min, Some(180_000));

    let lv = parse_ats_response(
        &sample_company(AtsPlatform::Lever, "acme", "https://jobs.lever.co/acme"),
        r#"[{"text":"Backend Engineer","hostedUrl":"https://jobs.lever.co/acme/abc","categories":{"location":"London, UK"},"workplaceType":"remote","salaryRange":{"min":90000,"max":120000,"currency":"GBP"},"createdAt":1700000000000}]"#,
    )
    .expect("lever");
    assert_eq!(lv.len(), 1);
    assert_eq!(lv[0].currency.as_deref(), Some("GBP"));
    assert_eq!(lv[0].country, "UK");

    let ash = parse_ats_response(
        &sample_company(AtsPlatform::Ashby, "acme", "https://jobs.ashbyhq.com/acme"),
        r#"{"jobs":[{"title":"Systems Engineer","jobUrl":"https://jobs.ashbyhq.com/acme/1","location":"San Francisco","isRemote":true,"compensation":{"compensationTierSummary":"$190K - $240K"}}]}"#,
    )
    .expect("ashby");
    assert_eq!(ash.len(), 1);
    assert_eq!(ash[0].salary_max, Some(240_000));

    let wd = parse_ats_response(
        &sample_company(AtsPlatform::Workday, "acme/wd5/Jobs", "https://acme.wd5.myworkdayjobs.com/Jobs"),
        r#"{"jobPostings":[{"title":"Cloud Engineer","externalPath":"/job/123","locationsText":"Austin, US","postedOn":"Posted Today"}]}"#,
    )
    .expect("workday");
    assert_eq!(wd.len(), 1);
    assert_eq!(
        wd[0].apply_url,
        "https://acme.wd5.myworkdayjobs.com/Jobs/job/123"
    );

    let req = build_ats_request(
        &sample_company(
            AtsPlatform::Workday,
            "acme/wd5/Jobs",
            "https://acme.wd5.myworkdayjobs.com/Jobs",
        ),
        "rust",
    );
    assert!(req.url.contains("/wday/cxs/acme/Jobs/jobs"));

    let sr = parse_ats_response(
        &sample_company(AtsPlatform::SmartRecruiters, "Acme", "https://jobs.smartrecruiters.com/Acme"),
        r#"{"content":[{"id":"42","name":"Platform Engineer","location":{"city":"Berlin","country":"de","remote":true},"releasedDate":"2026-12-01"}]}"#,
    )
    .expect("smartrecruiters");
    assert_eq!(sr.len(), 1);
    assert_eq!(sr[0].country, "DE");
}

#[test]
fn tier1_workable_recruitee_breezy_personio_teamtailor() {
    let wk = parse_ats_response(
        &sample_company(AtsPlatform::Workable, "acme", "https://apply.workable.com/acme"),
        r#"{"jobs":[{"title":"API Engineer","shortcode":"ABC","city":"Paris","country":"France","telecommuting":true}]}"#,
    )
    .expect("workable");
    assert_eq!(wk.len(), 1);
    assert!(wk[0].remote);

    let rc = parse_ats_response(
        &sample_company(AtsPlatform::Recruitee, "acme", "https://acme.recruitee.com"),
        r#"{"offers":[{"title":"Staff Rust Dev","careers_url":"https://acme.recruitee.com/o/1","location":"Amsterdam","country_code":"NL","remote":true}]}"#,
    )
    .expect("recruitee");
    assert_eq!(rc.len(), 1);
    assert_eq!(rc[0].country, "NL");

    let bz = parse_ats_response(
        &sample_company(AtsPlatform::Breezy, "acme", "https://acme.breezy.hr"),
        r#"[{"name":"Data Engineer","url":"https://acme.breezy.hr/p/1","location":{"name":"Remote","is_remote":true},"salary":"$140k - $160k"}]"#,
    )
    .expect("breezy");
    assert_eq!(bz.len(), 1);
    assert_eq!(bz[0].salary_min, Some(140_000));

    let ps = parse_ats_response(
        &sample_company(AtsPlatform::Personio, "acme", "https://acme.jobs.personio.de"),
        r#"<workzag-jobs><position><id>7</id><name>Go Engineer</name><office>Munich</office><createdAt>2026-11-10</createdAt><value><![CDATA[€95k - €115k]]></value></position></workzag-jobs>"#,
    )
    .expect("personio");
    assert_eq!(ps.len(), 1);
    assert_eq!(ps[0].currency.as_deref(), Some("EUR"));

    let tt = parse_ats_response(
        &sample_company(AtsPlatform::Teamtailor, "acme", "https://acme.teamtailor.com"),
        r#"<rss><channel><item><title>Security Engineer</title><link>https://acme.teamtailor.com/jobs/9</link><description>Remote role</description></item></channel></rss>"#,
    )
    .expect("teamtailor");
    assert_eq!(tt.len(), 1);
    assert!(tt[0].remote);
}

#[test]
fn tier2_feed_parsers_all_seven_sources() {
    let rok = json_feeds::parse_remoteok(
        r#"[{"legal":"notice"},{"position":"Rust Engineer","company":"Ferris","apply_url":"https://remoteok.com/l/1","salary_min":150000,"salary_max":190000}]"#,
    )
    .expect("remoteok");
    assert_eq!(rok.len(), 1);
    assert_eq!(rok[0].salary_min, Some(150_000));

    let rem = json_feeds::parse_remotive(
        r#"{"jobs":[{"title":"Systems Rust Dev","company_name":"CrabCo","url":"https://remotive.com/j/1","salary":"$140k - $170k","candidate_required_location":"Worldwide"}]}"#,
    )
    .expect("remotive");
    assert_eq!(rem.len(), 1);

    let arb = json_feeds::parse_arbeitnow(
        r#"{"data":[{"title":"Backend Dev","company_name":"BerlinTech","url":"https://arbeitnow.com/j/1","location":"Berlin","remote":true,"created_at":1700000000}]}"#,
    )
    .expect("arbeitnow");
    assert_eq!(arb.len(), 1);

    let job = json_feeds::parse_jobicy(
        r#"{"jobs":[{"jobTitle":"Rust Platform","companyName":"CloudX","url":"https://jobicy.com/j/1","jobGeo":"USA","annualSalaryMin":"160000","annualSalaryMax":"200000","salaryCurrency":"USD"}]}"#,
    )
    .expect("jobicy");
    assert_eq!(job.len(), 1);

    let him = json_feeds::parse_himalayas(
        r#"{"jobs":[{"title":"Distributed Systems","companyName":"Peak","applicationLink":"https://himalayas.app/j/1","locationRestrictions":["Global"],"minSalary":155000,"maxSalary":185000,"currency":"USD"}]}"#,
    )
    .expect("himalayas");
    assert_eq!(him.len(), 1);

    let wwr = xml_hn_feeds::parse_weworkremotely_rss(
        r#"<rss><channel><item><title>Acme: Senior Rust Engineer</title><link>https://weworkremotely.com/remote-jobs/acme-rust</link><region>Anywhere</region></item></channel></rss>"#,
    )
    .expect("wwr");
    assert_eq!(wwr.len(), 1);
    assert_eq!(wwr[0].company, "Acme");

    let hn = xml_hn_feeds::parse_hn_whos_hiring(
        r#"{"hits":[{"objectID":"12345","comment_text":"Oxide | Rust Engineer | Remote | $190k - $220k<p>Building servers.</p>","created_at":"2026-12-01T00:00:00Z"}]}"#,
    )
    .expect("hn");
    assert_eq!(hn.len(), 1);
    assert_eq!(hn[0].company, "Oxide");
    assert_eq!(hn[0].salary_min, Some(190_000));
}

#[test]
fn tier3_dorks_and_dedup_ranking_prefer_ats() {
    let mut q = JobQuery::new("rust engineer");
    q.country = Some("IN".to_string());
    q.max_dork_queries = 4;
    let plans = plan_dorks(&q);
    assert_eq!(plans.len(), 4);
    assert!(plans.iter().any(|p| p.board.country == "IN"));

    let hit = SearchHit {
        title: "Rust Engineer at Acme - Naukri".to_string(),
        url: "https://naukri.com/job/1?utm_source=search".to_string(),
        snippet: "Remote role paying 30 - 45 LPA".to_string(),
        engine: "ddg".to_string(),
        score: 0.9,
    };
    let dork_job = hit_to_job_record(hit, &plans[0].board);
    assert_eq!(dork_job.tier, JobTier::Dork);
    assert_eq!(dork_job.salary_min, Some(3_000_000));

    let ats_job = JobRecord {
        title: "Rust Engineer".to_string(),
        company: "Acme".to_string(),
        location: "Remote".to_string(),
        salary_min: None,
        salary_max: None,
        currency: None,
        remote: true,
        posted: Some("2026-12-10".to_string()),
        apply_url: "https://boards.greenhouse.io/acme/jobs/1".to_string(),
        source: "greenhouse:acme".to_string(),
        country: "GLOBAL".to_string(),
        snippet: None,
        tier: JobTier::Ats,
        score: 0.0,
        work_mode: None,
        seniority: None,
        category: None,
        skills: Vec::new(),
        employment_type: None,
    };

    let mut rq = JobQuery::new("rust engineer");
    rq.sort = JobSort::Relevance;
    let merged = dedup_and_rank(vec![vec![dork_job], vec![ats_job]], &rq);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].tier, JobTier::Ats);
    assert_eq!(merged[0].salary_min, Some(3_000_000));
}

#[tokio::test]
async fn job_service_orchestrates_all_three_tiers() {
    let fetcher = Arc::new(
        MockFetcher::new()
            .with_json(
                "boards-api.greenhouse.io/v1/boards/stripe",
                r#"{"jobs":[{"title":"Senior Rust Engineer","absolute_url":"https://boards.greenhouse.io/stripe/1","location":{"name":"Remote"},"content":"$200,000 - $250,000"}]}"#,
            )
            .with_json(
                "remoteok.com/api",
                r#"[{"legal":"x"},{"position":"Rust Backend Engineer","company":"Beta","apply_url":"https://remoteok.com/l/2","salary_min":150000,"salary_max":180000}]"#,
            )
            .with_status("remotive.com", 429)
            .with_status("arbeitnow.com", 500)
            .with_status("jobicy.com", 500)
            .with_status("himalayas.app", 500)
            .with_status("weworkremotely.com", 500)
            .with_status("hn.algolia.com", 500)
            .with_status("linkedin.com", 500),
    );
    let search = Arc::new(MockSearchProvider::new(vec![SearchHit {
        title: "Staff Rust Engineer at Gamma".to_string(),
        url: "https://in.linkedin.com/jobs/view/gamma-rust".to_string(),
        snippet: "Remote USD 180k - 220k".to_string(),
        engine: "mock".to_string(),
        score: 0.8,
    }]));

    let svc = JobService::with_search_provider(fetcher, search);
    let mut query = JobQuery::new("rust engineer");
    query.companies = vec!["Stripe".to_string()];
    query.tiers = TierMask::default();
    query.max_dork_queries = 1;

    let res = svc.search(query).await.expect("service search");
    assert_eq!(res.jobs.len(), 3);
    assert!(!res.warnings.is_empty());
    let plain = JobService::format_plain(&res);
    assert!(plain.contains("Senior Rust Engineer"));
    assert!(plain.contains("Warnings:"));
}

#[test]
fn linkedin_guest_parser_extracts_job_cards() {
    let html = r#"
      <li>
        <div class="base-card base-search-card job-search-card">
          <a class="base-card__full-link" href="https://br.linkedin.com/jobs/view/senior-rust-4459?position=1&amp;utm_source=li"></a>
          <div class="base-search-card__info">
            <h3 class="base-search-card__title">Senior Rust Engineer</h3>
            <h4 class="base-search-card__subtitle">
              <a class="hidden-nested-link" href="https://www.linkedin.com/company/krakenfx">Kraken</a>
            </h4>
            <div class="base-search-card__metadata">
              <span class="job-search-card__location">Remote, US</span>
              <time class="job-search-card__listdate--new" datetime="2026-12-16">2 days ago</time>
            </div>
          </div>
        </div>
      </li>
    "#;
    let jobs = linkedin_guest::parse_linkedin_guest(html).expect("linkedin guest parse");
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].title, "Senior Rust Engineer");
    assert_eq!(jobs[0].company, "Kraken");
    assert_eq!(jobs[0].location, "Remote, US");
    assert_eq!(jobs[0].posted.as_deref(), Some("2026-12-16"));
    assert!(jobs[0].remote);
    assert_eq!(jobs[0].country, "US");
    assert_eq!(jobs[0].source, "linkedin_guest");
    assert_eq!(
        jobs[0].apply_url,
        "https://br.linkedin.com/jobs/view/senior-rust-4459?position=1"
    );
}

#[tokio::test]
async fn dorks_filter_off_domain_and_emit_dork_blocked() {
    assert!(url_matches_board_domain(
        "https://www.linkedin.com/jobs/view/123",
        "linkedin.com/jobs"
    ));
    assert!(url_matches_board_domain(
        "https://in.linkedin.com/jobs/view/456",
        "linkedin.com/jobs"
    ));
    assert!(!url_matches_board_domain(
        "https://www.linkedin.com/in/some-person",
        "linkedin.com/jobs"
    ));
    assert!(url_matches_board_domain(
        "https://www.naukri.com/job-listings-rust-123",
        "naukri.com"
    ));
    assert!(!url_matches_board_domain(
        "https://evil-naukri.com/job-listings-rust-123",
        "naukri.com"
    ));

    let provider = Arc::new(MockSearchProvider::new(vec![SearchHit {
        title: "Unrelated Blog Post".to_string(),
        url: "https://example.com/blog/rust".to_string(),
        snippet: "Not a job board hit".to_string(),
        engine: "mock".to_string(),
        score: 0.9,
    }]));
    let mut query = JobQuery::new("rust engineer");
    query.max_dork_queries = 1;
    let (jobs, diags) = fetch_dork_jobs(provider, &query).await;
    assert!(jobs.is_empty());
    assert_eq!(diags.len(), 1);
    let warning = diags[0].warning.as_deref().unwrap_or("");
    assert!(
        warning.contains("dork_blocked"),
        "expected dork_blocked warning, got: {warning}"
    );
    assert!(warning.contains("dropped 1 off-domain"));
}

#[tokio::test]
async fn job_service_limit_zero_performs_zero_network_calls() {
    let fetcher = Arc::new(MockFetcher::new());
    let search = Arc::new(MockSearchProvider::new(vec![]));
    let svc = JobService::with_search_provider(fetcher, search);
    let mut query = JobQuery::new("rust engineer");
    query.companies = vec!["Stripe".to_string()];
    query.limit = 0;

    let res = svc.search(query).await.expect("limit 0 search");
    assert!(res.jobs.is_empty());
    assert_eq!(res.total_raw, 0);
    assert!(res.diagnostics.is_empty());
    assert!(res.warnings.is_empty());
}

#[test]
fn bs_jobs_has_no_non_url_freehire_or_parsers_fh_refs() {
    fn walk_rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk_rs_files(&path, out);
                } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                    out.push(path);
                }
            }
        }
    }

    let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk_rs_files(&src_dir, &mut files);
    let mut hits = Vec::new();
    let needle_a = ["free", "hire"].concat();
    let needle_b = ["parsers_", "fh_"].concat();

    for path in files {
        if path.file_name().and_then(|n| n.to_str()) == Some("tests.rs") {
            continue;
        }
        let content = std::fs::read_to_string(&path).expect("read rs file");
        for (idx, line) in content.lines().enumerate() {
            let lower = line.to_ascii_lowercase();
            let is_live_url = lower.contains("https://") || lower.contains("http://");
            if (lower.contains(&needle_a) && !is_live_url) || lower.contains(&needle_b) {
                hits.push(format!("{}:{}: {}", path.display(), idx + 1, line.trim()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "unexpected non-URL legacy refs in bs-jobs/src:\n{}",
        hits.join("\n")
    );
}

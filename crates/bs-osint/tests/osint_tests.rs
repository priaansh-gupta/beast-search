#![forbid(unsafe_code)]

mod common;

use std::sync::Arc;

use bs_osint::{
    HandleCheckOptions, HandleStatus, IANA_RDAP_BOOTSTRAP_URL, OsintEngine, RdapBootstrap,
    SiteRegistry, TechFingerprinter, crt_sh_url, lookup_domain, lookup_subdomains,
    normalize_domain, parse_crt_sh_response, parse_rdap_domain,
};
use common::MockFetcher;

#[test]
fn builtin_datasets_compile_cleanly() {
    let sites = SiteRegistry::builtin().expect("builtin sites.json compiles");
    assert!(
        sites.len() >= 40,
        "expected >= 40 sites, got {}",
        sites.len()
    );

    let tech = TechFingerprinter::builtin().expect("builtin tech_fingerprints.json compiles");
    assert!(
        tech.len() >= 50,
        "expected >= 50 tech rules, got {}",
        tech.len()
    );
}

#[test]
fn site_signature_hit_miss_and_false_positive_guards() {
    let registry = SiteRegistry::from_json(
        r#"[
          {
            "name": "ExampleSocial",
            "category": "social",
            "url": "https://example.social/@{handle}",
            "username_regex": "^[a-z0-9_]{3,16}$",
            "exists_status": [200],
            "missing_status": [404, 410],
            "missing_body_contains": ["user not found"],
            "exists_body_contains": ["profile-card"],
            "missing_redirect_contains": ["/login"]
          },
          {
            "name": "RegexGuard",
            "category": "forum",
            "url": "https://forum.example/{handle}",
            "exists_status": [200],
            "missing_status": [404],
            "missing_body_regex": "deleted_account\\s*:\\s*true",
            "exists_body_regex": "data-user-id=\"\\d+\""
          }
        ]"#,
    )
    .expect("custom rules compile");

    let social = &registry.rules()[0];
    // Hit
    let (s, _) = SiteRegistry::evaluate_response(
        social,
        200,
        "https://example.social/@alice",
        "<div class=\"profile-card\">Alice</div>",
    );
    assert_eq!(s, HandleStatus::Found);

    // Explicit 404 miss
    let (s, _) = SiteRegistry::evaluate_response(social, 404, "https://example.social/@nope", "");
    assert_eq!(s, HandleStatus::Missing);

    // Soft-200 body error string false-positive guard
    let (s, reason) = SiteRegistry::evaluate_response(
        social,
        200,
        "https://example.social/@ghost",
        "<html>User Not Found</html>",
    );
    assert_eq!(s, HandleStatus::Missing);
    assert!(reason.contains("missing marker"));

    // Soft-200 redirect trap guard
    let (s, reason) = SiteRegistry::evaluate_response(
        social,
        200,
        "https://example.social/login?next=/@ghost",
        "<div class=\"profile-card\"></div>",
    );
    assert_eq!(s, HandleStatus::Missing);
    assert!(reason.contains("redirected"));

    // Soft-200 missing positive marker guard
    let (s, _) = SiteRegistry::evaluate_response(
        social,
        200,
        "https://example.social/@blank",
        "<html>generic landing page</html>",
    );
    assert_eq!(s, HandleStatus::Missing);

    // Regex guard checks
    let rg = &registry.rules()[1];
    assert_eq!(
        SiteRegistry::evaluate_response(
            rg,
            200,
            "https://forum.example/bob",
            "data-user-id=\"42\""
        )
        .0,
        HandleStatus::Found
    );
    assert_eq!(
        SiteRegistry::evaluate_response(
            rg,
            200,
            "https://forum.example/bob",
            "data-user-id=\"42\" deleted_account: true"
        )
        .0,
        HandleStatus::Missing
    );
    assert_eq!(
        SiteRegistry::evaluate_response(rg, 429, "https://forum.example/bob", "rate limited").0,
        HandleStatus::Unknown
    );
}

#[tokio::test]
async fn concurrent_handle_check_respects_filters_and_username_regex() {
    let engine = OsintEngine::builtin().unwrap();
    let fetcher = Arc::new(
        MockFetcher::new()
            .insert(
                "https://github.com/octocat",
                200,
                "https://github.com/octocat",
                vec![],
                r#"<meta property="og:title" content="octocat (The Octocat)" />"#,
            )
            .insert(
                "https://gitlab.com/octocat",
                404,
                "https://gitlab.com/octocat",
                vec![],
                "not found",
            ),
    );
    let opts = HandleCheckOptions {
        concurrency: 4,
        sites: vec![
            "github".to_owned(),
            "gitlab".to_owned(),
            "stack overflow".to_owned(),
        ],
        ..HandleCheckOptions::default()
    };
    let results = engine
        .check_handle(fetcher, "@octocat", &opts)
        .await
        .unwrap();
    assert_eq!(results.len(), 3);

    let gh = results.iter().find(|r| r.site == "GitHub").unwrap();
    assert_eq!(gh.status, HandleStatus::Found);
    let gl = results.iter().find(|r| r.site == "GitLab").unwrap();
    assert_eq!(gl.status, HandleStatus::Missing);
    let so = results.iter().find(|r| r.site == "Stack Overflow").unwrap();
    assert_eq!(so.status, HandleStatus::InvalidHandle);
}

#[test]
fn rdap_bootstrap_and_record_parsing() {
    let bootstrap_json = r#"{
      "services": [
        [["com", "net"], ["https://rdap.verisign.com/com/v1/"]],
        [["dev"], ["https://rdap.nic.google/"]]
      ]
    }"#;
    let boot = RdapBootstrap::from_json(bootstrap_json).unwrap();
    assert_eq!(boot.len(), 3);
    assert_eq!(
        boot.domain_url("https://EXAMPLE.COM./path").unwrap(),
        "https://rdap.verisign.com/com/v1/domain/example.com"
    );
    assert!(boot.domain_url("example.nonexistenttld").is_err());
    assert_eq!(
        normalize_domain("Example.DEV/"),
        Some("example.dev".to_owned())
    );
    assert_eq!(normalize_domain("localhost"), None);

    let rdap_json = r#"{
      "ldhName": "EXAMPLE.COM",
      "handle": "2336799_DOMAIN_COM-VRSN",
      "status": ["client transfer prohibited", "client delete prohibited"],
      "nameservers": [
        {"ldhName": "B.IANA-SERVERS.NET."},
        {"ldhName": "a.iana-servers.net"},
        {"ldhName": "A.IANA-SERVERS.NET"}
      ],
      "events": [
        {"eventAction": "registration", "eventDate": "1995-08-14T04:00:00Z"},
        {"eventAction": "last changed", "eventDate": "2024-08-14T07:01:44Z"},
        {"eventAction": "expiration", "eventDate": "2025-08-13T04:00:00Z"}
      ],
      "secureDNS": {"delegationSigned": true},
      "entities": [
        {
          "roles": ["registrar"],
          "handle": "376",
          "vcardArray": ["vcard", [
            ["version", {}, "text", "4.0"],
            ["fn", {}, "text", "RESERVED-Internet Assigned Numbers Authority"]
          ]]
        }
      ]
    }"#;
    let rec = parse_rdap_domain(
        "example.com",
        "https://rdap.example/domain/example.com",
        rdap_json,
    )
    .unwrap();
    assert_eq!(rec.domain, "example.com");
    assert_eq!(
        rec.registrar.as_deref(),
        Some("RESERVED-Internet Assigned Numbers Authority")
    );
    assert_eq!(
        rec.nameservers,
        vec!["a.iana-servers.net", "b.iana-servers.net"]
    );
    assert_eq!(rec.registered_at.as_deref(), Some("1995-08-14T04:00:00Z"));
    assert_eq!(rec.expires_at.as_deref(), Some("2025-08-13T04:00:00Z"));
    assert_eq!(rec.dnssec_signed, Some(true));
}

#[tokio::test]
async fn rdap_lookup_end_to_end_with_mock_fetcher() {
    let fetcher = MockFetcher::new()
        .insert(
            IANA_RDAP_BOOTSTRAP_URL,
            200,
            IANA_RDAP_BOOTSTRAP_URL,
            vec![],
            r#"{"services":[[["org"],["https://rdap.publicinterestregistry.org/rdap/"]]]}"#,
        )
        .insert(
            "https://rdap.publicinterestregistry.org/rdap/domain/rust-lang.org",
            200,
            "https://rdap.publicinterestregistry.org/rdap/domain/rust-lang.org",
            vec![],
            r#"{"ldhName":"rust-lang.org","status":["active"],"nameservers":[{"ldhName":"ns1.example.org"}]}"#,
        );
    let rec = lookup_domain(&fetcher, "rust-lang.org").await.unwrap();
    assert_eq!(rec.domain, "rust-lang.org");
    assert_eq!(rec.nameservers, vec!["ns1.example.org"]);
}

#[test]
fn crt_sh_dedup_wildcard_strip_and_scope_filter() {
    let json = r#"[
      {
        "name_value": "*.api.example.com\napi.example.com\nunrelated.other.net",
        "common_name": "*.EXAMPLE.COM.",
        "not_before": "2024-01-01T00:00:00",
        "not_after": "2024-04-01T00:00:00",
        "issuer_name": "CN=R3"
      },
      {
        "name_value": "api.example.com\ndocs.example.com",
        "common_name": "docs.example.com",
        "not_before": "2024-06-01T00:00:00",
        "not_after": "2024-09-01T00:00:00",
        "issuer_name": "CN=R10"
      }
    ]"#;
    let url = crt_sh_url("example.com").unwrap();
    assert!(url.contains("output=json"));
    let report = parse_crt_sh_response("example.com", &url, json).unwrap();
    assert_eq!(report.raw_rows, 2);
    assert_eq!(
        report.subdomains,
        vec!["api.example.com", "docs.example.com", "example.com"]
    );
    let api = report
        .entries
        .iter()
        .find(|e| e.hostname == "api.example.com")
        .unwrap();
    assert_eq!(api.cert_count, 2);
    assert_eq!(api.first_seen.as_deref(), Some("2024-01-01T00:00:00"));
    assert_eq!(api.last_expires.as_deref(), Some("2024-09-01T00:00:00"));
    assert_eq!(api.issuer.as_deref(), Some("CN=R10"));
}

#[tokio::test]
async fn crt_sh_lookup_with_mock_fetcher() {
    let url = crt_sh_url("example.com").unwrap();
    let fetcher = MockFetcher::new().insert(
        &url,
        200,
        &url,
        vec![],
        r#"[{"name_value":"*.dev.example.com","not_before":"2025-01-01","not_after":"2025-04-01"}]"#,
    );
    let report = lookup_subdomains(&fetcher, "example.com").await.unwrap();
    assert_eq!(report.subdomains, vec!["dev.example.com"]);
}

#[test]
fn tech_fingerprinting_headers_meta_html_and_scripts() {
    let fp = TechFingerprinter::builtin().unwrap();
    let headers = vec![
        ("Server".to_owned(), "nginx/1.26.2".to_owned()),
        ("CF-Ray".to_owned(), "8abc123-SJC".to_owned()),
        ("X-Powered-By".to_owned(), "Next.js 15.1".to_owned()),
    ];
    let html = r#"
      <html>
        <head>
          <meta name="generator" content="Astro v4.15.0" />
          <script src="/_next/static/chunks/main.js"></script>
          <script src="https://js.stripe.com/v3/"></script>
        </head>
        <body><div id="__NEXT_DATA__">{}</div></body>
      </html>
    "#;
    let found = fp.fingerprint(&headers, html);
    let by_name = |n: &str| found.iter().find(|t| t.name == n);

    let nginx = by_name("Nginx").expect("nginx detected");
    assert_eq!(nginx.version.as_deref(), Some("1.26.2"));
    assert!(nginx.matched_via.contains(&"header:server".to_owned()));

    assert!(by_name("Cloudflare").is_some());

    let next = by_name("Next.js").expect("next.js detected");
    assert_eq!(next.version.as_deref(), Some("15.1"));
    assert!(next.matched_via.contains(&"html".to_owned()));
    assert!(next.matched_via.contains(&"script".to_owned()));

    let astro = by_name("Astro").expect("astro detected");
    assert_eq!(astro.version.as_deref(), Some("4.15.0"));
    assert!(astro.matched_via.contains(&"meta:generator".to_owned()));

    let stripe = by_name("Stripe").expect("stripe detected");
    assert_eq!(stripe.version.as_deref(), Some("3"));
}

#[test]
fn tech_fingerprinting_custom_confidence_directive() {
    let fp = TechFingerprinter::from_json(
        r#"[{"name":"CustomApp","categories":["Web"],"headers":{"x-app":"v([0-9.]+)\\;version:\\1\\;confidence:65"}}]"#,
    )
    .unwrap();
    let hits = fp.fingerprint(&[("x-app".to_owned(), "v2.4.1".to_owned())], "");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].version.as_deref(), Some("2.4.1"));
    assert_eq!(hits[0].confidence, 65);
}

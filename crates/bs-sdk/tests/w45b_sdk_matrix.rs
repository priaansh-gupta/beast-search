#![forbid(unsafe_code)]
//! Deterministic offline test matrix for `bs-sdk` public contracts.
//!
//! Covers every `build_*_args` CLI flag builder, option defaults,
//! `ErrorEnvelope` nested/legacy parsing, recovery guidance, retryable
//! classification, and `RuntimeAssetsStatus` deserialization edge cases.

use std::path::{Path, PathBuf};

use bs_sdk::*;

// ---------------------------------------------------------------------------
// 1. Core CLI arg builders
// ---------------------------------------------------------------------------

#[test]
fn build_search_args_default_and_flags() {
    assert_eq!(
        build_search_args("rust async", &SearchOptions::default()),
        vec!["search", "rust async"]
    );
    let opts = SearchOptions {
        limit: Some(12),
        json: true,
    };
    assert_eq!(
        build_search_args("rust", &opts),
        vec!["search", "rust", "--limit", "12", "--json"]
    );
}

#[test]
fn build_fetch_args_all_flags() {
    let opts = FetchOptions {
        format: Some("markdown".into()),
        css: Some("article".into()),
        impersonate: Some("chrome".into()),
        no_fallbacks: true,
        no_challenges: true,
        timeout_ms: Some(5000),
        raw: true,
        outline: true,
        no_links: true,
        json: true,
    };
    let args = build_fetch_args("https://example.com", &opts);
    assert_eq!(args[0], "fetch");
    assert_eq!(args[1], "https://example.com");
    assert!(args.windows(2).any(|w| w == ["--format", "markdown"]));
    assert!(args.windows(2).any(|w| w == ["--css", "article"]));
    assert!(args.windows(2).any(|w| w == ["--impersonate", "chrome"]));
    assert!(args.windows(2).any(|w| w == ["--timeout", "5000"]));
    for flag in [
        "--no-fallbacks",
        "--no-challenges",
        "--raw",
        "--outline",
        "--no-links",
        "--json",
    ] {
        assert!(args.contains(&flag.to_string()), "missing {flag}");
    }
}

#[test]
fn build_extract_args_lowercases_method_and_emits_headers() {
    let opts = ExtractOptions {
        method: "  POST ".into(),
        url: "https://api.example.com".into(),
        out: PathBuf::from("out.json"),
        css_selector: Some(".main".into()),
        main_only: Some(true),
        headers: vec!["Accept: application/json".into()],
        data: Some("k=v".into()),
        json_body: Some("{\"a\":1}".into()),
        cookies: Some("a=b".into()),
        impersonate: Some("firefox".into()),
        timeout_secs: Some(30),
    };
    let args = build_extract_args(&opts);
    assert_eq!(
        &args[..4],
        ["extract", "post", "https://api.example.com", "out.json"]
    );
    assert!(args.windows(2).any(|w| w == ["--css-selector", ".main"]));
    assert!(args.windows(2).any(|w| w == ["--main-only", "true"]));
    assert!(
        args.windows(2)
            .any(|w| w == ["--header", "Accept: application/json"])
    );
    assert!(args.windows(2).any(|w| w == ["--data", "k=v"]));
    assert!(args.windows(2).any(|w| w == ["--json-body", "{\"a\":1}"]));
    assert!(args.windows(2).any(|w| w == ["--cookies", "a=b"]));
    assert!(args.windows(2).any(|w| w == ["--timeout", "30"]));
}

#[test]
fn build_docs_args_all_flags() {
    let opts = DocsOptions {
        query: Some("spawn".into()),
        version: Some("1.40".into()),
        ecosystem: Some("cargo".into()),
        limit: Some(5),
        json: true,
    };
    assert_eq!(
        build_docs_args("tokio", &opts),
        vec![
            "docs",
            "tokio",
            "--query",
            "spawn",
            "--version",
            "1.40",
            "--ecosystem",
            "cargo",
            "--limit",
            "5",
            "--json"
        ]
    );
}

#[test]
fn build_research_args_all_flags() {
    let opts = ResearchOptions {
        depth: Some(2),
        per_domain: Some(3),
        no_academic: true,
        category: Some("tech".into()),
        country: Some("US".into()),
        json: true,
    };
    let args = build_research_args("wasm runtime", &opts);
    assert_eq!(&args[..2], ["research", "wasm runtime"]);
    assert!(args.windows(2).any(|w| w == ["--depth", "2"]));
    assert!(args.windows(2).any(|w| w == ["--per-domain", "3"]));
    assert!(args.contains(&"--no-academic".to_string()));
    assert!(args.windows(2).any(|w| w == ["--category", "tech"]));
    assert!(args.windows(2).any(|w| w == ["--country", "US"]));
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_jobs_args_all_flags() {
    let opts = JobsOptions {
        query: Some("rust engineer".into()),
        company: Some("acme".into()),
        country: Some("US".into()),
        region: Some("NA".into()),
        remote: true,
        ats_only: true,
        json: true,
    };
    let args = build_jobs_args(&opts);
    assert_eq!(args[0], "jobs");
    assert_eq!(args[1], "rust engineer");
    assert!(args.windows(2).any(|w| w == ["--company", "acme"]));
    assert!(args.windows(2).any(|w| w == ["--country", "US"]));
    assert!(args.windows(2).any(|w| w == ["--region", "NA"]));
    assert!(args.contains(&"--remote".to_string()));
    assert!(args.contains(&"--ats-only".to_string()));
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_papers_args_joins_sources() {
    let opts = PapersOptions {
        sources: vec!["arxiv".into(), "openalex".into()],
        limit: Some(10),
        json: true,
    };
    assert_eq!(
        build_papers_args("transformers", &opts),
        vec![
            "papers",
            "transformers",
            "--source",
            "arxiv,openalex",
            "--limit",
            "10",
            "--json"
        ]
    );
}

#[test]
fn build_audit_args_all_flags() {
    let opts = AuditOptions {
        keywords: true,
        cro: true,
        max_graph_pages: Some(50),
        graph_db: Some(PathBuf::from("g.db")),
        json: true,
    };
    let args = build_audit_args("https://example.com", &opts);
    assert_eq!(&args[..2], ["audit", "https://example.com"]);
    assert!(args.contains(&"--keywords".to_string()));
    assert!(args.contains(&"--cro".to_string()));
    assert!(args.windows(2).any(|w| w == ["--max-graph-pages", "50"]));
    assert!(args.windows(2).any(|w| w == ["--graph-db", "g.db"]));
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_hunter_args_all_flags() {
    let opts = HunterOptions {
        handle: true,
        rdap: true,
        subdomains: true,
        tech: true,
        ioc: true,
        json: true,
    };
    let args = build_hunter_args(Some("example.com"), &opts);
    assert_eq!(&args[..2], ["hunter", "example.com"]);
    for flag in [
        "--handle",
        "--rdap",
        "--subdomains",
        "--tech",
        "--ioc",
        "--json",
    ] {
        assert!(args.contains(&flag.to_string()));
    }
}

#[test]
fn build_local_args_all_flags() {
    let opts = LocalOptions {
        query: Some("todo".into()),
        sessions: true,
        allow_local_roots: vec![PathBuf::from("docs")],
        watch: true,
        props: Some(PathBuf::from("a.txt")),
        all_drives: true,
        list_archive: Some(PathBuf::from("a.zip")),
        duplicates: true,
        scan: Some(PathBuf::from("src")),
        check_scanners: true,
        git_status: Some(PathBuf::from(".")),
        mode: Some("fts".into()),
        limit: Some(15),
        json: true,
    };
    let args = build_local_args(&opts);
    assert_eq!(&args[..2], ["local", "todo"]);
    assert!(args.windows(2).any(|w| w == ["--allow-local-root", "docs"]));
    assert!(args.windows(2).any(|w| w == ["--mode", "fts"]));
    assert!(args.windows(2).any(|w| w == ["--limit", "15"]));
    assert!(args.contains(&"--sessions".to_string()));
    assert!(args.contains(&"--duplicates".to_string()));
    assert!(args.contains(&"--check-scanners".to_string()));
}

#[test]
fn build_colors_args_all_flags() {
    let opts = ColorsOptions {
        action: "contrast".into(),
        a: Some("#000000".into()),
        b: Some("#ffffff".into()),
        scheme: Some("triadic".into()),
        ratio: Some(4.5),
        json: true,
    };
    assert_eq!(
        build_colors_args(&opts),
        vec![
            "colors", "contrast", "#000000", "#ffffff", "--scheme", "triadic", "--ratio", "4.5",
            "--json"
        ]
    );
}

#[test]
fn build_pkg_args_all_flags() {
    let opts = PkgOptions {
        name: Some("serde".into()),
        ecosystem: Some("cargo".into()),
        manifest: Some(PathBuf::from("Cargo.toml")),
        advisories: Some(true),
        json: true,
    };
    assert_eq!(
        build_pkg_args(&opts),
        vec![
            "pkg",
            "serde",
            "--ecosystem",
            "cargo",
            "--manifest",
            "Cargo.toml",
            "--advisories",
            "true",
            "--json"
        ]
    );
}

#[test]
fn build_git_args_all_flags() {
    let opts = GitOptions {
        target: "tokio-rs/tokio".into(),
        target_arg: Some("readme".into()),
        ingest: true,
        compress: true,
        diagram: true,
        wiki: true,
        reverse: false,
        history_file: None,
        search_registry: Some("github".into()),
        branch: Some("main".into()),
        subpath: Some("tokio/src".into()),
        awesome: true,
        limit: Some(7),
        json: true,
    };
    let args = build_git_args(&opts);
    assert_eq!(&args[..3], ["git", "tokio-rs/tokio", "readme"]);
    for flag in [
        "--ingest",
        "--compress",
        "--diagram",
        "--wiki",
        "--awesome",
        "--json",
    ] {
        assert!(args.contains(&flag.to_string()));
    }
    assert!(args.windows(2).any(|w| w == ["--search", "github"]));
    assert!(args.windows(2).any(|w| w == ["--branch", "main"]));
    assert!(args.windows(2).any(|w| w == ["--subpath", "tokio/src"]));
    assert!(args.windows(2).any(|w| w == ["--limit", "7"]));
}

// ---------------------------------------------------------------------------
// 2. Academia, startups, communities, music, sponsors, investors
// ---------------------------------------------------------------------------

#[test]
fn build_academia_uni_args_all_flags() {
    let opts = AcademiaUniOptions {
        country: Some("DE".into()),
        compare: true,
        limit: Some(5),
        json: true,
    };
    assert_eq!(
        build_academia_uni_args("TU Munich", &opts),
        vec![
            "academia",
            "uni",
            "TU Munich",
            "--country",
            "DE",
            "--compare",
            "--limit",
            "5",
            "--json"
        ]
    );
}

#[test]
fn build_academia_scholarships_args_all_flags() {
    let opts = AcademiaScholarshipsOptions {
        query: Some("stem".into()),
        country: Some("UK".into()),
        level: Some("masters".into()),
        ics: Some(PathBuf::from("cal.ics")),
        limit: Some(8),
        json: true,
    };
    let args = build_academia_scholarships_args(&opts);
    assert_eq!(&args[..3], ["academia", "scholarships", "stem"]);
    assert!(args.windows(2).any(|w| w == ["--country", "UK"]));
    assert!(args.windows(2).any(|w| w == ["--level", "masters"]));
    assert!(args.windows(2).any(|w| w == ["--ics", "cal.ics"]));
}

#[test]
fn build_academia_tests_args_all_flags() {
    let opts = AcademiaTestsOptions {
        query: Some("GRE".into()),
        country: Some("IN".into()),
        live_dates: true,
        limit: Some(3),
        json: true,
    };
    assert_eq!(
        build_academia_tests_args(&opts),
        vec![
            "academia",
            "tests",
            "GRE",
            "--country",
            "IN",
            "--live-dates",
            "--limit",
            "3",
            "--json"
        ]
    );
}

#[test]
fn build_academia_visa_args_all_flags() {
    let opts = AcademiaVisaOptions {
        country: Some("CA".into()),
        json: true,
    };
    assert_eq!(
        build_academia_visa_args(&opts),
        vec!["academia", "visa", "--country", "CA", "--json"]
    );
}

#[test]
fn build_academia_exchanges_args_all_flags() {
    let opts = AcademiaExchangesOptions {
        query: Some("erasmus".into()),
        region: Some("EU".into()),
        level: Some("undergrad".into()),
        registries: true,
        json: true,
    };
    assert_eq!(
        build_academia_exchanges_args(&opts),
        vec![
            "academia",
            "exchanges",
            "erasmus",
            "--region",
            "EU",
            "--level",
            "undergrad",
            "--registries",
            "--json"
        ]
    );
}

#[test]
fn build_startups_args_all_flags() {
    let opts = StartupsOptions {
        mode: Some("programs".into()),
        batch: Some("W26".into()),
        country: Some("US".into()),
        program_type: Some("accelerator".into()),
        open_only: true,
        equity_free: true,
        ics: Some(PathBuf::from("deadlines.ics")),
        limit: Some(10),
        json: true,
    };
    let args = build_startups_args("devtools", &opts);
    assert_eq!(&args[..2], ["startups", "devtools"]);
    assert!(args.windows(2).any(|w| w == ["--mode", "programs"]));
    assert!(args.windows(2).any(|w| w == ["--batch", "W26"]));
    assert!(args.windows(2).any(|w| w == ["--type", "accelerator"]));
    assert!(args.contains(&"--open-only".to_string()));
    assert!(args.contains(&"--equity-free".to_string()));
}

#[test]
fn build_communities_args_joins_platforms() {
    let opts = CommunitiesOptions {
        platforms: vec!["discord".into(), "slack".into()],
        persona: Some("founder".into()),
        limit: Some(6),
        json: true,
    };
    assert_eq!(
        build_communities_args("rust", &opts),
        vec![
            "communities",
            "rust",
            "--platform",
            "discord,slack",
            "--persona",
            "founder",
            "--limit",
            "6",
            "--json"
        ]
    );
}

#[test]
fn build_music_args_all_flags() {
    let opts = MusicOptions {
        kind: Some("track".into()),
        source: Some("fma".into()),
        artist: Some("Bach".into()),
        license_type: Some("cc-by".into()),
        audio_source: Some("archive".into()),
        limit: Some(4),
        json: true,
    };
    let args = build_music_args("ambient", &opts);
    assert_eq!(&args[..2], ["music", "ambient"]);
    assert!(args.windows(2).any(|w| w == ["--kind", "track"]));
    assert!(args.windows(2).any(|w| w == ["--artist", "Bach"]));
    assert!(args.windows(2).any(|w| w == ["--license-type", "cc-by"]));
    assert!(args.windows(2).any(|w| w == ["--audio-source", "archive"]));
}

#[test]
fn build_sponsors_args_all_flags() {
    let opts = SponsorsOptions {
        handle: Some("octocat".into()),
        url: Some("https://github.com/octocat".into()),
        limit: Some(5),
        json: true,
    };
    assert_eq!(
        build_sponsors_args("oss", &opts),
        vec![
            "sponsors",
            "oss",
            "--handle",
            "octocat",
            "--url",
            "https://github.com/octocat",
            "--limit",
            "5",
            "--json"
        ]
    );
}

#[test]
fn build_investors_args_all_flags() {
    let opts = InvestorsOptions {
        stage: Some("seed".into()),
        sector: Some("infra".into()),
        geo: Some("SF".into()),
        limit: Some(10),
        json: true,
    };
    assert_eq!(
        build_investors_args("devtools", &opts),
        vec![
            "investors",
            "devtools",
            "--stage",
            "seed",
            "--sector",
            "infra",
            "--geo",
            "SF",
            "--limit",
            "10",
            "--json"
        ]
    );
}

// ---------------------------------------------------------------------------
// 3. Commerce, trust, watch, crawling & dev registries
// ---------------------------------------------------------------------------

#[test]
fn build_visas_args_all_flags() {
    let opts = VisasOptions {
        visa_type: Some("work".into()),
        live: true,
        json: true,
    };
    assert_eq!(
        build_visas_args("JP", &opts),
        vec![
            "visas",
            "--country",
            "JP",
            "--type",
            "work",
            "--live",
            "--json"
        ]
    );
}

#[test]
fn build_shop_args_all_flags() {
    let opts = ShopOptions {
        kind: Some("laptop".into()),
        country: Some("US".into()),
        currency: Some("USD".into()),
        limit: Some(8),
        json: true,
    };
    assert_eq!(
        build_shop_args("thinkpad", &opts),
        vec![
            "shop",
            "thinkpad",
            "--kind",
            "laptop",
            "--country",
            "US",
            "--currency",
            "USD",
            "--limit",
            "8",
            "--json"
        ]
    );
}

#[test]
fn build_deals_args_skips_blank_query() {
    let opts = DealsOptions {
        category: Some("saas".into()),
        region: Some("global".into()),
        limit: Some(5),
        json: true,
    };
    assert_eq!(
        build_deals_args(Some("   "), &opts),
        vec![
            "deals",
            "--category",
            "saas",
            "--region",
            "global",
            "--limit",
            "5",
            "--json"
        ]
    );
}

#[test]
fn build_prospects_args_joins_lists() {
    let opts = ProspectsOptions {
        mode: Some("b2b".into()),
        sources: vec!["hn".into(), "ph".into()],
        ats_slugs: vec!["acme".into()],
        app_id: Some("123".into()),
        country: Some("US".into()),
        limit: Some(7),
        json: true,
    };
    let args = build_prospects_args("ci", &opts);
    assert!(args.windows(2).any(|w| w == ["--source", "hn,ph"]));
    assert!(args.windows(2).any(|w| w == ["--ats", "acme"]));
    assert!(args.windows(2).any(|w| w == ["--app-id", "123"]));
}

#[test]
fn build_legal_args_all_flags() {
    let opts = LegalOptions {
        country: Some("US".into()),
        kind: Some("statute".into()),
        limit: Some(5),
        list_sources: true,
        json: true,
    };
    assert_eq!(
        build_legal_args(Some("privacy"), &opts),
        vec![
            "legal",
            "privacy",
            "--country",
            "US",
            "--kind",
            "statute",
            "--limit",
            "5",
            "--list-sources",
            "--json"
        ]
    );
}

#[test]
fn build_safety_args_all_flags() {
    let opts = SafetyOptions {
        category: Some("recall".into()),
        country: Some("US".into()),
        region: Some("CA".into()),
        year: Some(2025),
        limit: Some(10),
        list_sources: true,
        json: true,
    };
    let args = build_safety_args("battery", &opts);
    assert_eq!(&args[..2], ["safety", "battery"]);
    assert!(args.windows(2).any(|w| w == ["--year", "2025"]));
    assert!(args.contains(&"--list-sources".to_string()));
}

#[test]
fn build_watch_status_price_page_args() {
    let s = build_watch_status_args(&WatchStatusOptions {
        state_file: Some(PathBuf::from("w.json")),
        json: true,
    });
    assert_eq!(
        s,
        vec!["watch", "status", "--state-file", "w.json", "--json"]
    );

    let p = build_watch_price_args(
        "gpu",
        &WatchPriceOptions {
            price_cents: 49900,
            currency: Some("USD".into()),
            stock: Some("in_stock".into()),
            url: Some("https://shop.example/gpu".into()),
            state_file: Some(PathBuf::from("w.json")),
            json: true,
        },
    );
    assert_eq!(&p[..5], ["watch", "price", "gpu", "--price-cents", "49900"]);
    assert!(p.windows(2).any(|w| w == ["--currency", "USD"]));

    let pg = build_watch_page_args(
        "docs",
        &WatchPageOptions {
            url: Some("https://docs.example".into()),
            body: Some("hello".into()),
            state_file: None,
            json: true,
        },
    );
    assert_eq!(
        pg,
        vec![
            "watch",
            "page",
            "docs",
            "--url",
            "https://docs.example",
            "--body",
            "hello",
            "--json"
        ]
    );
}

#[test]
fn build_search_batch_args_emits_all_queries() {
    let qs = vec!["rust".into(), "zig".into()];
    assert_eq!(
        build_search_batch_args(
            &qs,
            &SearchBatchOptions {
                limit: Some(4),
                json: true
            }
        ),
        vec!["search-batch", "rust", "zig", "--limit", "4", "--json"]
    );
}

#[test]
fn build_crawl_args_all_flags() {
    let opts = CrawlOptions {
        depth: Some(2),
        max_pages: Some(20),
        concurrency: Some(4),
        out: Some(PathBuf::from("out.jsonl")),
        format: Some("markdown".into()),
        crawldir: Some(PathBuf::from(".crawl")),
        robots: true,
        allowed_domains: vec!["example.com".into()],
        css_selector: Some("main".into()),
        json: true,
    };
    let args = build_crawl_args("https://example.com", &opts);
    assert_eq!(&args[..2], ["crawl", "https://example.com"]);
    assert!(args.windows(2).any(|w| w == ["--depth", "2"]));
    assert!(args.windows(2).any(|w| w == ["--max-pages", "20"]));
    assert!(args.windows(2).any(|w| w == ["--concurrency", "4"]));
    assert!(
        args.windows(2)
            .any(|w| w == ["--allowed-domain", "example.com"])
    );
    assert!(args.contains(&"--robots".to_string()));
}

#[test]
fn build_map_args_all_flags() {
    assert_eq!(
        build_map_args(
            "https://example.com",
            &MapOptions {
                max_urls: Some(50),
                no_links: true,
                json: true
            }
        ),
        vec![
            "map",
            "https://example.com",
            "--max-urls",
            "50",
            "--no-links",
            "--json"
        ]
    );
}

#[test]
fn build_batch_args_all_flags() {
    assert_eq!(
        build_batch_args(
            "spec.json",
            &BatchOptions {
                compact: true,
                no_fallbacks: true,
                json: true
            }
        ),
        vec![
            "batch",
            "spec.json",
            "--compact",
            "--no-fallbacks",
            "--json"
        ]
    );
}

#[test]
fn build_dataset_args_all_flags() {
    assert_eq!(
        build_dataset_args(
            "climate",
            &DatasetOptions {
                sources: vec!["hf".into(), "zenodo".into()],
                limit: Some(5),
                preview: true,
                json: true,
            }
        ),
        vec![
            "dataset",
            "climate",
            "--source",
            "hf,zenodo",
            "--limit",
            "5",
            "--preview",
            "--json"
        ]
    );
}

#[test]
fn build_vuln_args_all_flags() {
    let args = build_vuln_args(
        Some("CVE-2024-1234"),
        &VulnOptions {
            sbom_file: Some(PathBuf::from("sbom.json")),
            format: Some("cyclonedx".into()),
            limit: Some(10),
            json: true,
        },
    );
    assert_eq!(
        args,
        vec![
            "vuln",
            "CVE-2024-1234",
            "--sbom-file",
            "sbom.json",
            "--format",
            "cyclonedx",
            "--limit",
            "10",
            "--json"
        ]
    );
}

#[test]
fn build_site_check_args_joins_checks() {
    assert_eq!(
        build_site_check_args(
            "https://example.com",
            &SiteCheckOptions {
                checks: vec!["tls".into(), "dns".into()],
                json: true
            }
        ),
        vec![
            "site-check",
            "https://example.com",
            "--checks",
            "tls,dns",
            "--json"
        ]
    );
}

#[test]
fn build_ui_args_all_flags() {
    let opts = UiOptions {
        query: Some("button".into()),
        framework: Some("react".into()),
        category: Some("input".into()),
        style: Some("minimal".into()),
        theme: Some("dark".into()),
        cro: true,
        limit: Some(6),
        json: true,
    };
    let args = build_ui_args(&opts);
    assert_eq!(&args[..2], ["ui", "button"]);
    assert!(args.windows(2).any(|w| w == ["--framework", "react"]));
    assert!(args.windows(2).any(|w| w == ["--theme", "dark"]));
    assert!(args.contains(&"--cro".to_string()));
}

#[test]
fn build_fonts_args_all_flags() {
    let opts = FontsOptions {
        query: Some("inter".into()),
        category: Some("sans".into()),
        source: Some("google".into()),
        pairing: Some("serif".into()),
        fontsource: true,
        scale: true,
        hygiene: true,
        base_px: Some(16.0),
        ratio: Some("1.25".into()),
        min_vp: Some(390.0),
        max_vp: Some(1440.0),
        font_size: Some(16.0),
        line_height: Some(1.5),
        measure: Some(65),
        limit: Some(5),
        json: true,
    };
    let args = build_fonts_args(&opts);
    assert_eq!(&args[..2], ["fonts", "inter"]);
    assert!(args.contains(&"--fontsource".to_string()));
    assert!(args.contains(&"--scale".to_string()));
    assert!(args.contains(&"--hygiene".to_string()));
    assert!(args.windows(2).any(|w| w == ["--min-vp", "390"]));
    assert!(args.windows(2).any(|w| w == ["--max-vp", "1440"]));
}

#[test]
fn build_apis_and_free_args() {
    let apis = build_apis_args(&ApisOptions {
        query: Some("weather".into()),
        category: Some("env".into()),
        no_auth: true,
        https: true,
        cors: Some("yes".into()),
        check: true,
        limit: Some(10),
        json: true,
    });
    assert!(apis.contains(&"--no-auth".to_string()));
    assert!(apis.contains(&"--https".to_string()));
    assert!(apis.windows(2).any(|w| w == ["--cors", "yes"]));

    let free = build_free_args(&FreeOptions {
        query: Some("hosting".into()),
        category: Some("cloud".into()),
        subcategory: Some("static".into()),
        stack: true,
        compare: true,
        limit: Some(5),
        json: true,
    });
    assert!(free.contains(&"--stack".to_string()));
    assert!(free.contains(&"--compare".to_string()));
    assert!(free.windows(2).any(|w| w == ["--subcategory", "static"]));
}

#[test]
fn build_skill_and_mcp_search_args() {
    let opts = SkillSearchOptions {
        kind: Some("agent".into()),
        pin: Some(PathBuf::from("pin.json")),
        verify_pin: Some(PathBuf::from("verify.json")),
        limit: Some(5),
        json: true,
    };
    assert_eq!(build_skill_search_args("rag", &opts)[0], "skill-search");
    assert_eq!(build_mcp_search_args("sqlite", &opts)[0], "mcp-search");
}

#[test]
fn build_design_args_all_flags() {
    let opts = DesignOptions {
        url: Some("https://example.com".into()),
        cdp_url: Some("http://127.0.0.1:9222".into()),
        width: Some(390),
        height: Some(844),
        lint: Some(PathBuf::from("styles.css")),
        export: Some("css".into()),
        patterns: Some("hero".into()),
        breakpoints: true,
        json: true,
    };
    let args = build_design_args(&opts);
    assert_eq!(&args[..2], ["design", "https://example.com"]);
    assert!(args.windows(2).any(|w| w == ["--width", "390"]));
    assert!(args.windows(2).any(|w| w == ["--height", "844"]));
    assert!(args.contains(&"--breakpoints".to_string()));
}

#[test]
fn build_social_linkedin_tiktok_x_insta_facebook_args() {
    let li = build_linkedin_args(
        "rust",
        &LinkedinOptions {
            limit: Some(3),
            cookie_file: None,
            cdp_url: None,
            json: true,
        },
    );
    assert_eq!(li, vec!["linkedin", "rust", "--limit", "3", "--json"]);
    let tt = build_tiktok_args(
        "rust",
        &TiktokOptions {
            limit: Some(3),
            cookie_file: None,
            cdp_url: None,
            json: true,
        },
    );
    assert_eq!(tt, vec!["tiktok", "rust", "--limit", "3", "--json"]);
    let x = build_x_args(
        "rust",
        &XOptions {
            limit: Some(3),
            cookie_file: None,
            cdp_url: None,
            json: true,
        },
    );
    assert_eq!(x, vec!["x", "rust", "--limit", "3", "--json"]);
    let ig = build_insta_args(
        "rust",
        &InstaOptions {
            limit: Some(3),
            cookie_file: None,
            cdp_url: None,
            json: true,
        },
    );
    assert_eq!(ig, vec!["insta", "rust", "--limit", "3", "--json"]);
    let fb = build_facebook_args(
        "rust",
        &FacebookOptions {
            limit: Some(3),
            cookie_file: None,
            cdp_url: None,
            json: true,
        },
    );
    assert_eq!(fb, vec!["facebook", "rust", "--limit", "3", "--json"]);
}

#[test]
fn build_auth_analytics_sources_hook_markets_args() {
    assert_eq!(
        build_auth_args(&AuthOptions {
            action: "status".into(),
            provider: Some("gh".into()),
            json: true
        }),
        vec!["auth", "status", "gh", "--json"]
    );
    assert_eq!(
        build_analytics_args(&AnalyticsOptions {
            action: Some("top".into()),
            limit: Some(10),
            json: true
        }),
        vec!["analytics", "top", "--limit", "10", "--json"]
    );
    assert_eq!(
        build_sources_args(&SourcesOptions {
            action: "list".into(),
            arg: None,
            json: true
        }),
        vec!["config", "sources", "list", "--json"]
    );
    assert_eq!(
        build_hook_args(&HookOptions {
            action: "PreToolUse".into(),
            ide: Some("claude-code".into()),
            target: Some("ignored".into()),
            json: true
        }),
        vec!["hook", "PreToolUse", "--ide", "claude-code"]
    );
    assert_eq!(
        build_hook_args(&HookOptions {
            action: "SessionStart".into(),
            ide: None,
            target: Some("auto".into()),
            json: true
        }),
        vec!["hook", "SessionStart", "--ide", "auto"]
    );
    assert_eq!(
        build_markets_args(&MarketsOptions {
            query: Some("  AAPL ".into()),
            json: true
        }),
        vec!["markets", "AAPL", "--json"]
    );
}

#[test]
fn build_media_news_maps_intent_patents_books_args() {
    let media = build_media_args(
        "forest",
        &MediaOptions {
            kind: Some("photo".into()),
            sources: vec!["openverse".into()],
            license: Some("cc0".into()),
            category: Some("nature".into()),
            limit: Some(5),
            json: true,
        },
    );
    assert!(media.windows(2).any(|w| w == ["--license", "cc0"]));

    let news = build_news_args(
        Some("ai"),
        &NewsOptions {
            sources: vec!["hn".into()],
            feed_urls: vec!["https://ex.com/rss".into()],
            country: Some("US".into()),
            topic: Some("tech".into()),
            currency: Some("USD".into()),
            impact: Some("high".into()),
            local: true,
            limit: Some(5),
            json: true,
        },
    );
    assert!(
        news.windows(2)
            .any(|w| w == ["--feed", "https://ex.com/rss"])
    );
    assert!(news.contains(&"--local".to_string()));

    let maps = build_maps_args(
        Some("coffee"),
        &MapsOptions {
            city: Some("NYC".into()),
            lat: Some(40.7),
            lon: Some(-74.0),
            osm: Some(true),
            google: true,
            missing_website: true,
            preset: Some("cafe".into()),
            overpass_ql: None,
            limit: Some(5),
            cookie_file: None,
            cdp_url: None,
            json: true,
        },
    );
    assert!(maps.contains(&"--google".to_string()));
    assert!(maps.contains(&"--missing-website".to_string()));

    assert_eq!(
        build_intent_args(
            "sqlite",
            &IntentOptions {
                kind: Some("pain".into()),
                days: Some(30),
                limit: Some(5),
                json: true
            }
        ),
        vec![
            "intent", "sqlite", "--kind", "pain", "--days", "30", "--limit", "5", "--json"
        ]
    );
    assert_eq!(
        build_patents_args(
            "lidar",
            &PatentsOptions {
                limit: Some(5),
                json: true
            }
        ),
        vec!["patents", "lidar", "--limit", "5", "--json"]
    );
    let books = build_books_args(
        "rust",
        &BooksOptions {
            sources: vec!["openlibrary".into()],
            open_access_only: Some(true),
            extract: true,
            download: Some(PathBuf::from("b.pdf")),
            limit: Some(3),
            json: true,
        },
    );
    assert!(
        books
            .windows(2)
            .any(|w| w == ["--open-access-only", "true"])
    );
    assert!(books.contains(&"--extract".to_string()));
}

#[test]
fn build_reddit_youtube_doomscroll_args() {
    let r = build_reddit_args(
        "rust",
        &RedditOptions {
            subreddit: Some("rust".into()),
            thread: true,
            post: false,
            user_posts: false,
            user_comments: false,
            sort: Some("top".into()),
            time: Some("week".into()),
            limit: Some(5),
            oauth_token: None,
            cookie_file: None,
            cdp_url: None,
            json: true,
        },
    );
    assert!(r.windows(2).any(|w| w == ["--subreddit", "rust"]));
    assert!(r.contains(&"--thread".to_string()));

    let yt = build_youtube_args(
        "rust",
        &YoutubeOptions {
            transcript: true,
            rss: true,
            list_tracks: true,
            stt_sidecar: false,
            media_sidecar: false,
            lang: Some("en".into()),
            quote: Some("async".into()),
            limit: Some(3),
            json: true,
        },
    );
    assert!(yt.contains(&"--transcript".to_string()));
    assert!(yt.windows(2).any(|w| w == ["--lang", "en"]));

    let ds = build_doomscroll_args(
        "  ai  ",
        &DoomscrollOptions {
            platforms: vec!["hn".into(), "reddit".into()],
            limit: Some(10),
            cookie_file: None,
            cdp_url: None,
            json: true,
        },
    );
    assert_eq!(
        ds,
        vec![
            "doomscroll",
            "ai",
            "--platform",
            "hn,reddit",
            "--limit",
            "10",
            "--json"
        ]
    );
}

// ---------------------------------------------------------------------------
// 4. ErrorEnvelope parse / recovery / retryable classification
// ---------------------------------------------------------------------------

#[test]
fn is_retryable_error_code_matches_all_canonical_retryable_codes() {
    for code in RETRYABLE_ERROR_CODES {
        assert!(is_retryable_error_code(code), "{code} should be retryable");
        assert!(is_retryable_error_code(&code.to_lowercase()));
        assert!(is_retryable_error_code(&format!("  {code}  ")));
    }
}

#[test]
fn is_retryable_error_code_rejects_all_non_retryable_and_unknown_codes() {
    for code in NON_RETRYABLE_ERROR_CODES {
        assert!(
            !is_retryable_error_code(code),
            "{code} should not be retryable"
        );
    }
    assert!(!is_retryable_error_code("TOTALLY_UNKNOWN_CODE"));
    assert!(!is_retryable_error_code(""));
}

#[test]
fn error_envelope_parses_canonical_nested_json() {
    let raw = r#"{
        "error": {
            "code": "INVALID_FLAG",
            "message": "unknown flag --limti",
            "retryable": false,
            "did_you_mean": ["--limit"],
            "retry_example": "bs search rust --limit 5",
            "hint": "Replace --limti with --limit.",
            "field": "--limti"
        },
        "exit_code": 2
    }"#;
    let env = ErrorEnvelope::parse_from_output(raw).expect("parses nested");
    assert_eq!(env.code.as_deref(), Some("INVALID_FLAG"));
    assert_eq!(env.error, "INVALID_FLAG");
    assert!(!env.is_retryable());
    assert_eq!(
        env.did_you_mean.as_deref(),
        Some(&["--limit".to_string()][..])
    );
    assert_eq!(env.example, "bs search rust --limit 5");
    assert_eq!(env.field.as_deref(), Some("--limti"));
    assert_eq!(env.exit_code, Some(2));
}

#[test]
fn error_envelope_parses_legacy_flat_json_and_normalizes_hint() {
    let raw = r#"{
        "error": "RATE_LIMITED",
        "why": "",
        "suggestion": "",
        "hint": "Back off and retry.",
        "message": "429 from upstream",
        "retry_example": "bs search rust"
    }"#;
    let env = ErrorEnvelope::parse_from_output(raw).expect("parses flat");
    assert!(env.is_retryable());
    assert_eq!(env.suggestion, "Back off and retry.");
    assert_eq!(env.why, "429 from upstream");
    assert_eq!(env.example, "bs search rust");
}

#[test]
fn error_envelope_parses_trailing_json_after_noise() {
    let raw = "WARN starting up\nDEBUG connecting\n{\"error\":\"UPSTREAM_TIMEOUT\",\"why\":\"slow\",\"suggestion\":\"retry\",\"example\":\"bs search q\"}\n";
    let env = ErrorEnvelope::parse_from_output(raw).expect("parses trailing");
    assert_eq!(env.error, "UPSTREAM_TIMEOUT");
    assert!(env.is_retryable());
}

#[test]
fn error_envelope_returns_none_for_plain_text() {
    assert!(ErrorEnvelope::parse_from_output("just a plain error message").is_none());
    assert!(ErrorEnvelope::parse_from_output("").is_none());
}

#[test]
fn error_envelope_explicit_retryable_flag_overrides_code_table() {
    let env = ErrorEnvelope {
        error: "RATE_LIMITED".into(),
        why: String::new(),
        suggestion: String::new(),
        example: String::new(),
        code: Some("RATE_LIMITED".into()),
        message: None,
        retryable: Some(false),
        did_you_mean: None,
        retry_example: None,
        hint: None,
        expected_schema: None,
        field: None,
        exit_code: None,
    };
    assert!(!env.is_retryable());
}

#[test]
fn unsafe_windows_batch_shim_envelope_is_non_retryable() {
    let env = ErrorEnvelope::unsafe_windows_batch_shim(Path::new(r"C:\tools\bs.cmd"));
    assert_eq!(env.code.as_deref(), Some(UNSAFE_WINDOWS_BATCH_SHIM_CODE));
    assert!(!env.is_retryable());
    assert!(env.why.contains("CVE-2024-27980"));
    assert_eq!(env.field.as_deref(), Some("binary"));
}

#[test]
fn is_unsafe_windows_batch_shim_detects_cmd_and_bat_case_insensitively() {
    assert!(is_unsafe_windows_batch_shim(Path::new("bs.cmd")));
    assert!(is_unsafe_windows_batch_shim(Path::new("BS.BAT")));
    assert!(!is_unsafe_windows_batch_shim(Path::new("bs.exe")));
    assert!(!is_unsafe_windows_batch_shim(Path::new("bs")));
}

// ---------------------------------------------------------------------------
// 5. RuntimeAssetsStatus deserialization edge cases
// ---------------------------------------------------------------------------

#[test]
fn runtime_assets_status_deserializes_healthy_with_null_last_error() {
    let raw = r#"{
        "ready": true,
        "version": "1.2.3",
        "bytes": 4096,
        "cache_dir": "/tmp/bs-cache",
        "compact_extract_ready": true,
        "static_embed_ready": true,
        "last_error": null
    }"#;
    let status: RuntimeAssetsStatus = serde_json::from_str(raw).expect("deserializes");
    assert!(status.ready);
    assert_eq!(status.version, "1.2.3");
    assert_eq!(status.bytes, 4096);
    assert!(status.compact_extract_ready);
    assert!(status.static_embed_ready);
    assert!(status.last_error.is_none());
}

#[test]
fn runtime_assets_status_deserializes_with_error_string() {
    let raw = r#"{
        "ready": false,
        "version": "",
        "bytes": 0,
        "cache_dir": "C:\\cache",
        "compact_extract_ready": false,
        "static_embed_ready": false,
        "last_error": "checksum mismatch"
    }"#;
    let status: RuntimeAssetsStatus = serde_json::from_str(raw).expect("deserializes");
    assert!(!status.ready);
    assert_eq!(status.bytes, 0);
    assert_eq!(status.last_error.as_deref(), Some("checksum mismatch"));
}

#[test]
fn runtime_assets_status_rejects_missing_last_error_key() {
    let raw = r#"{
        "ready": true,
        "version": "1.0.0",
        "bytes": 100,
        "cache_dir": "/tmp",
        "compact_extract_ready": true,
        "static_embed_ready": true
    }"#;
    assert!(serde_json::from_str::<RuntimeAssetsStatus>(raw).is_err());
}

#[test]
fn runtime_assets_status_round_trips_serde_json() {
    let status = RuntimeAssetsStatus {
        ready: true,
        version: "0.5.0".into(),
        bytes: 123_456,
        cache_dir: "/var/cache/bs".into(),
        compact_extract_ready: true,
        static_embed_ready: false,
        last_error: Some("partial".into()),
    };
    let json = serde_json::to_string(&status).expect("serialize");
    let decoded: RuntimeAssetsStatus = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(decoded, status);
}

#[test]
fn runtime_assets_status_rejects_wrong_type_for_bytes() {
    let raw = r#"{
        "ready": true,
        "version": "1.0.0",
        "bytes": "not-a-number",
        "cache_dir": "/tmp",
        "compact_extract_ready": true,
        "static_embed_ready": true,
        "last_error": null
    }"#;
    assert!(serde_json::from_str::<RuntimeAssetsStatus>(raw).is_err());
}

#[test]
fn schema_version_and_binary_name_for_os_are_valid() {
    assert_eq!(SCHEMA_VERSION, "1.0.0");
    assert_eq!(binary_name_for_os(true), "bs.exe");
    assert_eq!(binary_name_for_os(false), "bs");
}

#[test]
fn build_markets_args_blank_query_omitted() {
    assert_eq!(
        build_markets_args(&MarketsOptions {
            query: Some("   ".into()),
            json: false
        }),
        vec!["markets"]
    );
}

#[test]
fn build_maps_args_omits_blank_query() {
    assert_eq!(
        build_maps_args(Some("  "), &MapsOptions::default()),
        vec!["maps"]
    );
}

#[test]
fn build_legal_args_omits_blank_query() {
    assert_eq!(
        build_legal_args(Some(""), &LegalOptions::default()),
        vec!["legal"]
    );
}

#[test]
fn build_vuln_args_omits_blank_query() {
    assert_eq!(
        build_vuln_args(Some("  "), &VulnOptions::default()),
        vec!["vuln"]
    );
}

#[test]
fn build_safety_args_omits_blank_query() {
    assert_eq!(
        build_safety_args("   ", &SafetyOptions::default()),
        vec!["safety"]
    );
}

#[test]
fn default_options_produce_minimal_subcommand_only() {
    assert_eq!(build_jobs_args(&JobsOptions::default()), vec!["jobs"]);
    assert_eq!(build_local_args(&LocalOptions::default()), vec!["local"]);
    assert_eq!(build_pkg_args(&PkgOptions::default()), vec!["pkg"]);
    assert_eq!(build_ui_args(&UiOptions::default()), vec!["ui"]);
    assert_eq!(build_fonts_args(&FontsOptions::default()), vec!["fonts"]);
    assert_eq!(build_apis_args(&ApisOptions::default()), vec!["apis"]);
    assert_eq!(build_free_args(&FreeOptions::default()), vec!["free"]);
    assert_eq!(build_design_args(&DesignOptions::default()), vec!["design"]);
    assert_eq!(
        build_analytics_args(&AnalyticsOptions::default()),
        vec!["analytics"]
    );
    assert_eq!(
        build_markets_args(&MarketsOptions::default()),
        vec!["markets"]
    );
}

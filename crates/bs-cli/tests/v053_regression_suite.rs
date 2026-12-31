//! Comprehensive `v0.5.3` regression, security, and self-test suite.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use bs_core::overlay::{
    CustomSourceAuthMode, CustomSourceFormat, CustomSourceMethod, CustomSourceSpec,
};
use bs_crawl::drill::{
    MAX_DRILL_DEPTH, drill_preflight, drill_sparsity_warnings, merge_drill_fields,
    record_drill_error,
};
use bs_crawl::{detect_pagination_links, is_pagination_control};
use bs_extract::tables::{
    ExtractedTable, TableSourceKind, extract_tables, table_to_csv, table_to_markdown,
};
use bs_search::rrf::engine_family;
use bs_social::youtube::{HeatMarker, extract_video_id};
use bs_social::{parse_podcast_rss, parse_srt, parse_webvtt, top_replayed_peaks};

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root")
}

#[test]
fn sources_toml_packs_are_valid_unique_zero_key_and_290_total() {
    let dir = repo_root().join("sources");
    let mut total = 0usize;
    let mut global_ids = HashSet::new();
    let mut pack_count = 0usize;

    for entry in std::fs::read_dir(&dir).expect("read sources dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("toml") {
            continue;
        }
        if path.file_name().and_then(|s| s.to_str()) == Some("pack_manifest.toml") {
            continue;
        }
        pack_count += 1;
        let raw = std::fs::read_to_string(&path).expect("read toml");
        let val: toml::Value = toml::from_str(&raw).unwrap_or_else(|e| {
            panic!("invalid TOML in {}: {e}", path.display());
        });
        let sources = val
            .get("sources")
            .and_then(toml::Value::as_array)
            .expect("sources array");
        let mut file_urls = HashSet::new();
        for s in sources {
            total += 1;
            let id = s.get("id").and_then(toml::Value::as_str).expect("id");
            assert!(
                global_ids.insert(id.to_string()),
                "duplicate source id '{id}' in {}",
                path.display()
            );
            let auth = s.get("auth").and_then(toml::Value::as_str).unwrap_or("");
            assert_eq!(auth, "none", "source '{id}' must be zero-key (auth = none)");
            let url = s.get("url").and_then(toml::Value::as_str).unwrap_or("");
            assert!(
                url.starts_with("https://") || url.starts_with("http://"),
                "source '{id}' has non-HTTP url '{url}'"
            );
            assert!(
                file_urls.insert(url.to_string()),
                "duplicate URL '{url}' inside {}",
                path.display()
            );
            if id == "ecb-eur-usd" {
                assert_eq!(s.get("kind").and_then(toml::Value::as_str), Some("fx"));
            }
            if id == "spamhaus-edrop" {
                assert_eq!(s.get("format").and_then(toml::Value::as_str), Some("json"));
            }
            if id == "schneier-security-rss" {
                assert_eq!(s.get("format").and_then(toml::Value::as_str), Some("atom"));
            }
        }
    }
    assert_eq!(pack_count, 12);
    assert_eq!(total, 290);
}

#[test]
fn byo_presets_catalog_has_exact_100_api_key_entries_and_aligned_auth() {
    let raw = std::fs::read_to_string(repo_root().join("catalog/byo_presets.json"))
        .expect("byo_presets.json");
    let count = bs_cli::sources_cli::validate_byo_preset_catalog(&raw).expect("valid catalog");
    assert_eq!(count, 100);

    let val: serde_json::Value = serde_json::from_str(&raw).expect("json");
    let presets = val["presets"].as_array().expect("presets array");
    let allowed_auth = [
        "bearer",
        "header",
        "basic",
        "query_param",
        "cookie",
        "api_key_body",
        "api_key_path",
    ];
    for p in presets {
        let auth = p["auth"].as_str().unwrap();
        assert!(
            allowed_auth.contains(&auth),
            "unexpected auth mode '{auth}' on {}",
            p["id"]
        );
    }

    let bls = presets.iter().find(|p| p["id"] == "bls").expect("bls");
    assert_eq!(bls["auth"], "api_key_body");
    assert_eq!(bls["auth_field"], "registrationkey");
}

#[test]
fn validate_byo_preset_catalog_rejects_invalid_entries() {
    let zero_key = r#"{"presets":[{"id":"bad","auth":"none","auth_ref":"source:bad","url":"https://a.com","docs_url":"https://a.com/d"}]}"#;
    assert!(bs_cli::sources_cli::validate_byo_preset_catalog(zero_key).is_err());

    let dup = r#"{"presets":[{"id":"x","auth":"bearer","auth_ref":"source:x","url":"https://a.com","docs_url":"https://a.com/d"},{"id":"x","auth":"bearer","auth_ref":"source:x","url":"https://a.com","docs_url":"https://a.com/d"}]}"#;
    assert!(bs_cli::sources_cli::validate_byo_preset_catalog(dup).is_err());

    let http_url = r#"{"presets":[{"id":"h","auth":"bearer","auth_ref":"source:h","url":"http://a.com","docs_url":"https://a.com/d"}]}"#;
    assert!(bs_cli::sources_cli::validate_byo_preset_catalog(http_url).is_err());

    let no_ref = r#"{"presets":[{"id":"r","auth":"bearer","auth_ref":"","url":"https://a.com","docs_url":"https://a.com/d"}]}"#;
    assert!(bs_cli::sources_cli::validate_byo_preset_catalog(no_ref).is_err());
}

#[test]
fn custom_source_auth_modes_and_content_type_roundtrip() {
    for (mode, token) in [
        (CustomSourceAuthMode::ApiKeyBody, "api_key_body"),
        (CustomSourceAuthMode::ApiKeyPath, "api_key_path"),
    ] {
        assert_eq!(mode.as_str(), token);
        let spec = CustomSourceSpec {
            id: "test-mode".to_string(),
            method: CustomSourceMethod::Post,
            content_type: Some("application/x-www-form-urlencoded".to_string()),
            auth: mode,
            param_name: Some("api_key".to_string()),
            format: CustomSourceFormat::Json,
            ..CustomSourceSpec::default()
        };
        let s = serde_json::to_string(&spec).expect("serialize");
        assert!(s.contains(token));
        assert!(s.contains("application/x-www-form-urlencoded"));
        let back: CustomSourceSpec = serde_json::from_str(&s).expect("deserialize");
        assert_eq!(back.auth, mode);
        assert_eq!(
            back.content_type.as_deref(),
            Some("application/x-www-form-urlencoded")
        );
    }
}

#[test]
fn tables_csv_neutralizes_formulas_and_markdown_escapes_newlines_and_pipes() {
    let table = ExtractedTable {
        kind: TableSourceKind::HtmlTable,
        headers: vec!["Col\nA|B".to_string(), "Val".to_string()],
        rows: vec![
            BTreeMap::from([
                ("Col\nA|B".to_string(), "=SUM(A1:A2)".to_string()),
                ("Val".to_string(), "+1".to_string()),
            ]),
            BTreeMap::from([
                ("Col\nA|B".to_string(), "  @cmd".to_string()),
                ("Val".to_string(), "x\ny|z".to_string()),
            ]),
        ],
        warnings: vec![],
    };
    let csv = table_to_csv(&table);
    assert!(csv.contains("'=SUM(A1:A2)"));
    assert!(csv.contains("'+1"));
    assert!(csv.contains("'  @cmd"));

    let md = table_to_markdown(&table);
    assert!(md.contains("Col A\\|B"));
    assert!(md.contains("x y\\|z"));

    let html = "<table><tr><th>Item</th><th>Cost</th></tr><tr><td>A</td><td>$5</td></tr><tr><td>B</td><td>$9</td></tr></table>";
    let parsed = extract_tables(html, Some("https://example.com/"));
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].rows.len(), 2);
}

#[test]
fn drill_and_multilingual_pagination_edge_cases() {
    assert_eq!(MAX_DRILL_DEPTH, 2);
    let mut rows = vec![
        BTreeMap::from([("url".to_string(), "https://example.com/1".to_string())]),
        BTreeMap::from([("url".to_string(), "https://example.com/2".to_string())]),
        BTreeMap::from([("url".to_string(), String::new())]),
        BTreeMap::from([("url".to_string(), "https://example.com/4".to_string())]),
    ];
    let pre = drill_preflight(&rows, "url");
    assert_eq!(pre.linked_rows, 3);
    assert_eq!(pre.total_rows, 4);
    merge_drill_fields(
        &mut rows[0],
        1,
        &BTreeMap::from([("sku".to_string(), "A1".to_string())]),
    );
    merge_drill_fields(
        &mut rows[0],
        2,
        &BTreeMap::from([("mfg".to_string(), "Acme".to_string())]),
    );
    record_drill_error(&mut rows[1], 1, "404");
    assert_eq!(rows[0]["detail:sku"], "A1");
    assert_eq!(rows[0]["detail2:mfg"], "Acme");
    assert_eq!(rows[1]["detail:_error"], "404");
    let warnings = drill_sparsity_warnings(&rows);
    assert!(warnings.iter().any(|w| w.contains("detail:sku")));

    // UTF-8 multi-byte characters right before pagination links must never panic.
    let html = format!(
        "<div class=\"carousel\"><a href=\"/slide-2\">Next</a></div><p>{}</p><nav><a\nhref=\"/p2\">अगला</a><a href=\"/p3\">次へ</a><a href=\"/p4\">Siguiente</a></nav>",
        "日本語テスト".repeat(20)
    );
    let visited = HashSet::from(["https://example.com/p1".to_string()]);
    let links = detect_pagination_links(&html, "https://example.com/p1", &visited);
    assert!(links.contains(&"https://example.com/p2".to_string()));
    assert!(links.contains(&"https://example.com/p3".to_string()));
    assert!(links.contains(&"https://example.com/p4".to_string()));
    assert!(!links.contains(&"https://example.com/slide-2".to_string()));
    assert!(!is_pagination_control("Next.js docs", "nav.docs"));
}

#[test]
fn new_search_engines_have_distinct_rrf_families() {
    let families = [
        engine_family("marginalia"),
        engine_family("archive_org"),
        engine_family("stackexchange"),
        engine_family("wikidata"),
        engine_family("openlibrary"),
        engine_family("wikipedia"),
    ];
    let unique: HashSet<_> = families.iter().copied().collect();
    assert_eq!(unique.len(), families.len());
}

#[test]
fn youtube_and_media_helpers_handle_commas_vtt_rss_and_peaks() {
    let srt = "1\n00:00:01,500 --> 00:00:04,000\nHello, world! 1,000 tests.\n";
    let segs = parse_srt(srt);
    assert_eq!(segs.len(), 1);
    assert_eq!(segs[0].text, "Hello, world! 1,000 tests.");

    let vtt =
        "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nOne\n\n00:00:02.000 --> 00:00:03.000\nOne two\n";
    let vsegs = parse_webvtt(vtt);
    assert_eq!(vsegs.len(), 1);
    assert_eq!(vsegs[0].text, "One two");

    let rss = r#"<rss><channel><item><title>Show 1</title><podcast:transcript url="https://example.com/1.vtt" type="text/vtt" /></item></channel></rss>"#;
    let eps = parse_podcast_rss(rss);
    assert_eq!(eps.len(), 1);
    assert_eq!(eps[0].transcript_urls[0].0, "https://example.com/1.vtt");

    let peaks = top_replayed_peaks(
        "Jk3uu-eTrvA",
        &[
            HeatMarker {
                start_millis: 10_000,
                duration_millis: 5_000,
                intensity_score: 0.4,
            },
            HeatMarker {
                start_millis: 30_000,
                duration_millis: 5_000,
                intensity_score: 0.95,
            },
        ],
        1,
    );
    assert_eq!(peaks.len(), 1);
    assert!(peaks[0].url.ends_with("&t=30s"));
    assert_eq!(
        extract_video_id("https://youtube.com/shorts/Jk3uu-eTrvA?si=abc"),
        Some("Jk3uu-eTrvA".to_string())
    );
}

#[test]
fn assets_bs_features_png_is_valid_1960x1101() {
    let bytes = std::fs::read(repo_root().join("assets/bs-features.png")).expect("png exists");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    assert_eq!((w, h), (1960, 1101));
}

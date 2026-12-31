#![forbid(unsafe_code)]
//! Pure safe Rust SDK for invoking Beast Search (`bs`).
//!
//! Provides binary auto-resolution (`bs` / `bs.exe`), typed builders for core
//! commands plus config and read-only `runtime_assets_status` helpers, self-healing error
//! envelope parsing, pluggable lifecycle hooks, and SSRF-safe webhook helpers
//! backed by `bs_core::ssrf`.

pub mod client;
pub mod hooks;
pub mod types;

pub use client::{
    BS_BIN_ENV, BeastClient, CommandRunner, DEFAULT_MAX_STDOUT_BYTES, DEFAULT_TIMEOUT,
    RawProcessOutput, StdProcessRunner, binary_name_for_os, build_academia_exchanges_args,
    build_academia_scholarships_args, build_academia_tests_args, build_academia_uni_args,
    build_academia_visa_args, build_analytics_args, build_apis_args, build_audit_args,
    build_auth_args, build_batch_args, build_books_args, build_colors_args, build_communities_args,
    build_crawl_args, build_dataset_args, build_deals_args, build_design_args, build_docs_args,
    build_doomscroll_args, build_extract_args, build_facebook_args, build_fetch_args,
    build_fonts_args, build_free_args, build_git_args, build_hook_args, build_hunter_args,
    build_insta_args, build_intent_args, build_investors_args, build_jobs_args, build_legal_args,
    build_linkedin_args, build_local_args, build_map_args, build_maps_args, build_markets_args,
    build_mcp_search_args, build_media_args, build_music_args, build_news_args, build_papers_args,
    build_patents_args, build_pkg_args, build_prospects_args, build_reddit_args,
    build_research_args, build_safety_args, build_search_args, build_search_batch_args,
    build_shop_args, build_site_check_args, build_skill_search_args, build_sources_args,
    build_sponsors_args, build_startups_args, build_tiktok_args, build_ui_args, build_visas_args,
    build_vuln_args, build_watch_page_args, build_watch_price_args, build_watch_status_args,
    build_x_args, build_youtube_args, default_cache_dirs, is_unsafe_windows_batch_shim,
    list_cache_candidates, resolve_binary, resolve_binary_with, resolve_invocation,
    resolve_invocation_with, validate_binary_path,
};
pub use hooks::{
    DryRunTransport, HookEvent, RecordedWebhookPost, SdkHook, WebhookHook, WebhookTransport,
    post_webhook_json, validate_webhook_url,
};
pub use types::{
    AcademiaExchangesOptions, AcademiaScholarshipsOptions, AcademiaTestsOptions,
    AcademiaUniOptions, AcademiaVisaOptions, AnalyticsOptions, ApisOptions, AuditOptions,
    AuthOptions, BatchOptions, BeastSdkError, BooksOptions, ColorsOptions, CommandRequest,
    CommandResponse, CommunitiesOptions, CrawlOptions, DatasetOptions, DealsOptions, DesignOptions,
    DocsOptions, DoomscrollOptions, ErrorBody, ErrorEnvelope, ExtractOptions, FacebookOptions,
    FetchOptions, FontsOptions, FreeOptions, GitOptions, HookOptions, HunterOptions, InstaOptions,
    IntentOptions, InvestorsOptions, JobsOptions, LegalOptions, LinkedinOptions, LocalOptions,
    MapOptions, MapsOptions, MarketsOptions, MediaOptions, MusicOptions, NON_RETRYABLE_ERROR_CODES,
    NewsOptions, PapersOptions, PatentsOptions, PkgOptions, ProspectsOptions,
    RETRYABLE_ERROR_CODES, RedditOptions, ResearchOptions, RuntimeAssetsStatus, SCHEMA_VERSION,
    SafetyOptions, SearchBatchOptions, SearchOptions, ShopOptions, SiteCheckOptions,
    SkillSearchOptions, SourcesOptions, SponsorsOptions, StartupsOptions, StructuredErrorEnvelope,
    TiktokOptions, UNSAFE_WINDOWS_BATCH_SHIM_CODE, UiOptions, VisasOptions, VulnOptions,
    WatchPageOptions, WatchPriceOptions, WatchStatusOptions, XOptions, YoutubeOptions,
    is_retryable_error_code,
};

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use super::*;

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bs-sdk-{label}-{nanos}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    struct MockRunner {
        captured: Mutex<Vec<CommandRequest>>,
        response: Mutex<RawProcessOutput>,
    }

    impl MockRunner {
        fn new(stdout: &str, stderr: &str, exit_code: i32) -> Self {
            Self {
                captured: Mutex::new(Vec::new()),
                response: Mutex::new(RawProcessOutput {
                    stdout: stdout.to_string(),
                    stderr: stderr.to_string(),
                    exit_code,
                    elapsed_ms: 12,
                }),
            }
        }

        fn last_request(&self) -> CommandRequest {
            self.captured
                .lock()
                .expect("lock")
                .last()
                .expect("at least one request")
                .clone()
        }
    }

    impl CommandRunner for MockRunner {
        fn run(
            &self,
            _binary: &Path,
            req: &CommandRequest,
        ) -> Result<RawProcessOutput, BeastSdkError> {
            self.captured.lock().expect("lock").push(req.clone());
            Ok(self.response.lock().expect("lock").clone())
        }
    }

    struct OrderHook {
        label: &'static str,
        events: Arc<Mutex<Vec<String>>>,
        abort_before: bool,
    }

    impl SdkHook for OrderHook {
        fn name(&self) -> &str {
            self.label
        }

        fn before_call(&self, req: &CommandRequest) -> Result<(), String> {
            self.events
                .lock()
                .expect("lock")
                .push(format!("{}:before:{}", self.label, req.command));
            if self.abort_before {
                return Err("blocked by policy".to_string());
            }
            Ok(())
        }

        fn after_call(&self, req: &CommandRequest, res: &CommandResponse) {
            self.events.lock().expect("lock").push(format!(
                "{}:after:{}:{}",
                self.label, req.command, res.exit_code
            ));
        }

        fn on_error(&self, req: &CommandRequest, _err: &BeastSdkError) {
            self.events
                .lock()
                .expect("lock")
                .push(format!("{}:error:{}", self.label, req.command));
        }
    }

    #[test]
    fn binary_resolution_respects_os_and_precedence() {
        assert_eq!(binary_name_for_os(true), "bs.exe");
        assert_eq!(binary_name_for_os(false), "bs");

        let root = make_temp_dir("resolve");
        let explicit_dir = root.join("explicit");
        let env_dir = root.join("env");
        let path_dir = root.join("path");
        let cache_dir = root.join("cache");
        for d in [&explicit_dir, &env_dir, &path_dir, &cache_dir] {
            fs::create_dir_all(d).expect("mkdir");
        }

        let win_explicit = explicit_dir.join("bs.exe");
        let win_env = env_dir.join("bs.exe");
        let unix_path = path_dir.join("bs");
        let unix_cache = cache_dir.join("bs");
        for f in [&win_explicit, &win_env, &unix_path, &unix_cache] {
            fs::write(f, b"stub").expect("write stub");
        }

        // Explicit wins over env, PATH, and cache.
        let found = resolve_binary_with(
            Some(&win_explicit),
            Some(win_env.to_str().expect("utf8")),
            Some(&OsString::from(&path_dir)),
            std::slice::from_ref(&cache_dir),
            true,
        )
        .expect("explicit resolves");
        assert_eq!(found, win_explicit);

        // Env wins over PATH and cache.
        let found = resolve_binary_with(
            None,
            Some(win_env.to_str().expect("utf8")),
            Some(&OsString::from(&path_dir)),
            std::slice::from_ref(&cache_dir),
            true,
        )
        .expect("env resolves");
        assert_eq!(found, win_env);

        // Unix PATH resolves `bs`.
        let found = resolve_binary_with(
            None,
            None,
            Some(&OsString::from(&path_dir)),
            std::slice::from_ref(&cache_dir),
            false,
        )
        .expect("path resolves");
        assert_eq!(found, unix_path);

        // Cache fallback works when PATH is empty.
        let found =
            resolve_binary_with(None, None, None, &[cache_dir], false).expect("cache resolves");
        assert_eq!(found, unix_cache);

        // Missing binary reports searched paths.
        let err = resolve_binary_with(Some(&root.join("missing.exe")), None, None, &[], true)
            .expect_err("should fail");
        assert!(matches!(err, BeastSdkError::BinaryNotFound { .. }));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn typed_builders_emit_expected_args() {
        assert_eq!(
            build_search_args(
                "rust async",
                &SearchOptions {
                    limit: Some(5),
                    json: true
                }
            ),
            vec!["search", "rust async", "--limit", "5", "--json"]
        );
        assert_eq!(
            build_fetch_args(
                "https://example.com",
                &FetchOptions {
                    format: Some("md".into()),
                    outline: true,
                    json: true,
                    ..FetchOptions::default()
                }
            ),
            vec![
                "fetch",
                "https://example.com",
                "--format",
                "md",
                "--outline",
                "--json"
            ]
        );
        assert_eq!(
            build_extract_args(&ExtractOptions::new("get", "https://example.com", "out.md")),
            vec!["extract", "get", "https://example.com", "out.md"]
        );
        assert_eq!(
            build_docs_args(
                "tokio",
                &DocsOptions {
                    query: Some("select".into()),
                    ecosystem: Some("docsrs".into()),
                    limit: Some(4),
                    json: true,
                    ..DocsOptions::default()
                }
            ),
            vec![
                "docs",
                "tokio",
                "--query",
                "select",
                "--ecosystem",
                "docsrs",
                "--limit",
                "4",
                "--json"
            ]
        );
        assert_eq!(
            build_research_args(
                "wasm",
                &ResearchOptions {
                    depth: Some(2),
                    no_academic: true,
                    json: true,
                    ..ResearchOptions::default()
                }
            ),
            vec![
                "research",
                "wasm",
                "--depth",
                "2",
                "--no-academic",
                "--json"
            ]
        );
        assert_eq!(
            build_jobs_args(&JobsOptions {
                query: Some("rust".into()),
                remote: true,
                ats_only: true,
                json: true,
                ..JobsOptions::default()
            }),
            vec!["jobs", "rust", "--remote", "--ats-only", "--json"]
        );
        assert_eq!(
            build_papers_args(
                "transformers",
                &PapersOptions {
                    sources: vec!["arxiv".into(), "openalex".into()],
                    limit: Some(3),
                    json: true,
                }
            ),
            vec![
                "papers",
                "transformers",
                "--source",
                "arxiv,openalex",
                "--limit",
                "3",
                "--json"
            ]
        );
        assert_eq!(
            build_audit_args(
                "https://example.com",
                &AuditOptions {
                    cro: true,
                    json: true,
                    ..AuditOptions::default()
                }
            ),
            vec!["audit", "https://example.com", "--cro", "--json"]
        );
        assert_eq!(
            build_hunter_args(
                Some("octocat"),
                &HunterOptions {
                    handle: true,
                    json: true,
                    ..HunterOptions::default()
                }
            ),
            vec!["hunter", "octocat", "--handle", "--json"]
        );
        assert_eq!(
            build_local_args(&LocalOptions {
                query: Some("needle".into()),
                sessions: true,
                mode: Some("bm25".into()),
                json: true,
                ..LocalOptions::default()
            }),
            vec!["local", "needle", "--sessions", "--mode", "bm25", "--json"]
        );
        assert_eq!(
            build_colors_args(&ColorsOptions {
                action: "contrast".into(),
                a: Some("#000000".into()),
                b: Some("#ffffff".into()),
                json: true,
                ..ColorsOptions::new("contrast")
            }),
            vec!["colors", "contrast", "#000000", "#ffffff", "--json"]
        );
        assert_eq!(
            build_pkg_args(&PkgOptions {
                name: Some("serde".into()),
                ecosystem: Some("crates".into()),
                advisories: Some(true),
                json: true,
                ..PkgOptions::default()
            }),
            vec![
                "pkg",
                "serde",
                "--ecosystem",
                "crates",
                "--advisories",
                "true",
                "--json"
            ]
        );
        assert_eq!(
            build_git_args(&GitOptions {
                target: "owner/repo".into(),
                diagram: true,
                json: true,
                ..GitOptions::new("owner/repo")
            }),
            vec!["git", "owner/repo", "--diagram", "--json"]
        );
    }

    #[test]
    fn hooks_execute_in_order_and_handle_errors_and_aborts() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let runner = Arc::new(MockRunner::new(r#"{"hits":[]}"#, "", 0));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>)
            .with_timeout(Duration::from_secs(10))
            .with_hook(Arc::new(OrderHook {
                label: "h1",
                events: Arc::clone(&events),
                abort_before: false,
            }))
            .with_hook(Arc::new(OrderHook {
                label: "h2",
                events: Arc::clone(&events),
                abort_before: false,
            }));

        let res = client
            .search(
                "rust",
                &SearchOptions {
                    limit: Some(2),
                    json: true,
                },
            )
            .expect("search succeeds");
        assert_eq!(res.json, Some(serde_json::json!({"hits": []})));
        assert_eq!(runner.last_request().timeout_ms, Some(10_000));
        assert_eq!(
            *events.lock().expect("lock"),
            vec![
                "h1:before:search",
                "h2:before:search",
                "h1:after:search:0",
                "h2:after:search:0"
            ]
        );

        // Abort in before_call prevents runner invocation and notifies on_error.
        let abort_events = Arc::new(Mutex::new(Vec::new()));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::new(MockRunner::new("", "", 0)))
            .with_hook(Arc::new(OrderHook {
                label: "gate",
                events: Arc::clone(&abort_events),
                abort_before: true,
            }));
        let err = client
            .search("rust", &SearchOptions::default())
            .expect_err("should abort");
        assert!(matches!(err, BeastSdkError::HookAborted { .. }));
        assert_eq!(
            *abort_events.lock().expect("lock"),
            vec!["gate:before:search", "gate:error:search"]
        );
    }

    #[test]
    fn self_healing_error_envelope_is_decoded_on_failure() {
        let stderr = r#"{"error":"unknown config key","why":"unknown config key 'foo'","suggestion":"Use one of: mode, tools, allow_local_roots.","example":"bs config set mode lean"}"#;
        let events = Arc::new(Mutex::new(Vec::new()));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::new(MockRunner::new("", stderr, 2)))
            .with_hook(Arc::new(OrderHook {
                label: "obs",
                events: Arc::clone(&events),
                abort_before: false,
            }));

        let err = client.config_set("foo", "bar").expect_err("should fail");
        let env = err.envelope().expect("envelope parsed");
        assert_eq!(env.error, "unknown config key");
        assert_eq!(env.example, "bs config set mode lean");
        assert_eq!(
            *events.lock().expect("lock"),
            vec!["obs:before:config", "obs:error:config"]
        );
    }

    #[test]
    fn config_and_runtime_assets_status_work_offline() {
        let healthy_json = r#"{
            "ready": true,
            "version": "0.5.0",
            "bytes": 123456,
            "cache_dir": "/cache/beast-search/assets",
            "compact_extract_ready": true,
            "static_embed_ready": true,
            "last_error": null
        }"#;
        let runner = Arc::new(MockRunner::new(healthy_json, "", 0));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>);

        let status = client.runtime_assets_status().expect("status parsed");
        assert_eq!(runner.last_request().args, vec!["status", "--json"]);
        assert!(status.ready);
        assert_eq!(status.version, "0.5.0");
        assert_eq!(status.bytes, 123_456);
        assert_eq!(status.cache_dir, "/cache/beast-search/assets");
        assert!(status.compact_extract_ready);
        assert!(status.static_embed_ready);
        assert_eq!(status.last_error, None);

        // Missing/unfetched state with error message.
        let degraded_json = r#"{
            "ready": false,
            "version": "",
            "bytes": 0,
            "cache_dir": "/cache/beast-search/assets",
            "compact_extract_ready": false,
            "static_embed_ready": false,
            "last_error": "checksum mismatch"
        }"#;
        let degraded_client = BeastClient::from_binary("bs")
            .with_runner(Arc::new(MockRunner::new(degraded_json, "", 0)));
        let degraded = degraded_client
            .runtime_assets_status()
            .expect("degraded status parsed");
        assert!(!degraded.ready);
        assert_eq!(degraded.version, "");
        assert_eq!(degraded.bytes, 0);
        assert_eq!(degraded.last_error.as_deref(), Some("checksum mismatch"));

        // Schema enforces additionalProperties: false.
        let extra_field_json = r#"{
            "ready": false,
            "version": "",
            "bytes": 0,
            "cache_dir": "/cache",
            "compact_extract_ready": false,
            "static_embed_ready": false,
            "last_error": null,
            "unexpected": true
        }"#;
        let bad_client = BeastClient::from_binary("bs").with_runner(Arc::new(MockRunner::new(
            extra_field_json,
            "",
            0,
        )));
        let err = bad_client
            .runtime_assets_status()
            .expect_err("must reject unknown field");
        assert!(matches!(err, BeastSdkError::InvalidResponse(_)));
        assert!(!err.is_retryable());

        // Basic config helpers still work.
        let _ = client.config_get("mcp_mode").expect("get");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "get", "mcp_mode"]
        );

        let _ = client.config_set("mcp_mode", "discover").expect("set");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "set", "mcp_mode", "discover"]
        );

        let _ = client.config_reset().expect("reset");
        assert_eq!(runner.last_request().args, vec!["config", "reset"]);
    }

    #[test]
    fn ssrf_webhook_blocks_internal_urls_and_allows_public_dry_run() {
        for bad in [
            "http://127.0.0.1/hook",
            "http://localhost:8080/hook",
            "http://169.254.169.254/latest/meta-data/",
            "http://10.0.0.1/internal",
            "http://192.168.1.10/hook",
            "http://[::1]/hook",
            "http://[::ffff:127.0.0.1]/hook",
            "file:///etc/passwd",
        ] {
            let err = validate_webhook_url(bad).expect_err("must block SSRF URL");
            assert!(
                matches!(err, BeastSdkError::SsrfBlocked { .. }),
                "{bad} returned {err:?}"
            );
            assert!(
                WebhookHook::dry_run(bad).is_err(),
                "WebhookHook::dry_run must reject {bad}"
            );
        }

        let (hook, transport) =
            WebhookHook::dry_run("https://example.com/webhooks/beast").expect("public URL ok");
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::new(MockRunner::new(r#"{"ok":true}"#, "", 0)))
            .with_hook(Arc::new(hook));

        client
            .search(
                "tokio",
                &SearchOptions {
                    limit: Some(1),
                    json: true,
                },
            )
            .expect("ok");

        let posts = transport.recorded();
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].url, "https://example.com/webhooks/beast");
        let payload: HookEvent =
            serde_json::from_str(&posts[0].body).expect("valid HookEvent JSON");
        assert_eq!(payload.schema_version, SCHEMA_VERSION);
        assert_eq!(payload.event, "after_call");
        assert_eq!(payload.command, "search");
        assert_eq!(payload.exit_code, Some(0));
    }

    #[test]
    fn wave_d_and_e_builders_emit_expected_args() {
        assert_eq!(
            build_academia_uni_args(
                "MIT,ETH Zurich",
                &AcademiaUniOptions {
                    country: Some("US".into()),
                    compare: true,
                    limit: Some(5),
                    json: true,
                }
            ),
            vec![
                "academia",
                "uni",
                "MIT,ETH Zurich",
                "--country",
                "US",
                "--compare",
                "--limit",
                "5",
                "--json"
            ]
        );
        assert_eq!(
            build_academia_scholarships_args(&AcademiaScholarshipsOptions {
                query: Some("CS".into()),
                country: Some("DE".into()),
                level: Some("masters".into()),
                ics: Some(PathBuf::from("sch.ics")),
                limit: Some(10),
                json: true,
            }),
            vec![
                "academia",
                "scholarships",
                "CS",
                "--country",
                "DE",
                "--level",
                "masters",
                "--ics",
                "sch.ics",
                "--limit",
                "10",
                "--json"
            ]
        );
        assert_eq!(
            build_academia_tests_args(&AcademiaTestsOptions {
                query: Some("GRE".into()),
                country: Some("US".into()),
                live_dates: true,
                limit: Some(3),
                json: true,
            }),
            vec![
                "academia",
                "tests",
                "GRE",
                "--country",
                "US",
                "--live-dates",
                "--limit",
                "3",
                "--json"
            ]
        );
        assert_eq!(
            build_academia_visa_args(&AcademiaVisaOptions {
                country: Some("GB".into()),
                json: true,
            }),
            vec!["academia", "visa", "--country", "GB", "--json"]
        );
        assert_eq!(
            build_academia_exchanges_args(&AcademiaExchangesOptions {
                query: Some("erasmus".into()),
                region: Some("EU".into()),
                level: Some("ug".into()),
                registries: true,
                json: true,
            }),
            vec![
                "academia",
                "exchanges",
                "erasmus",
                "--region",
                "EU",
                "--level",
                "ug",
                "--registries",
                "--json"
            ]
        );
        assert_eq!(
            build_startups_args(
                "ai infra",
                &StartupsOptions {
                    mode: Some("sponsors".into()),
                    batch: Some("W24".into()),
                    country: Some("US".into()),
                    program_type: Some("grant".into()),
                    open_only: true,
                    equity_free: true,
                    ics: Some(PathBuf::from("grants.ics")),
                    limit: Some(8),
                    json: true,
                }
            ),
            vec![
                "startups",
                "ai infra",
                "--mode",
                "sponsors",
                "--batch",
                "W24",
                "--country",
                "US",
                "--type",
                "grant",
                "--open-only",
                "--equity-free",
                "--ics",
                "grants.ics",
                "--limit",
                "8",
                "--json"
            ]
        );
        assert_eq!(
            build_communities_args(
                "rust",
                &CommunitiesOptions {
                    platforms: vec!["discord".into(), "reddit".into()],
                    persona: Some("developer".into()),
                    limit: Some(15),
                    json: true,
                }
            ),
            vec![
                "communities",
                "rust",
                "--platform",
                "discord,reddit",
                "--persona",
                "developer",
                "--limit",
                "15",
                "--json"
            ]
        );
        assert_eq!(
            build_music_args(
                "ambient",
                &MusicOptions {
                    kind: Some("track".into()),
                    source: Some("musicbrainz".into()),
                    artist: Some("brian eno".into()),
                    limit: Some(5),
                    json: true,
                    ..Default::default()
                }
            ),
            vec![
                "music",
                "ambient",
                "--kind",
                "track",
                "--source",
                "musicbrainz",
                "--artist",
                "brian eno",
                "--limit",
                "5",
                "--json"
            ]
        );
        assert_eq!(
            build_music_args(
                "thunder",
                &MusicOptions {
                    kind: Some("sfx".into()),
                    source: Some("openverse".into()),
                    license_type: Some("commercial".into()),
                    audio_source: Some("freesound".into()),
                    limit: Some(5),
                    json: true,
                    ..Default::default()
                }
            ),
            vec![
                "music",
                "thunder",
                "--kind",
                "sfx",
                "--source",
                "openverse",
                "--license-type",
                "commercial",
                "--audio-source",
                "freesound",
                "--limit",
                "5",
                "--json"
            ]
        );
        assert_eq!(
            build_investors_args(
                "climate",
                &InvestorsOptions {
                    stage: Some("seed".into()),
                    sector: Some("energy".into()),
                    geo: Some("US".into()),
                    limit: Some(10),
                    json: true,
                }
            ),
            vec![
                "investors",
                "climate",
                "--stage",
                "seed",
                "--sector",
                "energy",
                "--geo",
                "US",
                "--limit",
                "10",
                "--json"
            ]
        );
        assert_eq!(
            build_visas_args(
                "GB",
                &VisasOptions {
                    visa_type: Some("startup".into()),
                    live: true,
                    json: true,
                }
            ),
            vec![
                "visas",
                "--country",
                "GB",
                "--type",
                "startup",
                "--live",
                "--json"
            ]
        );
        assert_eq!(
            build_local_args(&LocalOptions {
                props: Some(PathBuf::from("a.bin")),
                all_drives: true,
                list_archive: Some(PathBuf::from("a.zip")),
                duplicates: true,
                scan: Some(PathBuf::from("a.bin")),
                check_scanners: true,
                git_status: Some(PathBuf::from(".")),
                json: true,
                ..Default::default()
            }),
            vec![
                "local",
                "--props",
                "a.bin",
                "--all-drives",
                "--list-archive",
                "a.zip",
                "--duplicates",
                "--scan",
                "a.bin",
                "--check-scanners",
                "--git-status",
                ".",
                "--json"
            ]
        );
        assert_eq!(
            build_sponsors_args(
                "tokio",
                &SponsorsOptions {
                    handle: Some("tokio-rs".into()),
                    url: Some("https://tokio.rs".into()),
                    limit: Some(12),
                    json: true,
                }
            ),
            vec![
                "sponsors",
                "tokio",
                "--handle",
                "tokio-rs",
                "--url",
                "https://tokio.rs",
                "--limit",
                "12",
                "--json"
            ]
        );
    }

    #[test]
    fn wave_d_config_sources_and_wave_e_error_envelope() {
        let runner = Arc::new(MockRunner::new(r#"{"hits":[]}"#, "", 0));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>);

        let _ = client.config_sources_list().expect("list");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "sources", "list"]
        );

        let _ = client.config_sources_init("news").expect("init");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "sources", "init", "news"]
        );

        let _ = client
            .config_sources_validate(Some("jobs"))
            .expect("validate");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "sources", "validate", "jobs"]
        );

        let _ = client
            .config_sources_import_opml(Path::new("feeds.opml"))
            .expect("import");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "sources", "import-opml", "feeds.opml"]
        );

        let _ = client
            .config_sources_export_opml(Path::new("out.opml"))
            .expect("export");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "sources", "export-opml", "out.opml"]
        );

        let nested_stderr = r#"{"error":{"code":"INVALID_FLAG","message":"unknown flag: --limt","retryable":false,"did_you_mean":["--limit"],"retry_example":"bs communities rust --limit 5","hint":"Did you mean '--limit'?"}}"#;
        let err_client = BeastClient::from_binary("bs").with_runner(Arc::new(MockRunner::new(
            "",
            nested_stderr,
            2,
        )));
        let err = err_client
            .communities("rust", &CommunitiesOptions::default())
            .expect_err("should fail");
        let env = err.envelope().expect("nested envelope parsed");
        assert_eq!(env.code.as_deref(), Some("INVALID_FLAG"));
        assert_eq!(env.message.as_deref(), Some("unknown flag: --limt"));
        assert_eq!(env.retryable, Some(false));
        assert_eq!(env.did_you_mean, Some(vec!["--limit".to_string()]));
        assert_eq!(
            env.retry_example.as_deref(),
            Some("bs communities rust --limit 5")
        );
        assert_eq!(env.hint.as_deref(), Some("Did you mean '--limit'?"));
    }

    #[test]
    fn builds_shop_and_deals_args() {
        let runner = Arc::new(MockRunner::new("{}", "", 0));
        let client = BeastClient::from_binary("bs").with_runner(runner.clone());

        let _ = client
            .shop(
                "3017620422003",
                &ShopOptions {
                    kind: Some("barcode".into()),
                    country: Some("FR".into()),
                    currency: Some("EUR".into()),
                    limit: Some(5),
                    json: true,
                },
            )
            .expect("shop");
        assert_eq!(
            runner.last_request().args,
            vec![
                "shop",
                "3017620422003",
                "--kind",
                "barcode",
                "--country",
                "FR",
                "--currency",
                "EUR",
                "--limit",
                "5",
                "--json"
            ]
        );

        let _ = client
            .deals(
                Some("laptop"),
                &DealsOptions {
                    category: Some("tech".into()),
                    region: Some("US".into()),
                    limit: Some(8),
                    json: true,
                },
            )
            .expect("deals");
        assert_eq!(
            runner.last_request().args,
            vec![
                "deals",
                "laptop",
                "--category",
                "tech",
                "--region",
                "US",
                "--limit",
                "8",
                "--json"
            ]
        );

        let _ = client
            .deals(
                None,
                &DealsOptions {
                    category: Some("games".into()),
                    region: None,
                    limit: Some(5),
                    json: false,
                },
            )
            .expect("deals no query");
        assert_eq!(
            runner.last_request().args,
            vec!["deals", "--category", "games", "--limit", "5"]
        );
    }

    #[test]
    fn builds_v030_prospects_legal_safety_watch_args() {
        let runner = Arc::new(MockRunner::new("{}", "", 0));
        let client = BeastClient::from_binary("bs").with_runner(runner.clone());

        let _ = client
            .prospects(
                "devtools",
                &ProspectsOptions {
                    mode: Some("b2b".into()),
                    sources: vec!["hn".into(), "github".into()],
                    ats_slugs: vec!["stripe".into()],
                    app_id: Some("12345".into()),
                    country: Some("us".into()),
                    limit: Some(15),
                    json: true,
                },
            )
            .expect("prospects");
        assert_eq!(
            runner.last_request().args,
            vec![
                "prospects",
                "devtools",
                "--mode",
                "b2b",
                "--source",
                "hn,github",
                "--ats",
                "stripe",
                "--app-id",
                "12345",
                "--country",
                "us",
                "--limit",
                "15",
                "--json"
            ]
        );

        let _ = client
            .legal(
                Some("privacy"),
                &LegalOptions {
                    country: Some("eu".into()),
                    kind: Some("regulation".into()),
                    limit: Some(10),
                    list_sources: false,
                    json: true,
                },
            )
            .expect("legal");
        assert_eq!(
            runner.last_request().args,
            vec![
                "legal",
                "privacy",
                "--country",
                "eu",
                "--kind",
                "regulation",
                "--limit",
                "10",
                "--json"
            ]
        );

        let _ = client
            .legal(
                None,
                &LegalOptions {
                    country: Some("us".into()),
                    list_sources: true,
                    json: true,
                    ..Default::default()
                },
            )
            .expect("legal list sources");
        assert_eq!(
            runner.last_request().args,
            vec!["legal", "--country", "us", "--list-sources", "--json"]
        );

        let _ = client
            .safety(
                "honda civic",
                &SafetyOptions {
                    category: Some("vehicle-recall".into()),
                    year: Some(2022),
                    limit: Some(8),
                    json: true,
                    ..Default::default()
                },
            )
            .expect("safety");
        assert_eq!(
            runner.last_request().args,
            vec![
                "safety",
                "honda civic",
                "--category",
                "vehicle-recall",
                "--year",
                "2022",
                "--limit",
                "8",
                "--json"
            ]
        );

        let _ = client
            .watch_status(&WatchStatusOptions {
                state_file: Some(PathBuf::from("watch.json")),
                json: true,
            })
            .expect("watch_status");
        assert_eq!(
            runner.last_request().args,
            vec!["watch", "status", "--state-file", "watch.json", "--json"]
        );

        let _ = client
            .watch_price(
                "sku-1",
                &WatchPriceOptions {
                    price_cents: 1999,
                    currency: Some("USD".into()),
                    stock: Some("in_stock".into()),
                    url: Some("https://example.com/p".into()),
                    state_file: Some(PathBuf::from("watch.json")),
                    json: true,
                },
            )
            .expect("watch_price");
        assert_eq!(
            runner.last_request().args,
            vec![
                "watch",
                "price",
                "sku-1",
                "--price-cents",
                "1999",
                "--currency",
                "USD",
                "--stock",
                "in_stock",
                "--url",
                "https://example.com/p",
                "--state-file",
                "watch.json",
                "--json"
            ]
        );

        let _ = client
            .watch_page(
                "changelog",
                &WatchPageOptions {
                    url: Some("https://example.com/changelog".into()),
                    body: None,
                    state_file: Some(PathBuf::from("watch.json")),
                    json: true,
                },
            )
            .expect("watch_page");
        assert_eq!(
            runner.last_request().args,
            vec![
                "watch",
                "page",
                "changelog",
                "--url",
                "https://example.com/changelog",
                "--state-file",
                "watch.json",
                "--json"
            ]
        );
    }

    #[test]
    fn extract_uses_json_body_flag_not_json() {
        let mut opts = ExtractOptions::new("post", "https://example.com/api", "out.json");
        opts.json_body = Some(r#"{"hello":"world"}"#.into());
        let args = build_extract_args(&opts);
        assert_eq!(
            args,
            vec![
                "extract",
                "post",
                "https://example.com/api",
                "out.json",
                "--json-body",
                r#"{"hello":"world"}"#
            ]
        );
        assert!(!args.iter().any(|a| a == "--json"));

        // Verify execute() does not mistakenly treat --json-body as --json stdout mode.
        let runner = Arc::new(MockRunner::new("plain text output", "", 0));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>);
        let res = client.extract(&opts).expect("extract succeeds");
        assert!(res.json.is_none());
    }

    #[test]
    fn windows_batch_shims_are_refused_everywhere() {
        for shim in ["bs.cmd", "bs.bat", "BS.CMD", "bs.BaT", r"C:\bin\bs.cmd"] {
            assert!(
                is_unsafe_windows_batch_shim(Path::new(shim)),
                "expected shim detection for {shim}"
            );
        }
        for safe in ["bs", "bs.exe", "BS.EXE", "/usr/local/bin/bs", "bs.sh"] {
            assert!(
                !is_unsafe_windows_batch_shim(Path::new(safe)),
                "expected safe binary for {safe}"
            );
        }

        // Explicit shim path refused immediately.
        let err = resolve_binary_with(Some(Path::new("bs.cmd")), None, None, &[], true)
            .expect_err("explicit .cmd must fail");
        assert!(matches!(err, BeastSdkError::UnsafeWindowsBatchShim { .. }));
        let env = err.envelope().expect("shim envelope");
        assert_eq!(env.code.as_deref(), Some(UNSAFE_WINDOWS_BATCH_SHIM_CODE));
        assert_eq!(env.retryable, Some(false));
        assert_eq!(env.field.as_deref(), Some("binary"));
        assert!(env.why.contains("CVE-2024-27980"));
        assert!(!err.is_retryable());

        // BS_BIN env shim path refused immediately.
        let err = resolve_binary_with(None, Some("C:/tools/bs.bat"), None, &[], true)
            .expect_err("env .bat must fail");
        assert!(matches!(err, BeastSdkError::UnsafeWindowsBatchShim { .. }));

        // PATH containing only bs.cmd returns UNSAFE_WINDOWS_BATCH_SHIM.
        let root = make_temp_dir("shim-path");
        let shim_dir = root.join("shim");
        let real_dir = root.join("real");
        fs::create_dir_all(&shim_dir).expect("mkdir shim");
        fs::create_dir_all(&real_dir).expect("mkdir real");
        fs::write(shim_dir.join("bs.cmd"), b"@echo off\r\n").expect("write shim");

        let err = resolve_binary_with(None, None, Some(shim_dir.as_os_str()), &[], true)
            .expect_err("PATH-only shim must fail");
        assert!(matches!(err, BeastSdkError::UnsafeWindowsBatchShim { .. }));

        // If a native bs.exe exists later in PATH, prefer it over an earlier shim.
        let real_exe = real_dir.join("bs.exe");
        fs::write(&real_exe, b"mz").expect("write exe");
        let joined = std::env::join_paths([&shim_dir, &real_dir]).expect("join paths");
        let found = resolve_binary_with(None, None, Some(&joined), &[], true)
            .expect("native exe preferred over shim");
        assert_eq!(found, real_exe);

        // Cache dir containing only bs.bat returns UNSAFE_WINDOWS_BATCH_SHIM on Windows.
        let cache_dir = root.join("cache");
        fs::create_dir_all(&cache_dir).expect("mkdir cache");
        fs::write(cache_dir.join("bs.bat"), b"@echo off\r\n").expect("write bat");
        let err = resolve_binary_with(None, None, None, &[cache_dir], true)
            .expect_err("cache .bat must fail");
        assert!(matches!(err, BeastSdkError::UnsafeWindowsBatchShim { .. }));

        // BeastClient::execute refuses .cmd binary and triggers on_error hooks.
        let events = Arc::new(Mutex::new(Vec::new()));
        let client = BeastClient::from_binary("bs.cmd")
            .with_runner(Arc::new(MockRunner::new("{}", "", 0)))
            .with_hook(Arc::new(OrderHook {
                label: "sec",
                events: Arc::clone(&events),
                abort_before: false,
            }));
        let err = client
            .search("rust", &SearchOptions::default())
            .expect_err("execute must refuse shim");
        assert!(matches!(err, BeastSdkError::UnsafeWindowsBatchShim { .. }));
        assert_eq!(*events.lock().expect("lock"), vec!["sec:error:search"]);

        // StdProcessRunner::run also refuses .bat directly.
        let runner_err = StdProcessRunner
            .run(
                Path::new("bs.bat"),
                &CommandRequest::new("search", vec!["search".into()]),
            )
            .expect_err("runner must refuse shim");
        assert!(matches!(
            runner_err,
            BeastSdkError::UnsafeWindowsBatchShim { .. }
        ));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn semver_cache_scan_prefers_highest_stable_version() {
        let root = make_temp_dir("semver-cache");
        let versions = [
            "v0.4.9",
            "v0.4.10",
            "v0.5.0-alpha.2",
            "v0.5.0-rc.1",
            "v0.5.0-rc.10",
            "v0.5.0",
            "v0.10.0",
            "not-a-version",
            "v1.2",
            "v1.2.3-",
        ];
        for v in versions {
            let dir = root.join(v);
            fs::create_dir_all(&dir).expect("mkdir version");
            fs::write(dir.join("bs"), b"bin").expect("write bin");
        }
        fs::write(root.join("bs"), b"direct").expect("write direct");

        let candidates = list_cache_candidates(&root, "bs");
        let labels: Vec<String> = candidates
            .iter()
            .map(|p| {
                p.strip_prefix(&root)
                    .expect("prefix")
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(
            labels,
            vec![
                "v0.10.0/bs",
                "v0.5.0/bs",
                "v0.5.0-rc.10/bs",
                "v0.5.0-rc.1/bs",
                "v0.5.0-alpha.2/bs",
                "v0.4.10/bs",
                "v0.4.9/bs",
                "bs",
            ]
        );

        let resolved = resolve_binary_with(None, None, None, std::slice::from_ref(&root), false)
            .expect("resolves highest semver");
        assert_eq!(resolved, root.join("v0.10.0").join("bs"));

        // Removing v0.10.0 selects stable v0.5.0 ahead of v0.5.0-rc.10.
        let _ = fs::remove_dir_all(root.join("v0.10.0"));
        let resolved = resolve_binary_with(None, None, None, std::slice::from_ref(&root), false)
            .expect("resolves stable v0.5.0");
        assert_eq!(resolved, root.join("v0.5.0").join("bs"));

        // Uppercase V prefix also sorts numerically.
        let v1 = root.join("V1.0.0");
        fs::create_dir_all(&v1).expect("mkdir V1.0.0");
        fs::write(v1.join("bs"), b"v1").expect("write v1");
        let resolved = resolve_binary_with(None, None, None, std::slice::from_ref(&root), false)
            .expect("resolves V1.0.0");
        assert_eq!(resolved, v1.join("bs"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn error_envelope_v050_nested_flat_hint_schema_and_self_heal_matrix() {
        // 1. All 5 retryable codes x 2 (nested + flat) = 10 cases.
        let mut checked_cases = 0usize;
        for code in RETRYABLE_ERROR_CODES {
            assert!(is_retryable_error_code(code), "{code} must be retryable");
            let nested = serde_json::json!({
                "error": {
                    "code": code,
                    "message": format!("failure for {code}"),
                    "retryable": true,
                    "hint": format!("Retry {code} with backoff."),
                    "expected_schema": { "type": "object", "required": ["query"] },
                    "field": "query",
                    "retry_example": "bs search rust --json"
                },
                "exit_code": 1
            })
            .to_string();
            let env = ErrorEnvelope::parse_from_output(&nested).expect("nested retryable");
            assert_eq!(env.code.as_deref(), Some(*code));
            assert!(env.is_retryable());
            assert_eq!(env.suggestion, format!("Retry {code} with backoff."));
            assert_eq!(env.field.as_deref(), Some("query"));
            assert_eq!(env.exit_code, Some(1));
            assert_eq!(
                env.expected_schema,
                Some(serde_json::json!({ "type": "object", "required": ["query"] }))
            );
            checked_cases += 1;

            // Legacy flat envelope with hint (no suggestion) propagates hint -> suggestion.
            let flat = serde_json::json!({
                "error": code,
                "why": format!("legacy {code}"),
                "hint": format!("Fallback hint for {code}"),
                "retry_example": "bs search rust --limit 3"
            })
            .to_string();
            let env_flat = ErrorEnvelope::parse_from_output(&flat).expect("flat retryable");
            assert_eq!(env_flat.error, *code);
            assert_eq!(env_flat.suggestion, format!("Fallback hint for {code}"));
            assert_eq!(env_flat.example, "bs search rust --limit 3");
            assert!(env_flat.is_retryable());
            checked_cases += 1;
        }

        // 2. All 19 non-retryable codes x 3 (nested, noisy trailing JSON, legacy flat) = 57 cases.
        for code in NON_RETRYABLE_ERROR_CODES {
            assert!(
                !is_retryable_error_code(code),
                "{code} must be non-retryable"
            );
            let nested = serde_json::json!({
                "error": {
                    "code": code,
                    "message": format!("non-retryable {code}"),
                    "retryable": false,
                    "hint": format!("Fix input for {code}."),
                    "field": "limit"
                },
                "exit_code": 2
            })
            .to_string();
            let env = ErrorEnvelope::parse_from_output(&nested).expect("nested non-retryable");
            assert_eq!(env.code.as_deref(), Some(*code));
            assert!(!env.is_retryable());
            assert_eq!(env.field.as_deref(), Some("limit"));
            assert_eq!(env.exit_code, Some(2));
            checked_cases += 1;

            // Noisy log lines followed by trailing JSON envelope.
            let noisy = format!("WARN starting bs\nINFO attempting action\n{nested}\n");
            let env_noisy =
                ErrorEnvelope::parse_from_output(&noisy).expect("trailing JSON recovery");
            assert_eq!(env_noisy.code.as_deref(), Some(*code));
            assert!(!env_noisy.is_retryable());
            checked_cases += 1;

            // Legacy flat envelope with hint and expected_schema, omitting suggestion.
            let flat = serde_json::json!({
                "error": code,
                "why": format!("flat {code}"),
                "hint": format!("Stop retrying {code}."),
                "expected_schema": { "type": "object" },
                "field": "url"
            })
            .to_string();
            let env_flat = ErrorEnvelope::parse_from_output(&flat).expect("flat non-retryable");
            assert_eq!(env_flat.suggestion, format!("Stop retrying {code}."));
            assert_eq!(env_flat.field.as_deref(), Some("url"));
            assert_eq!(
                env_flat.expected_schema,
                Some(serde_json::json!({ "type": "object" }))
            );
            assert!(!env_flat.is_retryable());
            checked_cases += 1;
        }

        // 3. Explicit unknown code fails closed to non-retryable (+1 case -> 68 total).
        assert!(!is_retryable_error_code("SOMETHING_NEW_UNKNOWN"));
        let unknown_flat =
            r#"{"error":"SOMETHING_NEW_UNKNOWN","why":"mystery","hint":"Check docs."}"#;
        let unknown_env = ErrorEnvelope::parse_from_output(unknown_flat).expect("unknown flat");
        assert!(!unknown_env.is_retryable());
        assert_eq!(unknown_env.suggestion, "Check docs.");
        checked_cases += 1;

        assert!(
            checked_cases >= 68,
            "expected 68+ self-heal cases, got {checked_cases}"
        );

        // 4. BeastSdkError::is_retryable classification.
        let retryable_err = BeastSdkError::WebhookFailed {
            url: "https://example.com/hook".into(),
            status: Some(429),
            message: "rate limited".into(),
        };
        assert!(retryable_err.is_retryable());
        let fatal_webhook = BeastSdkError::WebhookFailed {
            url: "https://example.com/hook".into(),
            status: Some(400),
            message: "bad request".into(),
        };
        assert!(!fatal_webhook.is_retryable());
        let timed_out_io =
            BeastSdkError::Io(std::io::Error::new(std::io::ErrorKind::TimedOut, "timeout"));
        assert!(timed_out_io.is_retryable());
        assert!(!BeastSdkError::InvalidConfig("bad".into()).is_retryable());
    }

    #[test]
    fn v050_parity_wrappers_emit_expected_args() {
        let runner = Arc::new(MockRunner::new("{}", "", 0));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>);

        let _ = client
            .search_batch(
                &["rust async".into(), "tokio runtime".into()],
                &SearchBatchOptions {
                    limit: Some(5),
                    json: true,
                },
            )
            .expect("search_batch");
        assert_eq!(
            runner.last_request().args,
            vec![
                "search-batch",
                "rust async",
                "tokio runtime",
                "--limit",
                "5",
                "--json"
            ]
        );

        let _ = client
            .crawl(
                "https://example.com",
                &CrawlOptions {
                    depth: Some(2),
                    max_pages: Some(20),
                    concurrency: Some(3),
                    out: Some(PathBuf::from("crawl.jsonl")),
                    format: Some("jsonl".into()),
                    crawldir: Some(PathBuf::from(".crawl")),
                    robots: true,
                    allowed_domains: vec!["example.com".into()],
                    css_selector: Some("main".into()),
                    json: true,
                },
            )
            .expect("crawl");
        assert_eq!(
            runner.last_request().args,
            vec![
                "crawl",
                "https://example.com",
                "--depth",
                "2",
                "--max-pages",
                "20",
                "--concurrency",
                "3",
                "--out",
                "crawl.jsonl",
                "--format",
                "jsonl",
                "--crawldir",
                ".crawl",
                "--robots",
                "--allowed-domain",
                "example.com",
                "--css-selector",
                "main",
                "--json"
            ]
        );

        let _ = client
            .map(
                "https://example.com",
                &MapOptions {
                    max_urls: Some(50),
                    no_links: true,
                    json: true,
                },
            )
            .expect("map");
        assert_eq!(
            runner.last_request().args,
            vec![
                "map",
                "https://example.com",
                "--max-urls",
                "50",
                "--no-links",
                "--json"
            ]
        );

        let _ = client
            .batch(
                "@jobs.json",
                &BatchOptions {
                    compact: true,
                    no_fallbacks: true,
                    json: true,
                },
            )
            .expect("batch");
        assert_eq!(
            runner.last_request().args,
            vec![
                "batch",
                "@jobs.json",
                "--compact",
                "--no-fallbacks",
                "--json"
            ]
        );

        let _ = client
            .dataset(
                "climate",
                &DatasetOptions {
                    sources: vec!["zenodo".into(), "owid".into()],
                    limit: Some(5),
                    preview: true,
                    json: true,
                },
            )
            .expect("dataset");
        assert_eq!(
            runner.last_request().args,
            vec![
                "dataset",
                "climate",
                "--source",
                "zenodo,owid",
                "--limit",
                "5",
                "--preview",
                "--json"
            ]
        );

        let _ = client
            .vuln(
                None,
                &VulnOptions {
                    sbom_file: Some(PathBuf::from("sbom.json")),
                    format: Some("sarif".into()),
                    limit: Some(15),
                    json: true,
                },
            )
            .expect("vuln");
        assert_eq!(
            runner.last_request().args,
            vec![
                "vuln",
                "--sbom-file",
                "sbom.json",
                "--format",
                "sarif",
                "--limit",
                "15",
                "--json"
            ]
        );

        let _ = client
            .site_check(
                "https://example.com",
                &SiteCheckOptions {
                    checks: vec!["headers".into(), "tls".into()],
                    json: true,
                },
            )
            .expect("site_check");
        assert_eq!(
            runner.last_request().args,
            vec![
                "site-check",
                "https://example.com",
                "--checks",
                "headers,tls",
                "--json"
            ]
        );

        let _ = client
            .ui(&UiOptions {
                query: Some("button".into()),
                framework: Some("react".into()),
                category: Some("inputs".into()),
                style: Some("minimal".into()),
                theme: Some("zinc".into()),
                cro: true,
                limit: Some(10),
                json: true,
            })
            .expect("ui");
        assert_eq!(
            runner.last_request().args,
            vec![
                "ui",
                "button",
                "--framework",
                "react",
                "--category",
                "inputs",
                "--style",
                "minimal",
                "--theme",
                "zinc",
                "--cro",
                "--limit",
                "10",
                "--json"
            ]
        );

        let _ = client
            .fonts(&FontsOptions {
                query: Some("inter".into()),
                category: Some("sans-serif".into()),
                source: Some("google-fonts".into()),
                pairing: Some("editorial".into()),
                fontsource: true,
                scale: true,
                hygiene: true,
                base_px: Some(16.0),
                ratio: Some("major-third".into()),
                min_vp: Some(390.0),
                max_vp: Some(1440.0),
                font_size: Some(16.0),
                line_height: Some(1.5),
                measure: Some(65),
                limit: Some(12),
                json: true,
            })
            .expect("fonts");
        assert_eq!(
            runner.last_request().args,
            vec![
                "fonts",
                "inter",
                "--category",
                "sans-serif",
                "--source",
                "google-fonts",
                "--pairing",
                "editorial",
                "--fontsource",
                "--scale",
                "--hygiene",
                "--base-px",
                "16",
                "--ratio",
                "major-third",
                "--min-vp",
                "390",
                "--max-vp",
                "1440",
                "--font-size",
                "16",
                "--line-height",
                "1.5",
                "--measure",
                "65",
                "--limit",
                "12",
                "--json"
            ]
        );

        let _ = client
            .apis(&ApisOptions {
                query: Some("weather".into()),
                category: Some("science".into()),
                no_auth: true,
                https: true,
                cors: Some("yes".into()),
                check: true,
                limit: Some(5),
                json: true,
            })
            .expect("apis");
        assert_eq!(
            runner.last_request().args,
            vec![
                "apis",
                "weather",
                "--category",
                "science",
                "--no-auth",
                "--https",
                "--cors",
                "yes",
                "--check",
                "--limit",
                "5",
                "--json"
            ]
        );

        let _ = client
            .free(&FreeOptions {
                query: Some("hosting".into()),
                category: Some("dev".into()),
                subcategory: Some("cloud".into()),
                stack: true,
                compare: true,
                limit: Some(8),
                json: true,
            })
            .expect("free");
        assert_eq!(
            runner.last_request().args,
            vec![
                "free",
                "hosting",
                "--category",
                "dev",
                "--subcategory",
                "cloud",
                "--stack",
                "--compare",
                "--limit",
                "8",
                "--json"
            ]
        );

        let _ = client
            .skill_search(
                "postgres",
                &SkillSearchOptions {
                    kind: Some("skill".into()),
                    pin: Some(PathBuf::from("pin.json")),
                    verify_pin: None,
                    limit: Some(5),
                    json: true,
                },
            )
            .expect("skill_search");
        assert_eq!(
            runner.last_request().args,
            vec![
                "skill-search",
                "postgres",
                "--kind",
                "skill",
                "--pin",
                "pin.json",
                "--limit",
                "5",
                "--json"
            ]
        );

        let _ = client
            .mcp_search(
                "postgres",
                &SkillSearchOptions {
                    kind: Some("mcp".into()),
                    pin: None,
                    verify_pin: Some(PathBuf::from("pin.json")),
                    limit: Some(4),
                    json: true,
                },
            )
            .expect("mcp_search");
        assert_eq!(
            runner.last_request().args,
            vec![
                "mcp-search",
                "postgres",
                "--kind",
                "mcp",
                "--verify-pin",
                "pin.json",
                "--limit",
                "4",
                "--json"
            ]
        );

        let _ = client
            .design(&DesignOptions {
                url: Some("https://example.com".into()),
                cdp_url: Some("http://127.0.0.1:9222".into()),
                width: Some(390),
                height: Some(844),
                lint: Some(PathBuf::from("DESIGN.md")),
                export: Some("dtcg".into()),
                patterns: Some("pricing".into()),
                breakpoints: true,
                json: true,
            })
            .expect("design");
        assert_eq!(
            runner.last_request().args,
            vec![
                "design",
                "https://example.com",
                "--cdp-url",
                "http://127.0.0.1:9222",
                "--width",
                "390",
                "--height",
                "844",
                "--lint",
                "DESIGN.md",
                "--export",
                "dtcg",
                "--patterns",
                "pricing",
                "--breakpoints",
                "--json"
            ]
        );

        let _ = client
            .linkedin(
                "rust engineer",
                &LinkedinOptions {
                    limit: Some(5),
                    cookie_file: Some(PathBuf::from("li.txt")),
                    cdp_url: None,
                    json: true,
                },
            )
            .expect("linkedin");
        assert_eq!(
            runner.last_request().args,
            vec![
                "linkedin",
                "rust engineer",
                "--limit",
                "5",
                "--cookie-file",
                "li.txt",
                "--json"
            ]
        );

        let _ = client
            .tiktok(
                "rust lang",
                &TiktokOptions {
                    limit: Some(6),
                    cookie_file: None,
                    cdp_url: Some("http://127.0.0.1:9222".into()),
                    json: true,
                },
            )
            .expect("tiktok");
        assert_eq!(
            runner.last_request().args,
            vec![
                "tiktok",
                "rust lang",
                "--limit",
                "6",
                "--cdp-url",
                "http://127.0.0.1:9222",
                "--json"
            ]
        );

        let _ = client
            .auth(&AuthOptions {
                action: "status".into(),
                provider: Some("github".into()),
                json: true,
            })
            .expect("auth");
        assert_eq!(
            runner.last_request().args,
            vec!["auth", "status", "github", "--json"]
        );

        let _ = client
            .analytics(&AnalyticsOptions {
                action: Some("summary".into()),
                limit: Some(20),
                json: true,
            })
            .expect("analytics");
        assert_eq!(
            runner.last_request().args,
            vec!["analytics", "summary", "--limit", "20", "--json"]
        );

        let _ = client
            .sources(&SourcesOptions {
                action: "validate".into(),
                arg: Some("news".into()),
                json: true,
            })
            .expect("sources");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "sources", "validate", "news", "--json"]
        );

        let _ = client
            .hook(&HookOptions {
                action: "PreToolUse".into(),
                ide: Some("antigravity".into()),
                target: None,
                json: true,
            })
            .expect("hook");
        assert_eq!(
            runner.last_request().args,
            vec!["hook", "PreToolUse", "--ide", "antigravity"]
        );

        let _ = client
            .markets(&MarketsOptions {
                query: Some("AAPL".into()),
                json: true,
            })
            .expect("markets");
        assert_eq!(
            runner.last_request().args,
            vec!["markets", "AAPL", "--json"]
        );
    }

    #[test]
    fn extract_lowercases_method_and_handles_json_body_s3() {
        let mut opts = ExtractOptions::new("POST", "https://example.com/api", "out.json");
        opts.json_body = Some(r#"{"a":1}"#.into());
        let args = build_extract_args(&opts);
        assert_eq!(
            args,
            vec![
                "extract",
                "post",
                "https://example.com/api",
                "out.json",
                "--json-body",
                r#"{"a":1}"#
            ]
        );
        assert!(!args.iter().any(|a| a == "--json"));
    }

    #[test]
    fn error_envelope_recovers_multiline_and_prefixed_trailing_json() {
        let pretty = "WARN: transient stderr noise\n{\n  \"error\": {\n    \"code\": \"INVALID_ARGS\",\n    \"message\": \"bad limit\",\n    \"retryable\": false,\n    \"hint\": \"Pass limit 0..=100.\",\n    \"expected_schema\": {\"type\": \"object\", \"required\": [\"action\"]},\n    \"field\": \"limit\"\n  },\n  \"exit_code\": 2\n}\n";
        let env = ErrorEnvelope::parse_from_output(pretty).expect("multiline trailing JSON");
        assert_eq!(env.code.as_deref(), Some("INVALID_ARGS"));
        assert_eq!(env.field.as_deref(), Some("limit"));
        assert_eq!(env.exit_code, Some(2));
        assert_eq!(env.suggestion, "Pass limit 0..=100.");
        assert_eq!(
            env.expected_schema,
            Some(serde_json::json!({"type": "object", "required": ["action"]}))
        );
        assert!(!env.is_retryable());

        let prefixed = "ERR: {\"error\":\"RATE_LIMITED\",\"why\":\"slow down\",\"hint\":\"Wait 1s.\"}\ntrailing text";
        let env_pref = ErrorEnvelope::parse_from_output(prefixed).expect("prefixed JSON");
        assert_eq!(env_pref.error, "RATE_LIMITED");
        assert_eq!(env_pref.suggestion, "Wait 1s.");
        assert!(env_pref.is_retryable());
    }

    #[test]
    fn runtime_assets_status_rejects_missing_required_field() {
        let incomplete_json = r#"{
            "ready": false,
            "version": "",
            "bytes": 0,
            "cache_dir": "/cache",
            "compact_extract_ready": false,
            "static_embed_ready": false
        }"#;
        let client = BeastClient::from_binary("bs").with_runner(Arc::new(MockRunner::new(
            incomplete_json,
            "",
            0,
        )));
        let err = client
            .runtime_assets_status()
            .expect_err("must reject missing last_error");
        assert!(matches!(err, BeastSdkError::InvalidResponse(_)));
    }

    #[test]
    fn social_and_discovery_domain_wrappers_and_s2_s5_parity() {
        let runner = Arc::new(MockRunner::new("{}", "", 0));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>);

        let _ = client
            .media(
                "forest",
                &MediaOptions {
                    kind: Some("image".into()),
                    sources: vec!["openverse".into(), "wikimedia".into()],
                    license: Some("cc0".into()),
                    category: Some("photograph".into()),
                    limit: Some(5),
                    json: true,
                },
            )
            .expect("media");
        assert_eq!(
            runner.last_request().args,
            vec![
                "media",
                "forest",
                "--kind",
                "image",
                "--source",
                "openverse,wikimedia",
                "--license",
                "cc0",
                "--category",
                "photograph",
                "--limit",
                "5",
                "--json"
            ]
        );

        // S5 parity: news forwards --topic.
        let _ = client
            .news(
                Some("rust"),
                &NewsOptions {
                    sources: vec!["hn".into(), "google".into()],
                    feed_urls: vec!["https://example.com/rss".into()],
                    country: Some("US".into()),
                    topic: Some("technology".into()),
                    currency: Some("USD".into()),
                    impact: Some("High".into()),
                    local: true,
                    limit: Some(10),
                    json: true,
                },
            )
            .expect("news");
        assert_eq!(
            runner.last_request().args,
            vec![
                "news",
                "rust",
                "--source",
                "hn,google",
                "--feed",
                "https://example.com/rss",
                "--country",
                "US",
                "--topic",
                "technology",
                "--currency",
                "USD",
                "--impact",
                "High",
                "--local",
                "--limit",
                "10",
                "--json"
            ]
        );

        let _ = client
            .maps(
                Some("coffee"),
                &MapsOptions {
                    city: Some("Berlin".into()),
                    lat: Some(52.52),
                    lon: Some(13.405),
                    osm: Some(true),
                    missing_website: true,
                    preset: Some("events-venues".into()),
                    limit: Some(8),
                    json: true,
                    ..Default::default()
                },
            )
            .expect("maps");
        assert_eq!(
            runner.last_request().args,
            vec![
                "maps",
                "coffee",
                "--city",
                "Berlin",
                "--lat",
                "52.52",
                "--lon",
                "13.405",
                "--osm",
                "true",
                "--missing-website",
                "--preset",
                "events-venues",
                "--limit",
                "8",
                "--json"
            ]
        );

        let _ = client
            .intent(
                "vector db",
                &IntentOptions {
                    kind: Some("alternative".into()),
                    days: Some(30),
                    limit: Some(10),
                    json: true,
                },
            )
            .expect("intent");
        assert_eq!(
            runner.last_request().args,
            vec![
                "intent",
                "vector db",
                "--kind",
                "alternative",
                "--days",
                "30",
                "--limit",
                "10",
                "--json"
            ]
        );

        let _ = client
            .patents(
                "solid state battery",
                &PatentsOptions {
                    limit: Some(5),
                    json: true,
                },
            )
            .expect("patents");
        assert_eq!(
            runner.last_request().args,
            vec!["patents", "solid state battery", "--limit", "5", "--json"]
        );

        let _ = client
            .books(
                "rust programming",
                &BooksOptions {
                    sources: vec!["openlibrary".into()],
                    open_access_only: Some(true),
                    extract: true,
                    download: Some(PathBuf::from("books")),
                    limit: Some(3),
                    json: true,
                },
            )
            .expect("books");
        assert_eq!(
            runner.last_request().args,
            vec![
                "books",
                "rust programming",
                "--source",
                "openlibrary",
                "--open-access-only",
                "true",
                "--extract",
                "--download",
                "books",
                "--limit",
                "3",
                "--json"
            ]
        );

        let _ = client
            .reddit(
                "tokio",
                &RedditOptions {
                    subreddit: Some("rust".into()),
                    thread: true,
                    sort: Some("top".into()),
                    time: Some("week".into()),
                    limit: Some(5),
                    json: true,
                    ..Default::default()
                },
            )
            .expect("reddit");
        assert_eq!(
            runner.last_request().args,
            vec![
                "reddit",
                "tokio",
                "--subreddit",
                "rust",
                "--thread",
                "--sort",
                "top",
                "--time",
                "week",
                "--limit",
                "5",
                "--json"
            ]
        );

        let _ = client
            .x(
                "rustlang",
                &XOptions {
                    limit: Some(5),
                    json: true,
                    ..Default::default()
                },
            )
            .expect("x");
        assert_eq!(
            runner.last_request().args,
            vec!["x", "rustlang", "--limit", "5", "--json"]
        );

        let _ = client
            .youtube(
                "dQw4w9WgXcQ",
                &YoutubeOptions {
                    transcript: true,
                    list_tracks: true,
                    lang: Some("en".into()),
                    quote: Some("rust".into()),
                    limit: Some(5),
                    json: true,
                    ..Default::default()
                },
            )
            .expect("youtube");
        assert_eq!(
            runner.last_request().args,
            vec![
                "youtube",
                "dQw4w9WgXcQ",
                "--transcript",
                "--list-tracks",
                "--lang",
                "en",
                "--quote",
                "rust",
                "--limit",
                "5",
                "--json"
            ]
        );

        let _ = client
            .insta(
                "architecture",
                &InstaOptions {
                    limit: Some(4),
                    json: true,
                    ..Default::default()
                },
            )
            .expect("insta");
        assert_eq!(
            runner.last_request().args,
            vec!["insta", "architecture", "--limit", "4", "--json"]
        );

        let _ = client
            .facebook(
                "rust meetup",
                &FacebookOptions {
                    limit: Some(4),
                    json: true,
                    ..Default::default()
                },
            )
            .expect("facebook");
        assert_eq!(
            runner.last_request().args,
            vec!["facebook", "rust meetup", "--limit", "4", "--json"]
        );

        // S2 parity: doomscroll rejects empty/whitespace topics.
        let err = client
            .doomscroll("   ", &DoomscrollOptions::default())
            .expect_err("empty doomscroll topic must fail");
        assert!(matches!(err, BeastSdkError::InvalidConfig(_)));

        let _ = client
            .doomscroll(
                "ai agents",
                &DoomscrollOptions {
                    platforms: vec!["reddit".into(), "hn".into()],
                    limit: Some(10),
                    json: true,
                    ..Default::default()
                },
            )
            .expect("doomscroll");
        assert_eq!(
            runner.last_request().args,
            vec![
                "doomscroll",
                "ai agents",
                "--platform",
                "reddit,hn",
                "--limit",
                "10",
                "--json"
            ]
        );
    }

    #[test]
    fn default_cache_dirs_prefers_userprofile_on_windows_and_probes_both() {
        let win_dirs = crate::client::default_cache_dirs_with(
            true,
            Some(PathBuf::from("C:\\msys-home")),
            Some(PathBuf::from("C:\\Users\\alice")),
            None,
        );
        assert_eq!(
            win_dirs[0],
            PathBuf::from("C:\\Users\\alice")
                .join(".cache")
                .join("beast-search")
        );
        assert!(
            win_dirs.contains(
                &PathBuf::from("C:\\msys-home")
                    .join(".cache")
                    .join("beast-search")
            )
        );

        let unix_dirs = crate::client::default_cache_dirs_with(
            false,
            Some(PathBuf::from("/home/alice")),
            Some(PathBuf::from("/alt/alice")),
            None,
        );
        assert_eq!(
            unix_dirs[0],
            PathBuf::from("/home/alice")
                .join(".cache")
                .join("beast-search")
        );
        assert!(
            unix_dirs.contains(
                &PathBuf::from("/alt/alice")
                    .join(".cache")
                    .join("beast-search")
            )
        );
    }

    #[test]
    fn std_process_runner_enforces_timeout() {
        let runner = StdProcessRunner;
        #[cfg(windows)]
        let (bin, args) = (
            "powershell",
            vec![
                "-NoProfile".to_string(),
                "-Command".to_string(),
                "Start-Sleep -Seconds 5".to_string(),
            ],
        );
        #[cfg(not(windows))]
        let (bin, args) = ("sleep", vec!["5".to_string()]);

        let req = CommandRequest {
            command: "sleep-test".into(),
            args,
            timeout_ms: Some(150),
        };
        let err = runner
            .run(std::path::Path::new(bin), &req)
            .expect_err("command should time out");
        match err {
            BeastSdkError::Io(io_err) => {
                assert_eq!(io_err.kind(), std::io::ErrorKind::TimedOut);
            }
            other => panic!("expected TimedOut io error, got {other:?}"),
        }
    }

    #[test]
    fn malformed_json_on_exit_zero_returns_invalid_response_error() {
        let dir = make_temp_dir("bad-json");
        let bin = dir.join(binary_name_for_os(cfg!(windows)));
        fs::write(&bin, b"fake").unwrap();

        let client = BeastClient::from_binary(&bin).with_runner(Arc::new(MockRunner::new(
            "{not valid json",
            "",
            0,
        )));
        let err = client
            .search(
                "rust",
                &SearchOptions {
                    json: true,
                    ..Default::default()
                },
            )
            .expect_err("malformed JSON must error");
        assert!(matches!(err, BeastSdkError::InvalidResponse(_)));
        assert!(err.to_string().contains("malformed JSON"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_timeout_and_stdout_cap_are_unified() {
        assert_eq!(DEFAULT_TIMEOUT, Duration::from_secs(30));
        assert_eq!(DEFAULT_MAX_STDOUT_BYTES, 16 * 1024 * 1024);

        let runner = Arc::new(MockRunner::new("{}", "", 0));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>);
        assert_eq!(client.timeout(), Some(Duration::from_secs(30)));
        let _ = client.search("rust", &SearchOptions::default()).unwrap();
        assert_eq!(runner.last_request().timeout_ms, Some(30_000));

        let no_timeout_client = BeastClient::from_binary("bs")
            .without_timeout()
            .with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>);
        assert_eq!(no_timeout_client.timeout(), None);
        let _ = no_timeout_client
            .search("rust", &SearchOptions::default())
            .unwrap();
        assert_eq!(runner.last_request().timeout_ms, None);
    }

    #[test]
    fn windows_npm_shim_unwraps_to_node_and_bs_js() {
        let root = make_temp_dir("npm-shim");
        let npm_dir = root.join("npm");
        let node_dir = root.join("node");
        let js_path = npm_dir
            .join("node_modules")
            .join("@priaansh-gupta")
            .join("beast-search")
            .join("bin")
            .join("bs.js");
        fs::create_dir_all(js_path.parent().unwrap()).expect("mkdir bs.js");
        fs::create_dir_all(&node_dir).expect("mkdir node");
        fs::write(npm_dir.join("bs.cmd"), b"@echo off\r\n").expect("write shim");
        fs::write(&js_path, b"// shim\n").expect("write bs.js");
        let node_exe = node_dir.join("node.exe");
        fs::write(&node_exe, b"mz").expect("write node.exe");

        // PATH with npm shim + node.exe unwraps cleanly to (node.exe, [bs.js]).
        let joined = std::env::join_paths([&npm_dir, &node_dir]).expect("join paths");
        let resolved_bin = resolve_binary_with(None, None, Some(&joined), &[], true)
            .expect("unwraps adjacent bs.js");
        assert_eq!(resolved_bin, js_path);

        let (exec_bin, prefix_args) = resolve_invocation_with(None, None, Some(&joined), &[], true)
            .expect("unwraps to node.exe + bs.js");
        assert_eq!(exec_bin, node_exe);
        assert_eq!(prefix_args, vec![js_path.to_string_lossy().into_owned()]);

        // Without node.exe on PATH, resolve_invocation_with fails with BinaryNotFound.
        let err = resolve_invocation_with(None, None, Some(npm_dir.as_os_str()), &[], true)
            .expect_err("missing node.exe must fail");
        assert!(matches!(err, BeastSdkError::BinaryNotFound { .. }));

        // Removing bs.js must revert to refusing the .cmd shim.
        let _ = fs::remove_file(&js_path);
        let err = resolve_invocation_with(None, None, Some(&joined), &[], true)
            .expect_err("bare .cmd shim must be refused");
        assert!(matches!(err, BeastSdkError::UnsafeWindowsBatchShim { .. }));

        let _ = fs::remove_dir_all(&root);
    }
}

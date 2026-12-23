#![forbid(unsafe_code)]
//! Pure safe Rust SDK for invoking Beast Search (`bs`).
//!
//! Provides binary auto-resolution (`bs` / `bs.exe`), typed builders for core
//! commands plus Wave 5 `config` and `local_ai` helpers, self-healing error
//! envelope parsing, pluggable lifecycle hooks, and SSRF-safe webhook helpers
//! backed by `bs_core::ssrf`.

pub mod client;
pub mod hooks;
pub mod types;

pub use client::{
    BS_BIN_ENV, BeastClient, CommandRunner, RawProcessOutput, StdProcessRunner, binary_name_for_os,
    build_academia_exchanges_args, build_academia_scholarships_args, build_academia_tests_args,
    build_academia_uni_args, build_academia_visa_args, build_audit_args, build_colors_args,
    build_communities_args, build_deals_args, build_docs_args, build_extract_args,
    build_fetch_args, build_git_args, build_hunter_args, build_investors_args, build_jobs_args,
    build_legal_args, build_local_args, build_music_args, build_papers_args, build_pkg_args,
    build_prospects_args, build_research_args, build_safety_args, build_search_args,
    build_shop_args, build_sponsors_args, build_startups_args, build_visas_args,
    build_watch_page_args, build_watch_price_args, build_watch_status_args, default_cache_dirs,
    resolve_binary, resolve_binary_with,
};
pub use hooks::{
    DryRunTransport, HookEvent, RecordedWebhookPost, SdkHook, WebhookHook, WebhookTransport,
    post_webhook_json, validate_webhook_url,
};
pub use types::{
    AcademiaExchangesOptions, AcademiaScholarshipsOptions, AcademiaTestsOptions,
    AcademiaUniOptions, AcademiaVisaOptions, AuditOptions, BeastSdkError, ColorsOptions,
    CommandRequest, CommandResponse, CommunitiesOptions, DealsOptions, DocsOptions, ErrorBody,
    ErrorEnvelope, ExtractOptions, FetchOptions, GitOptions, HunterOptions, InvestorsOptions,
    JobsOptions, LegalOptions, LocalAiStatus, LocalAiTier, LocalOptions, MusicOptions,
    PapersOptions, PkgOptions, ProspectsOptions, ResearchOptions, SCHEMA_VERSION, SafetyOptions,
    SearchOptions, ShopOptions, SponsorsOptions, StartupsOptions, StructuredErrorEnvelope,
    VisasOptions, WatchPageOptions, WatchPriceOptions, WatchStatusOptions,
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
    fn config_and_local_ai_helpers_work_offline() {
        let list_output = "\
mcp_mode = lean\n\
local_ai.tier = medium\n\
local_ai.extract_model_path = /models/extract\n\
local_ai.vision_model_path = none\n\
local_ai.ocr_fallback = true\n";
        let runner = Arc::new(MockRunner::new(list_output, "", 0));
        let client = BeastClient::from_binary("bs")
            .with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>);

        let status = client.local_ai_status().expect("status parsed");
        assert_eq!(status.tier, LocalAiTier::Medium);
        assert_eq!(
            status.extract_model_path.as_deref(),
            Some("/models/extract")
        );
        assert_eq!(status.vision_model_path, None);
        assert!(status.ocr_fallback);

        let _ = client
            .local_ai_set_tier(LocalAiTier::High)
            .expect("set tier");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "set", "local_ai.tier", "high"]
        );

        let _ = client.config_get("mcp_mode").expect("get");
        assert_eq!(
            runner.last_request().args,
            vec!["config", "get", "mcp_mode"]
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
}

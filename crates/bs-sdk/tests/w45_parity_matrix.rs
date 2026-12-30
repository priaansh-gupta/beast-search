#![forbid(unsafe_code)]
//! Layer 2 Rust SDK parity matrix for `bs-sdk` (`w45`).
//!
//! Covers all domain argument builders (`build_*_args`), `ErrorEnvelope`
//! (nested v0.5.0, legacy flat, `expected_schema`, trailing single-line &
//! multi-line JSON after noisy logs, retryability classification),
//! `RuntimeAssetsStatus` (all 7 required fields, each missing field rejected,
//! `deny_unknown_fields`), `S1`–`S5` parity invariants, `--json-body` vs
//! `--json` discipline, and zero legacy `local_ai_*` symbols.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use bs_sdk::{
    AcademiaExchangesOptions, AcademiaScholarshipsOptions, AcademiaTestsOptions,
    AcademiaUniOptions, AcademiaVisaOptions, AnalyticsOptions, ApisOptions, AuditOptions,
    AuthOptions, BatchOptions, BeastClient, BeastSdkError, BooksOptions, ColorsOptions,
    CommandRequest, CommandRunner, CommunitiesOptions, CrawlOptions, DatasetOptions, DealsOptions,
    DesignOptions, DocsOptions, DoomscrollOptions, ErrorEnvelope, ExtractOptions, FacebookOptions,
    FetchOptions, FontsOptions, FreeOptions, GitOptions, HookEvent, HookOptions, HunterOptions,
    InstaOptions, IntentOptions, InvestorsOptions, JobsOptions, LegalOptions, LinkedinOptions,
    LocalOptions, MapOptions, MapsOptions, MarketsOptions, MediaOptions, MusicOptions,
    NON_RETRYABLE_ERROR_CODES, NewsOptions, PapersOptions, PatentsOptions, PkgOptions,
    ProspectsOptions, RETRYABLE_ERROR_CODES, RawProcessOutput, RedditOptions, ResearchOptions,
    RuntimeAssetsStatus, SCHEMA_VERSION, SafetyOptions, SdkHook, SearchBatchOptions, SearchOptions,
    ShopOptions, SiteCheckOptions, SkillSearchOptions, SourcesOptions, SponsorsOptions,
    StartupsOptions, TiktokOptions, UNSAFE_WINDOWS_BATCH_SHIM_CODE, UiOptions, VisasOptions,
    VulnOptions, WatchPageOptions, WatchPriceOptions, WatchStatusOptions, WebhookHook, XOptions,
    YoutubeOptions, binary_name_for_os, build_academia_exchanges_args,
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
    build_x_args, build_youtube_args, is_retryable_error_code, is_unsafe_windows_batch_shim,
    validate_binary_path, validate_webhook_url,
};

struct RecordingRunner {
    stdout: String,
    stderr: String,
    exit_code: i32,
    requests: Mutex<Vec<CommandRequest>>,
}

impl RecordingRunner {
    fn ok(stdout: &str) -> Self {
        Self {
            stdout: stdout.to_string(),
            stderr: String::new(),
            exit_code: 0,
            requests: Mutex::new(Vec::new()),
        }
    }

    fn err(stderr: &str, exit_code: i32) -> Self {
        Self {
            stdout: String::new(),
            stderr: stderr.to_string(),
            exit_code,
            requests: Mutex::new(Vec::new()),
        }
    }
}

impl CommandRunner for RecordingRunner {
    fn run(&self, _binary: &Path, req: &CommandRequest) -> Result<RawProcessOutput, BeastSdkError> {
        self.requests.lock().unwrap().push(req.clone());
        Ok(RawProcessOutput {
            stdout: self.stdout.clone(),
            stderr: self.stderr.clone(),
            exit_code: self.exit_code,
            elapsed_ms: 5,
        })
    }
}

struct TraceHook {
    log: Arc<Mutex<Vec<String>>>,
}

impl SdkHook for TraceHook {
    fn name(&self) -> &str {
        "trace"
    }
    fn before_call(&self, req: &CommandRequest) -> Result<(), String> {
        self.log
            .lock()
            .unwrap()
            .push(format!("before:{}", req.command));
        Ok(())
    }
    fn after_call(&self, req: &CommandRequest, res: &bs_sdk::CommandResponse) {
        self.log
            .lock()
            .unwrap()
            .push(format!("after:{}:{}", req.command, res.exit_code));
    }
    fn on_error(&self, req: &CommandRequest, _err: &BeastSdkError) {
        self.log
            .lock()
            .unwrap()
            .push(format!("error:{}", req.command));
    }
}

// ===========================================================================
// 1. All domain wrapper builders (53 canonical actions + subcommands)
// ===========================================================================

#[test]
fn build_search_emits_command_query_and_json() {
    let args = build_search_args(
        "rust",
        &SearchOptions {
            limit: Some(5),
            json: true,
        },
    );
    assert_eq!(args, vec!["search", "rust", "--limit", "5", "--json"]);
}

#[test]
fn build_search_batch_emits_queries_and_json() {
    let args = build_search_batch_args(
        &["rust".into(), "wasm".into()],
        &SearchBatchOptions {
            limit: Some(3),
            json: true,
        },
    );
    assert_eq!(args[0], "search-batch");
    assert!(args.contains(&"rust".to_string()));
    assert!(args.contains(&"wasm".to_string()));
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_fetch_emits_url_and_options() {
    let args = build_fetch_args(
        "https://example.com",
        &FetchOptions {
            format: Some("md".into()),
            outline: true,
            json: true,
            ..Default::default()
        },
    );
    assert_eq!(args[0], "fetch");
    assert_eq!(args[1], "https://example.com");
    assert!(args.contains(&"--outline".to_string()));
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_extract_emits_subcommand_target_and_out() {
    let args = build_extract_args(&ExtractOptions::new("get", "https://example.com", "out.md"));
    assert_eq!(
        args,
        vec!["extract", "get", "https://example.com", "out.md"]
    );
}

#[test]
fn build_crawl_emits_url_and_json() {
    let args = build_crawl_args(
        "https://example.com",
        &CrawlOptions {
            json: true,
            ..Default::default()
        },
    );
    assert_eq!(args[0], "crawl");
    assert_eq!(args[1], "https://example.com");
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_map_emits_url_and_json() {
    let args = build_map_args(
        "https://example.com",
        &MapOptions {
            json: true,
            ..Default::default()
        },
    );
    assert_eq!(args[0], "map");
    assert_eq!(args[1], "https://example.com");
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_batch_emits_spec_and_json() {
    let args = build_batch_args(
        "plan.json",
        &BatchOptions {
            compact: true,
            json: true,
            ..Default::default()
        },
    );
    assert_eq!(args[0], "batch");
    assert!(args.contains(&"--compact".to_string()));
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_research_emits_query_and_depth() {
    let args = build_research_args(
        "zero-copy",
        &ResearchOptions {
            depth: Some(2),
            json: true,
            ..Default::default()
        },
    );
    assert_eq!(args[0], "research");
    assert!(args.contains(&"--depth".to_string()));
    assert!(args.contains(&"2".to_string()));
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_git_emits_target_and_diagram() {
    let mut opts = GitOptions::new("owner/repo");
    opts.diagram = true;
    opts.json = true;
    let args = build_git_args(&opts);
    assert_eq!(args, vec!["git", "owner/repo", "--diagram", "--json"]);
}

#[test]
fn build_docs_emits_target_and_ecosystem() {
    let args = build_docs_args(
        "tokio",
        &DocsOptions {
            ecosystem: Some("docsrs".into()),
            json: true,
            ..Default::default()
        },
    );
    assert_eq!(args[0], "docs");
    assert!(args.contains(&"--ecosystem".to_string()));
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_pkg_emits_name_and_ecosystem() {
    let args = build_pkg_args(&PkgOptions {
        name: Some("serde".into()),
        ecosystem: Some("crates".into()),
        json: true,
        ..Default::default()
    });
    assert_eq!(args[0], "pkg");
    assert!(args.contains(&"serde".to_string()));
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_dataset_emits_query_and_json() {
    let args = build_dataset_args(
        "climate",
        &DatasetOptions {
            json: true,
            ..Default::default()
        },
    );
    assert_eq!(args[0], "dataset");
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_apis_emits_command_and_json() {
    let args = build_apis_args(&ApisOptions {
        json: true,
        ..Default::default()
    });
    assert_eq!(args[0], "apis");
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_free_emits_command_and_json() {
    let args = build_free_args(&FreeOptions {
        json: true,
        ..Default::default()
    });
    assert_eq!(args[0], "free");
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_audit_emits_url_and_json() {
    let args = build_audit_args(
        "https://example.com",
        &AuditOptions {
            json: true,
            ..Default::default()
        },
    );
    assert_eq!(args[0], "audit");
    assert!(args.contains(&"--json".to_string()));
}

#[test]
fn build_skill_and_mcp_search_emit_target() {
    let s = build_skill_search_args(
        "my-skill",
        &SkillSearchOptions {
            json: true,
            ..Default::default()
        },
    );
    let m = build_mcp_search_args(
        "my-mcp",
        &SkillSearchOptions {
            json: true,
            ..Default::default()
        },
    );
    assert_eq!(s[0], "skill-search");
    assert_eq!(m[0], "mcp-search");
    assert!(s.contains(&"--json".to_string()));
    assert!(m.contains(&"--json".to_string()));
}

#[test]
fn build_ui_fonts_colors_design_emit_expected_commands() {
    assert_eq!(
        build_ui_args(&UiOptions {
            json: true,
            ..Default::default()
        })[0],
        "ui"
    );
    assert_eq!(
        build_fonts_args(&FontsOptions {
            json: true,
            ..Default::default()
        })[0],
        "fonts"
    );
    assert_eq!(
        build_colors_args(&ColorsOptions::new("contrast"))[0],
        "colors"
    );
    assert_eq!(
        build_design_args(&DesignOptions {
            json: true,
            ..Default::default()
        })[0],
        "design"
    );
}

#[test]
fn build_social_and_media_wrappers_emit_expected_commands() {
    assert_eq!(
        build_news_args(
            Some("rust"),
            &NewsOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "news"
    );
    assert_eq!(
        build_reddit_args(
            "rust",
            &RedditOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "reddit"
    );
    assert_eq!(
        build_youtube_args(
            "rust",
            &YoutubeOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "youtube"
    );
    assert_eq!(
        build_x_args(
            "rust",
            &XOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "x"
    );
    assert_eq!(
        build_linkedin_args(
            "rust",
            &LinkedinOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "linkedin"
    );
    assert_eq!(
        build_insta_args(
            "rust",
            &InstaOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "insta"
    );
    assert_eq!(
        build_tiktok_args(
            "rust",
            &TiktokOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "tiktok"
    );
    assert_eq!(
        build_facebook_args(
            "rust",
            &FacebookOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "facebook"
    );
    assert_eq!(
        build_doomscroll_args(
            "rust",
            &DoomscrollOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "doomscroll"
    );
    assert_eq!(
        build_intent_args(
            "rust",
            &IntentOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "intent"
    );
    assert_eq!(
        build_communities_args(
            "rust",
            &CommunitiesOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "communities"
    );
    assert_eq!(
        build_media_args(
            "rust",
            &MediaOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "media"
    );
    assert_eq!(
        build_music_args(
            "ambient",
            &MusicOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "music"
    );
}

#[test]
fn build_research_vertical_wrappers_emit_expected_commands() {
    assert_eq!(
        build_papers_args(
            "llm",
            &PapersOptions {
                sources: vec!["arxiv".into()],
                limit: Some(2),
                json: true,
            }
        )[0],
        "papers"
    );
    assert_eq!(
        build_patents_args(
            "codec",
            &PatentsOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "patents"
    );
    assert_eq!(
        build_books_args(
            "rust",
            &BooksOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "books"
    );
    assert_eq!(
        build_academia_uni_args(
            "MIT",
            &AcademiaUniOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "academia"
    );
    assert_eq!(
        build_academia_scholarships_args(&AcademiaScholarshipsOptions {
            json: true,
            ..Default::default()
        })[0],
        "academia"
    );
    assert_eq!(
        build_academia_tests_args(&AcademiaTestsOptions {
            json: true,
            ..Default::default()
        })[0],
        "academia"
    );
    assert_eq!(
        build_academia_visa_args(&AcademiaVisaOptions {
            json: true,
            ..Default::default()
        })[0],
        "academia"
    );
    assert_eq!(
        build_academia_exchanges_args(&AcademiaExchangesOptions {
            json: true,
            ..Default::default()
        })[0],
        "academia"
    );
    assert_eq!(
        build_jobs_args(&JobsOptions {
            json: true,
            ..Default::default()
        })[0],
        "jobs"
    );
    assert_eq!(
        build_startups_args(
            "ai",
            &StartupsOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "startups"
    );
    assert_eq!(
        build_investors_args(
            "seed",
            &InvestorsOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "investors"
    );
    assert_eq!(
        build_sponsors_args(
            "foss",
            &SponsorsOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "sponsors"
    );
    assert_eq!(
        build_maps_args(
            Some("cafe"),
            &MapsOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "maps"
    );
    assert_eq!(
        build_visas_args(
            "JP",
            &VisasOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "visas"
    );
}

#[test]
fn build_commerce_trust_and_sys_wrappers_emit_expected_commands() {
    assert_eq!(
        build_shop_args(
            "laptop",
            &ShopOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "shop"
    );
    assert_eq!(
        build_deals_args(
            Some("ssd"),
            &DealsOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "deals"
    );
    assert_eq!(
        build_watch_status_args(&WatchStatusOptions {
            json: true,
            ..Default::default()
        })[0],
        "watch"
    );
    assert_eq!(
        build_watch_price_args(
            "item-1",
            &WatchPriceOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "watch"
    );
    assert_eq!(
        build_watch_page_args(
            "page-1",
            &WatchPageOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "watch"
    );
    assert_eq!(
        build_prospects_args(
            "saas",
            &ProspectsOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "prospects"
    );
    assert_eq!(
        build_safety_args(
            "https://example.com",
            &SafetyOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "safety"
    );
    assert_eq!(
        build_legal_args(
            Some("gdpr"),
            &LegalOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "legal"
    );
    assert_eq!(
        build_markets_args(&MarketsOptions {
            json: true,
            ..Default::default()
        })[0],
        "markets"
    );
    assert_eq!(
        build_hunter_args(
            Some("example.com"),
            &HunterOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "hunter"
    );
    assert_eq!(
        build_vuln_args(
            Some("openssl"),
            &VulnOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "vuln"
    );
    assert_eq!(
        build_site_check_args(
            "https://example.com",
            &SiteCheckOptions {
                json: true,
                ..Default::default()
            }
        )[0],
        "site-check"
    );
    assert_eq!(
        build_local_args(&LocalOptions {
            json: true,
            ..Default::default()
        })[0],
        "local"
    );
    assert_eq!(
        build_auth_args(&AuthOptions {
            json: true,
            ..Default::default()
        })[0],
        "auth"
    );
    assert_eq!(
        build_analytics_args(&AnalyticsOptions {
            json: true,
            ..Default::default()
        })[0],
        "analytics"
    );
    let sources_args = build_sources_args(&SourcesOptions {
        json: true,
        ..Default::default()
    });
    assert_eq!(&sources_args[..2], ["config", "sources"]);
    assert_eq!(
        build_hook_args(&HookOptions {
            json: true,
            ..Default::default()
        })[0],
        "hook"
    );
}

// ===========================================================================
// 2. ErrorEnvelope (nested, flat, expected_schema, trailing multi-line JSON)
// ===========================================================================

#[test]
fn error_envelope_parses_nested_v050_with_expected_schema() {
    let raw = r#"{
        "error": {
            "code": "INVALID_ARGS",
            "message": "bad limit",
            "retryable": false,
            "did_you_mean": ["limit"],
            "retry_example": "bs search rust --limit 5",
            "hint": "Use a positive integer.",
            "expected_schema": {"type": "object", "properties": {"limit": {"type": "integer"}}},
            "field": "limit"
        },
        "exit_code": 2
    }"#;
    let env = ErrorEnvelope::parse_from_output(raw).expect("parse nested");
    assert_eq!(env.code.as_deref(), Some("INVALID_ARGS"));
    assert_eq!(env.message.as_deref(), Some("bad limit"));
    assert_eq!(env.retryable, Some(false));
    assert!(!env.is_retryable());
    assert_eq!(env.did_you_mean, Some(vec!["limit".to_string()]));
    assert_eq!(env.field.as_deref(), Some("limit"));
    assert_eq!(env.exit_code, Some(2));
    assert!(env.expected_schema.is_some());
}

#[test]
fn error_envelope_parses_legacy_flat_format() {
    let raw = r#"{"error":"boom","why":"bad flag","suggestion":"fix it","example":"bs --help"}"#;
    let env = ErrorEnvelope::parse_from_output(raw).expect("parse flat");
    assert_eq!(env.error, "boom");
    assert_eq!(env.why, "bad flag");
    assert_eq!(env.suggestion, "fix it");
    assert_eq!(env.example, "bs --help");
}

#[test]
fn error_envelope_parses_trailing_single_line_json_after_logs() {
    let raw = "INFO starting\nWARN retrying once\n{\"error\":{\"code\":\"RATE_LIMITED\",\"message\":\"429\",\"retryable\":true,\"hint\":\"Wait and retry.\"}}";
    let env = ErrorEnvelope::parse_from_output(raw).expect("parse trailing single line");
    assert_eq!(env.code.as_deref(), Some("RATE_LIMITED"));
    assert!(env.is_retryable());
}

#[test]
fn error_envelope_parses_trailing_multiline_json_after_noise() {
    let raw = "some log prefix\nmore noise\n{\n  \"error\": {\n    \"code\": \"UPSTREAM_TIMEOUT\",\n    \"message\": \"timed out\",\n    \"retryable\": true,\n    \"hint\": \"Retry shortly.\"\n  }\n}\n";
    let env = ErrorEnvelope::parse_from_output(raw).expect("parse trailing multiline");
    assert_eq!(env.code.as_deref(), Some("UPSTREAM_TIMEOUT"));
    assert!(env.is_retryable());
}

#[test]
fn error_envelope_returns_none_for_plain_text() {
    assert!(ErrorEnvelope::parse_from_output("").is_none());
    assert!(ErrorEnvelope::parse_from_output("just a plain error message").is_none());
    assert!(ErrorEnvelope::parse_from_output("{broken json").is_none());
}

#[test]
fn error_envelope_retryable_classification_matches_constants() {
    for code in RETRYABLE_ERROR_CODES {
        assert!(is_retryable_error_code(code), "{code} should be retryable");
    }
    for code in NON_RETRYABLE_ERROR_CODES {
        assert!(
            !is_retryable_error_code(code),
            "{code} should NOT be retryable"
        );
    }
}

#[test]
fn error_envelope_unsafe_windows_batch_shim_is_non_retryable() {
    let env = ErrorEnvelope::unsafe_windows_batch_shim(Path::new("C:\\bin\\bs.cmd"));
    assert_eq!(env.code.as_deref(), Some(UNSAFE_WINDOWS_BATCH_SHIM_CODE));
    assert!(!env.is_retryable());
}

// ===========================================================================
// 3. RuntimeAssetsStatus: 7 required fields & strict rejection
// ===========================================================================

#[test]
fn runtime_assets_status_accepts_healthy_7_fields() {
    let raw = r#"{
        "ready": true,
        "version": "0.5.0",
        "bytes": 4096,
        "cache_dir": "/cache",
        "compact_extract_ready": true,
        "static_embed_ready": true,
        "last_error": null
    }"#;
    let status: RuntimeAssetsStatus = serde_json::from_str(raw).unwrap();
    assert!(status.ready);
    assert_eq!(status.last_error, None);
}

#[test]
fn runtime_assets_status_accepts_string_last_error() {
    let raw = r#"{
        "ready": false,
        "version": "",
        "bytes": 0,
        "cache_dir": "/cache",
        "compact_extract_ready": false,
        "static_embed_ready": false,
        "last_error": "offline"
    }"#;
    let status: RuntimeAssetsStatus = serde_json::from_str(raw).unwrap();
    assert_eq!(status.last_error.as_deref(), Some("offline"));
}

#[test]
fn runtime_assets_status_rejects_each_missing_required_field() {
    let cases = [
        (
            "ready",
            r#"{"version":"0.5.0","bytes":0,"cache_dir":"/c","compact_extract_ready":false,"static_embed_ready":false,"last_error":null}"#,
        ),
        (
            "version",
            r#"{"ready":false,"bytes":0,"cache_dir":"/c","compact_extract_ready":false,"static_embed_ready":false,"last_error":null}"#,
        ),
        (
            "bytes",
            r#"{"ready":false,"version":"0.5.0","cache_dir":"/c","compact_extract_ready":false,"static_embed_ready":false,"last_error":null}"#,
        ),
        (
            "cache_dir",
            r#"{"ready":false,"version":"0.5.0","bytes":0,"compact_extract_ready":false,"static_embed_ready":false,"last_error":null}"#,
        ),
        (
            "compact_extract_ready",
            r#"{"ready":false,"version":"0.5.0","bytes":0,"cache_dir":"/c","static_embed_ready":false,"last_error":null}"#,
        ),
        (
            "static_embed_ready",
            r#"{"ready":false,"version":"0.5.0","bytes":0,"cache_dir":"/c","compact_extract_ready":false,"last_error":null}"#,
        ),
        (
            "last_error",
            r#"{"ready":false,"version":"0.5.0","bytes":0,"cache_dir":"/c","compact_extract_ready":false,"static_embed_ready":false}"#,
        ),
    ];
    for (field, payload) in cases {
        assert!(
            serde_json::from_str::<RuntimeAssetsStatus>(payload).is_err(),
            "missing field '{field}' must be rejected"
        );
    }
}

#[test]
fn runtime_assets_status_rejects_unknown_field() {
    let raw = r#"{
        "ready": true,
        "version": "0.5.0",
        "bytes": 0,
        "cache_dir": "/c",
        "compact_extract_ready": true,
        "static_embed_ready": true,
        "last_error": null,
        "extra": 123
    }"#;
    assert!(serde_json::from_str::<RuntimeAssetsStatus>(raw).is_err());
}

// ===========================================================================
// 4. S1-S5 parity invariants & --json-body vs --json
// ===========================================================================

#[test]
fn s1_binary_name_and_unsafe_batch_shim_guard() {
    assert_eq!(binary_name_for_os(true), "bs.exe");
    assert_eq!(binary_name_for_os(false), "bs");
    assert!(is_unsafe_windows_batch_shim(Path::new("C:\\bin\\bs.cmd")));
    assert!(is_unsafe_windows_batch_shim(Path::new("C:\\bin\\bs.bat")));
    assert!(!is_unsafe_windows_batch_shim(Path::new("C:\\bin\\bs.exe")));
    assert!(validate_binary_path(Path::new("C:\\bin\\bs.CMD")).is_err());
}

#[test]
fn s2_json_flag_emitted_cleanly_without_json_body_collision() {
    let args = build_search_args(
        "rust",
        &SearchOptions {
            limit: Some(1),
            json: true,
        },
    );
    assert!(args.contains(&"--json".to_string()));
    assert!(!args.contains(&"--json-body".to_string()));
}

#[test]
fn s3_non_retryable_envelope_from_runner_surfaces_error() {
    let stderr =
        r#"{"error":{"code":"INVALID_ARGS","message":"bad","retryable":false,"hint":"fix"}}"#;
    let client =
        BeastClient::from_binary("bs").with_runner(Arc::new(RecordingRunner::err(stderr, 2)));
    let err = client
        .search("rust", &SearchOptions::default())
        .expect_err("must fail");
    let env = err.envelope().expect("envelope");
    assert!(!env.is_retryable());
}

#[test]
fn s4_ssrf_webhook_validation_blocks_private_and_allows_public() {
    for bad in [
        "http://127.0.0.1/h",
        "http://localhost/h",
        "http://169.254.169.254/latest/meta-data/",
        "http://10.0.0.1/h",
        "http://172.16.0.1/h",
        "http://192.168.1.1/h",
        "http://[::1]/h",
        "file:///etc/passwd",
    ] {
        assert!(validate_webhook_url(bad).is_err(), "should block {bad}");
    }
    let (hook, transport) =
        WebhookHook::dry_run("https://example.com/hook").expect("public URL ok");
    let client = BeastClient::from_binary("bs")
        .with_runner(Arc::new(RecordingRunner::ok(r#"{"ok":true}"#)))
        .with_hook(Arc::new(hook));
    client
        .search(
            "rust",
            &SearchOptions {
                limit: Some(1),
                json: true,
            },
        )
        .unwrap();
    let posts = transport.recorded();
    assert_eq!(posts.len(), 1);
    let event: HookEvent = serde_json::from_str(&posts[0].body).unwrap();
    assert_eq!(event.schema_version, SCHEMA_VERSION);
}

#[test]
fn s5_hooks_trace_before_after_and_error() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let ok_client = BeastClient::from_binary("bs")
        .with_runner(Arc::new(RecordingRunner::ok(r#"{"ok":true}"#)))
        .with_hook(Arc::new(TraceHook {
            log: Arc::clone(&log),
        }));
    ok_client.search("rust", &SearchOptions::default()).unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        vec!["before:search", "after:search:0"]
    );

    let err_log = Arc::new(Mutex::new(Vec::new()));
    let err_client = BeastClient::from_binary("bs")
        .with_runner(Arc::new(RecordingRunner::err("fail", 1)))
        .with_hook(Arc::new(TraceHook {
            log: Arc::clone(&err_log),
        }));
    let _ = err_client.search("rust", &SearchOptions::default());
    assert_eq!(
        *err_log.lock().unwrap(),
        vec!["before:search", "error:search"]
    );
}

#[test]
fn sdk_zero_legacy_local_ai_symbols_in_public_source() {
    let lib_src = include_str!("../src/lib.rs");
    let client_src = include_str!("../src/client.rs");
    let types_src = include_str!("../src/types.rs");
    assert!(!lib_src.contains("local_ai_"));
    assert!(!client_src.contains("local_ai_"));
    assert!(!types_src.contains("local_ai_"));
}

#[test]
fn sdk_client_runtime_assets_status_uses_status_json() {
    let payload = r#"{
        "ready": true,
        "version": "0.5.0",
        "bytes": 1024,
        "cache_dir": "/cache",
        "compact_extract_ready": true,
        "static_embed_ready": true,
        "last_error": null
    }"#;
    let runner = Arc::new(RecordingRunner::ok(payload));
    let client =
        BeastClient::from_binary("bs").with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>);
    let st = client.runtime_assets_status().unwrap();
    assert!(st.ready);
    assert_eq!(
        runner.requests.lock().unwrap().last().unwrap().args,
        vec!["status", "--json"]
    );
    let _ = PathBuf::new();
}

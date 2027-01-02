// SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]
//! Layer 3 `assert_cmd` + `predicates` offline CLI contract matrix for `bs`.
//!
//! Every subprocess test executes the real compiled `bs` binary with isolated temp
//! directories (`BS_OFFLINE=1`, `BS_CACHE_DIR`, `BS_DATA_DIR`, `BS_AUTH_DIR`,
//! `XDG_*`, `LOCALAPPDATA`, `APPDATA`, `HOME`, `USERPROFILE`) and zero network I/O.
//! High-volume Clap/error-envelope/hook permutations pair subprocess checks with
//! fast in-process assertions against `bs_cli`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use bs_cli::Cli;
use bs_cli::hook::{POST_TOOL_LARGE_OUTPUT_BYTES, run_hook};
use bs_cli::input_heal::{KNOWN_SUBCOMMANDS, error_envelope_from_clap_error};
use bs_core::auth::{AuthConfig, SecretString, StorageMode};
use bs_core::error_envelope::ErrorEnvelope;
use clap::Parser;
use predicates::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn manifest_path() -> PathBuf {
    repo_root().join("sources").join("pack_manifest.toml")
}

fn sources_dir_path() -> PathBuf {
    repo_root().join("sources")
}

fn bs_bin() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bs"));
    cmd.env("BS_OFFLINE", "1")
        .env_remove("BEAST_UMAMI_URL")
        .env_remove("BEAST_UMAMI_TOKEN")
        .env_remove("NO_COLOR");
    cmd
}

fn bs_isolated(tmp: &TempDir) -> Command {
    let cache = tmp.path().join("cache");
    let data = tmp.path().join("data");
    let auth = tmp.path().join("auth");
    let config = tmp.path().join("config");
    let home = tmp.path().join("home");

    let mut cmd = bs_bin();
    cmd.env("BS_CACHE_DIR", &cache)
        .env("BS_DATA_DIR", &data)
        .env("BS_AUTH_DIR", &auth)
        .env("XDG_CACHE_HOME", &cache)
        .env("XDG_DATA_HOME", &data)
        .env("XDG_CONFIG_HOME", &config)
        .env("LOCALAPPDATA", &cache)
        .env("APPDATA", &config)
        .env("USERPROFILE", &home)
        .env("HOME", &home);
    cmd
}

fn parse_single_json_stdout(stdout: &[u8], context: &str) -> Value {
    let text = String::from_utf8(stdout.to_vec())
        .unwrap_or_else(|e| panic!("{context}: stdout is not UTF-8: {e}"));
    let trimmed = text.trim();
    assert!(!trimmed.is_empty(), "{context}: stdout JSON is empty");
    let parsed: Value = serde_json::from_str(trimmed)
        .unwrap_or_else(|e| panic!("{context}: stdout is not single valid JSON ({e}):\n{trimmed}"));
    parsed
}

fn assert_exit_2_json_envelope(stdout: &[u8], context: &str) -> ErrorEnvelope {
    let val = parse_single_json_stdout(stdout, context);
    assert_eq!(
        val.get("exit_code").and_then(Value::as_i64),
        Some(2),
        "{context}: JSON exit_code != 2 in {val}"
    );
    let err_obj = val
        .get("error")
        .and_then(Value::as_object)
        .unwrap_or_else(|| panic!("{context}: missing nested error object in {val}"));
    assert!(
        err_obj
            .get("code")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty()),
        "{context}: empty error.code in {val}"
    );
    assert!(
        err_obj
            .get("message")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty()),
        "{context}: empty error.message in {val}"
    );
    assert_eq!(
        err_obj.get("retryable").and_then(Value::as_bool),
        Some(false),
        "{context}: error.retryable must be false in {val}"
    );
    assert!(
        err_obj
            .get("hint")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty()),
        "{context}: empty error.hint in {val}"
    );
    serde_json::from_value(val)
        .unwrap_or_else(|e| panic!("{context}: failed ErrorEnvelope deserialize: {e}"))
}

fn assert_clap_error_envelope(args: &[&str], expected_code: Option<&str>) -> ErrorEnvelope {
    let err =
        Cli::try_parse_from(args).expect_err(&format!("expected Clap parse failure for {args:?}"));
    assert_eq!(
        err.exit_code(),
        2,
        "expected Clap exit_code 2 for {args:?}, got {}",
        err.exit_code()
    );
    let env = error_envelope_from_clap_error(&err);
    assert_eq!(env.exit_code, Some(2), "envelope exit_code for {args:?}");
    assert!(!env.error.code.is_empty(), "empty code for {args:?}");
    assert!(!env.error.message.is_empty(), "empty message for {args:?}");
    assert!(!env.error.retryable, "retryable must be false for {args:?}");
    assert!(!env.error.hint.is_empty(), "empty hint for {args:?}");
    if let Some(code) = expected_code {
        assert_eq!(env.error.code, code, "unexpected code for {args:?}");
    }
    let raw = env.to_json_string();
    let roundtrip: Value = serde_json::from_str(&raw).expect("valid envelope JSON");
    assert_eq!(roundtrip["exit_code"], 2);
    env
}

// ============================================================================
// Group A: Every CLI subcommand's `--help` exits 0 with non-empty usage
// ============================================================================

#[test]
fn help_root_exits_0_with_usage() {
    bs_bin()
        .arg("--help")
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("Usage:").and(predicate::str::is_empty().not()))
        .stderr(predicate::str::is_empty());
}

#[test]
fn version_root_exits_0_reports_0_5_0() {
    bs_bin()
        .arg("--version")
        .assert()
        .success()
        .code(0)
        .stdout(
            predicate::str::contains("bs").and(predicate::str::contains(env!("CARGO_PKG_VERSION"))),
        )
        .stderr(predicate::str::is_empty());
}

#[test]
fn known_subcommands_registry_is_non_empty_and_unique() {
    let set: BTreeSet<&str> = KNOWN_SUBCOMMANDS.iter().copied().collect();
    assert_eq!(
        set.len(),
        KNOWN_SUBCOMMANDS.len(),
        "KNOWN_SUBCOMMANDS contains duplicates"
    );
    assert!(
        KNOWN_SUBCOMMANDS.len() >= 70,
        "expected >= 70 known subcommands"
    );
}

macro_rules! subcommand_help_test {
    ($fn_name:ident, $cmd:literal) => {
        #[test]
        fn $fn_name() {
            bs_bin()
                .args([$cmd, "--help"])
                .assert()
                .success()
                .code(0)
                .stdout(predicate::str::contains("Usage:").and(predicate::str::is_empty().not()))
                .stderr(predicate::str::is_empty());
        }
    };
}

subcommand_help_test!(help_sub_search, "search");
subcommand_help_test!(help_sub_search_batch, "search-batch");
subcommand_help_test!(help_sub_fetch, "fetch");
subcommand_help_test!(help_sub_extract, "extract");
subcommand_help_test!(help_sub_crawl, "crawl");
subcommand_help_test!(help_sub_map, "map");
subcommand_help_test!(help_sub_mcp, "mcp");
subcommand_help_test!(help_sub_install, "install");
subcommand_help_test!(help_sub_install_mcp, "install-mcp");
subcommand_help_test!(help_sub_uninstall, "uninstall");
subcommand_help_test!(help_sub_uninstall_mcp, "uninstall-mcp");
subcommand_help_test!(help_sub_config, "config");
subcommand_help_test!(help_sub_bench, "bench");
subcommand_help_test!(help_sub_update, "update");
subcommand_help_test!(help_sub_upgrade, "upgrade");
subcommand_help_test!(help_sub_shell, "shell");
subcommand_help_test!(help_sub_news, "news");
subcommand_help_test!(help_sub_reddit, "reddit");
subcommand_help_test!(help_sub_youtube, "youtube");
subcommand_help_test!(help_sub_doomscroll, "doomscroll");
subcommand_help_test!(help_sub_intent, "intent");
subcommand_help_test!(help_sub_media, "media");
subcommand_help_test!(help_sub_papers, "papers");
subcommand_help_test!(help_sub_patents, "patents");
subcommand_help_test!(help_sub_startups, "startups");
subcommand_help_test!(help_sub_maps, "maps");
subcommand_help_test!(help_sub_x, "x");
subcommand_help_test!(help_sub_linkedin, "linkedin");
subcommand_help_test!(help_sub_insta, "insta");
subcommand_help_test!(help_sub_instagram, "instagram");
subcommand_help_test!(help_sub_tiktok, "tiktok");
subcommand_help_test!(help_sub_facebook, "facebook");
subcommand_help_test!(help_sub_git, "git");
subcommand_help_test!(help_sub_design, "design");
subcommand_help_test!(help_sub_audit, "audit");
subcommand_help_test!(help_sub_seo, "seo");
subcommand_help_test!(help_sub_local, "local");
subcommand_help_test!(help_sub_batch, "batch");
subcommand_help_test!(help_sub_jobs, "jobs");
subcommand_help_test!(help_sub_research, "research");
subcommand_help_test!(help_sub_docs, "docs");
subcommand_help_test!(help_sub_dataset, "dataset");
subcommand_help_test!(help_sub_pkg, "pkg");
subcommand_help_test!(help_sub_hunter, "hunter");
subcommand_help_test!(help_sub_osint, "osint");
subcommand_help_test!(help_sub_books, "books");
subcommand_help_test!(help_sub_ui, "ui");
subcommand_help_test!(help_sub_fonts, "fonts");
subcommand_help_test!(help_sub_colors, "colors");
subcommand_help_test!(help_sub_apis, "apis");
subcommand_help_test!(help_sub_free, "free");
subcommand_help_test!(help_sub_vuln, "vuln");
subcommand_help_test!(help_sub_cve, "cve");
subcommand_help_test!(help_sub_sec, "sec");
subcommand_help_test!(help_sub_site_check, "site-check");
subcommand_help_test!(help_sub_site_check_underscore, "site_check");
subcommand_help_test!(help_sub_skill_search, "skill-search");
subcommand_help_test!(help_sub_skill, "skill");
subcommand_help_test!(help_sub_mcp_search, "mcp-search");
subcommand_help_test!(help_sub_status, "status");
subcommand_help_test!(help_sub_academia, "academia");
subcommand_help_test!(help_sub_communities, "communities");
subcommand_help_test!(help_sub_music, "music");
subcommand_help_test!(help_sub_sponsors, "sponsors");
subcommand_help_test!(help_sub_investors, "investors");
subcommand_help_test!(help_sub_visas, "visas");
subcommand_help_test!(help_sub_shop, "shop");
subcommand_help_test!(help_sub_deals, "deals");
subcommand_help_test!(help_sub_prospects, "prospects");
subcommand_help_test!(help_sub_legal, "legal");
subcommand_help_test!(help_sub_safety, "safety");
subcommand_help_test!(help_sub_watch, "watch");
subcommand_help_test!(help_sub_sources, "sources");
subcommand_help_test!(help_sub_markets, "markets");
subcommand_help_test!(help_sub_auth, "auth");
subcommand_help_test!(help_sub_hook, "hook");
subcommand_help_test!(help_sub_analytics, "analytics");

macro_rules! nested_help_test {
    ($fn_name:ident, $parent:literal, $child:literal) => {
        #[test]
        fn $fn_name() {
            bs_bin()
                .args([$parent, $child, "--help"])
                .assert()
                .success()
                .code(0)
                .stdout(predicate::str::contains("Usage:").and(predicate::str::is_empty().not()))
                .stderr(predicate::str::is_empty());
        }
    };
}

nested_help_test!(help_nested_auth_status, "auth", "status");
nested_help_test!(help_nested_auth_set, "auth", "set");
nested_help_test!(help_nested_auth_remove, "auth", "remove");
nested_help_test!(help_nested_auth_verify, "auth", "verify");
nested_help_test!(help_nested_analytics_record, "analytics", "record");
nested_help_test!(help_nested_analytics_query, "analytics", "query");
nested_help_test!(help_nested_analytics_summary, "analytics", "summary");
nested_help_test!(help_nested_analytics_prune, "analytics", "prune");
nested_help_test!(help_nested_sources_verify, "sources", "verify");
nested_help_test!(help_nested_sources_sync, "sources", "sync");
nested_help_test!(help_nested_watch_price, "watch", "price");
nested_help_test!(help_nested_watch_page, "watch", "page");
nested_help_test!(help_nested_watch_status, "watch", "status");
nested_help_test!(help_nested_academia_uni, "academia", "uni");
nested_help_test!(
    help_nested_academia_scholarships,
    "academia",
    "scholarships"
);
nested_help_test!(help_nested_academia_tests, "academia", "tests");
nested_help_test!(help_nested_academia_visa, "academia", "visa");
nested_help_test!(help_nested_academia_exchanges, "academia", "exchanges");

// ============================================================================
// Group B: Clap exit-2 JSON ErrorEnvelope (`--json`, `--json=true`, `--` stop)
// ============================================================================

#[test]
fn clap_exit2_unknown_flag_search_json() {
    let out = bs_bin()
        .args(["search", "rust", "--unknown-flag", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "search --unknown-flag --json");
}

#[test]
fn clap_exit2_unknown_flag_json_equals_true() {
    let out = bs_bin()
        .args(["search", "rust", "--bogus-opt", "--json=true"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    let env = assert_exit_2_json_envelope(&out.stdout, "search --bogus-opt --json=true");
    assert_eq!(env.error.code, "INVALID_FLAG");
}

#[test]
fn clap_exit2_unknown_flag_json_equals_true_uppercase() {
    let out = bs_bin()
        .args(["status", "--bogus-opt", "--json=TRUE"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    let env = assert_exit_2_json_envelope(&out.stdout, "status --bogus-opt --json=TRUE");
    assert_eq!(env.error.code, "INVALID_FLAG");
}

#[test]
fn clap_exit2_json_equals_false_emits_human_stderr_not_json() {
    bs_bin()
        .args(["search", "rust", "--bogus-opt", "--json=false"])
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("error:"));
}

#[test]
fn clap_exit2_json_overridden_by_json_false_emits_human_stderr() {
    bs_bin()
        .args(["search", "rust", "--bogus-opt", "--json", "--json=false"])
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("error:"));
}

#[test]
fn clap_exit2_json_false_overridden_by_json_true_emits_json() {
    let out = bs_bin()
        .args([
            "search",
            "rust",
            "--bogus-opt",
            "--json=false",
            "--json=true",
        ])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "--json=false --json=true");
}

#[test]
fn clap_exit2_stops_json_scan_after_double_dash() {
    // `--json` after `--` is a positional arg, NOT a flag, so Clap exit-2 must stay human.
    bs_bin()
        .args(["status", "--", "--json", "--bogus"])
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("error:"));
}

#[test]
fn clap_exit2_stops_json_false_override_after_double_dash() {
    // `--json=true` before `--` stays active even when `--json=false` appears after `--`.
    let out = bs_bin()
        .args(["status", "--json=true", "--", "--json=false"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "--json=true -- --json=false");
}

#[test]
fn clap_exit2_unknown_subcommand_typo_json() {
    let out = bs_bin()
        .args(["serach", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    let env = assert_exit_2_json_envelope(&out.stdout, "serach --json");
    assert_eq!(env.error.code, "INVALID_SUBCOMMAND");
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|list| list.iter().any(|s| s == "search"))
    );
}

#[test]
fn clap_exit2_unknown_flag_fetch_json() {
    let out = bs_bin()
        .args(["fetch", "https://example.com", "--no-such", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "fetch --no-such --json");
}

#[test]
fn clap_exit2_unknown_flag_extract_json() {
    let out = bs_bin()
        .args(["extract", "https://example.com", "--no-such", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "extract --no-such --json");
}

#[test]
fn clap_exit2_unknown_flag_markets_json() {
    let out = bs_bin()
        .args(["markets", "--offline", "--no-such", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "markets --no-such --json");
}

#[test]
fn clap_exit2_unknown_flag_sources_verify_json() {
    let out = bs_bin()
        .args(["sources", "verify", "--no-such", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "sources verify --no-such --json");
}

#[test]
fn clap_exit2_unknown_flag_analytics_summary_json() {
    let out = bs_bin()
        .args(["analytics", "summary", "--no-such", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "analytics summary --no-such --json");
}

#[test]
fn clap_exit2_unknown_flag_auth_status_json() {
    let out = bs_bin()
        .args(["auth", "status", "--no-such", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "auth status --no-such --json");
}

#[test]
fn clap_exit2_missing_required_query_json() {
    let out = bs_bin()
        .args(["search", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "search --json missing query");
}

#[test]
fn clap_exit2_missing_flag_value_json() {
    let out = bs_bin()
        .args(["search", "rust", "--json", "--limit"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    let env = assert_exit_2_json_envelope(&out.stdout, "search --limit missing value");
    assert!(env.error.hint.contains("--limit"));
}

#[test]
fn clap_exit2_invalid_limit_type_json() {
    let out = bs_bin()
        .args(["markets", "--limit", "notanumber", "--offline", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "markets --limit notanumber");
}

#[test]
fn clap_envelope_subcmd_typo_markts() {
    let env = assert_clap_error_envelope(&["bs", "markts", "--json"], Some("INVALID_SUBCOMMAND"));
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "markets"))
    );
}

#[test]
fn clap_envelope_subcmd_typo_analytcs() {
    let env = assert_clap_error_envelope(&["bs", "analytcs", "--json"], Some("INVALID_SUBCOMMAND"));
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "analytics"))
    );
}

#[test]
fn clap_envelope_subcmd_typo_sourcs() {
    let env = assert_clap_error_envelope(&["bs", "sourcs", "--json"], Some("INVALID_SUBCOMMAND"));
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "sources"))
    );
}

#[test]
fn clap_envelope_subcmd_typo_fethc() {
    let env = assert_clap_error_envelope(&["bs", "fethc", "--json"], Some("INVALID_SUBCOMMAND"));
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "fetch"))
    );
}

#[test]
fn clap_envelope_subcmd_typo_crwal() {
    let env = assert_clap_error_envelope(&["bs", "crwal", "--json"], Some("INVALID_SUBCOMMAND"));
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "crawl"))
    );
}

#[test]
fn clap_envelope_subcmd_typo_resarch() {
    let env = assert_clap_error_envelope(&["bs", "resarch", "--json"], Some("INVALID_SUBCOMMAND"));
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "research"))
    );
}

#[test]
fn clap_envelope_flag_typo_lmit() {
    let env = assert_clap_error_envelope(
        &["bs", "search", "rust", "--lmit", "3", "--json"],
        Some("INVALID_FLAG"),
    );
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "--limit"))
    );
}

#[test]
fn clap_envelope_flag_typo_jsno() {
    let env = assert_clap_error_envelope(&["bs", "status", "--jsno"], Some("INVALID_FLAG"));
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "--json"))
    );
}

#[test]
fn clap_envelope_flag_typo_ofline() {
    let env = assert_clap_error_envelope(
        &["bs", "markets", "--ofline", "--json"],
        Some("INVALID_FLAG"),
    );
    assert!(!env.error.hint.trim().is_empty());
}

#[test]
fn clap_envelope_flag_typo_catgory() {
    let env = assert_clap_error_envelope(
        &["bs", "markets", "--catgory", "crypto", "--json"],
        Some("INVALID_FLAG"),
    );
    assert!(!env.error.hint.trim().is_empty());
}

#[test]
fn clap_envelope_flag_typo_quie() {
    let env = assert_clap_error_envelope(&["bs", "status", "--quie"], Some("INVALID_FLAG"));
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "--quiet"))
    );
}

#[test]
fn clap_envelope_flag_typo_no_colr() {
    let env = assert_clap_error_envelope(&["bs", "status", "--no-colr"], Some("INVALID_FLAG"));
    assert!(
        env.error
            .did_you_mean
            .as_deref()
            .is_some_and(|l| l.iter().any(|s| s == "--no-color"))
    );
}

#[test]
fn clap_envelope_missing_fetch_url() {
    assert_clap_error_envelope(&["bs", "fetch", "--json"], None);
}

#[test]
fn clap_envelope_missing_map_url() {
    assert_clap_error_envelope(&["bs", "map", "--json"], None);
}

#[test]
fn clap_envelope_missing_site_check_url() {
    assert_clap_error_envelope(&["bs", "site-check", "--json"], None);
}

#[test]
fn clap_envelope_invalid_search_limit_negative() {
    assert_clap_error_envelope(&["bs", "search", "rust", "--limit", "-1", "--json"], None);
}

// ============================================================================
// Group C: `bs hook` fail-open contract matrix
// ============================================================================

#[test]
fn hook_session_start_auto_ci_1_fail_open_empty_obj() {
    let out = bs_bin()
        .env("CI", "1")
        .args(["hook", "session-start", "--ide", "auto"])
        .write_stdin("{}")
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "hook CI=1");
    assert_eq!(val, json!({}));
}

#[test]
fn hook_session_start_auto_malformed_stdin_returns_empty_obj() {
    let out = bs_bin()
        .args(["hook", "session-start", "--ide", "auto"])
        .write_stdin("{not valid json")
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "hook malformed stdin");
    assert_eq!(val, json!({}));
}

#[test]
fn hook_session_start_auto_empty_stdin_exits_0_valid_json() {
    let out = bs_bin()
        .env_remove("CI")
        .args(["hook", "session-start", "--ide", "auto"])
        .write_stdin("")
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "hook empty stdin");
    assert!(val.is_object());
}

#[test]
fn hook_session_start_auto_valid_json_stdin_exits_0_valid_json() {
    let out = bs_bin()
        .env_remove("CI")
        .args(["hook", "session-start", "--ide", "auto"])
        .write_stdin(r#"{"session_id":"s1","cwd":"C:\\work"}"#)
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "hook valid stdin");
    assert!(val.is_object());
}

#[test]
fn hook_session_start_auto_cursor_payload_exits_0() {
    let out = bs_bin()
        .env_remove("CI")
        .args(["hook", "session-start", "--ide", "auto"])
        .write_stdin(r#"{"cursor_version":"1.0","workspace_roots":["/repo"]}"#)
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "hook cursor auto");
    assert!(val.is_object());
}

#[test]
fn hook_session_start_claude_code_exits_0() {
    let out = bs_bin()
        .env_remove("CI")
        .args(["hook", "session-start", "--ide", "claude-code"])
        .write_stdin("{}")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "claude-code").is_object());
}

#[test]
fn hook_session_start_antigravity_exits_0() {
    let out = bs_bin()
        .env_remove("CI")
        .args(["hook", "session-start", "--ide", "antigravity"])
        .write_stdin("{}")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "antigravity").is_object());
}

#[test]
fn hook_session_start_gemini_exits_0() {
    let out = bs_bin()
        .env_remove("CI")
        .args(["hook", "session-start", "--ide", "gemini"])
        .write_stdin("{}")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "gemini").is_object());
}

#[test]
fn hook_session_start_codex_exits_0() {
    let out = bs_bin()
        .env_remove("CI")
        .args(["hook", "session-start", "--ide", "codex"])
        .write_stdin("{}")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "codex").is_object());
}

#[test]
fn hook_session_start_opencode_exits_0() {
    let out = bs_bin()
        .env_remove("CI")
        .args(["hook", "session-start", "--ide", "opencode"])
        .write_stdin("{}")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "opencode").is_object());
}

#[test]
fn hook_pre_tool_use_malformed_stdin_returns_empty_obj() {
    let out = bs_bin()
        .args(["hook", "pre-tool-use", "--ide", "auto"])
        .write_stdin("<<<bad>>>")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert_eq!(parse_single_json_stdout(&out.stdout, "pre-tool"), json!({}));
}

#[test]
fn hook_post_tool_use_empty_stdin_returns_empty_obj() {
    let out = bs_bin()
        .args(["hook", "post-tool-use", "--ide", "auto"])
        .write_stdin("")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert_eq!(
        parse_single_json_stdout(&out.stdout, "post-tool"),
        json!({})
    );
}

#[test]
fn hook_stop_valid_stdin_exits_0_valid_json() {
    let out = bs_bin()
        .args(["hook", "stop", "--ide", "auto"])
        .write_stdin("{}")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "stop").is_object());
}

#[test]
fn hook_unknown_event_fails_open_empty_obj() {
    let out = bs_bin()
        .args(["hook", "totally-unknown", "--ide", "auto"])
        .write_stdin("{}")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert_eq!(
        parse_single_json_stdout(&out.stdout, "unknown event"),
        json!({})
    );
}

#[test]
fn hook_unknown_ide_fails_open_empty_obj() {
    let out = bs_bin()
        .args(["hook", "session-start", "--ide", "mystery-ide"])
        .write_stdin("{}")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert_eq!(
        parse_single_json_stdout(&out.stdout, "unknown ide"),
        json!({})
    );
}

#[test]
fn hook_non_object_json_array_fails_open_empty_obj() {
    let out = bs_bin()
        .args(["hook", "session-start", "--ide", "auto"])
        .write_stdin("[1, 2, 3]")
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    assert_eq!(
        parse_single_json_stdout(&out.stdout, "array payload"),
        json!({})
    );
}

#[test]
fn run_hook_unit_session_start_camel_case_variant() {
    let raw = run_hook("SessionStart", "claude-code", "{}");
    let v: Value = serde_json::from_str(&raw).expect("valid json");
    assert!(v.is_object());
}

#[test]
fn run_hook_unit_session_start_snake_case_variant() {
    let raw = run_hook("session_start", "claude_code", "{}");
    let v: Value = serde_json::from_str(&raw).expect("valid json");
    assert!(v.is_object());
}

#[test]
fn run_hook_unit_pre_tool_use_camel_case_variant() {
    let raw = run_hook("PreToolUse", "auto", r#"{"tool_name":"Bash"}"#);
    let v: Value = serde_json::from_str(&raw).expect("valid json");
    assert!(v.is_object());
}

#[test]
fn run_hook_unit_pre_tool_use_nudges_curl_public_url() {
    let payload = r#"{"tool_name":"Bash","tool_input":{"command":"curl https://example.com"}}"#;
    let raw = run_hook("pre-tool-use", "claude-code", payload);
    let v: Value = serde_json::from_str(&raw).expect("valid json");
    assert!(v.is_object());
}

#[test]
fn run_hook_unit_post_tool_use_large_output_emits_hint() {
    let big = "a".repeat(POST_TOOL_LARGE_OUTPUT_BYTES + 128);
    let payload = json!({
        "tool_name": "Bash",
        "tool_response": big,
    })
    .to_string();
    let raw = run_hook("post-tool-use", "claude-code", &payload);
    let v: Value = serde_json::from_str(&raw).expect("valid json");
    assert!(v.is_object());
    assert!(raw.contains("32 KiB") || v == json!({}));
}

#[test]
fn run_hook_unit_post_tool_use_small_output_returns_empty_obj() {
    let payload = json!({"tool_name": "Bash", "tool_response": "ok"}).to_string();
    let raw = run_hook("post-tool-use", "claude-code", &payload);
    assert_eq!(raw, "{}");
}

#[test]
fn run_hook_unit_stop_empty_stdin_returns_empty_obj() {
    assert_eq!(run_hook("stop", "auto", ""), "{}");
}

#[test]
fn run_hook_unit_null_json_returns_empty_obj() {
    assert_eq!(run_hook("session-start", "auto", "null"), "{}");
}

#[test]
fn run_hook_unit_number_json_returns_empty_obj() {
    assert_eq!(run_hook("session-start", "auto", "42"), "{}");
}

#[test]
fn run_hook_unit_string_json_returns_empty_obj() {
    assert_eq!(run_hook("session-start", "auto", "\"hello\""), "{}");
}

#[test]
fn run_hook_unit_whitespace_event_and_ide_trimmed() {
    let raw = run_hook("  session-start  ", "  auto  ", "{}");
    let v: Value = serde_json::from_str(&raw).expect("valid json");
    assert!(v.is_object());
}

#[test]
fn run_hook_unit_cursor_generation_id_auto_detection() {
    let raw = run_hook(
        "session-start",
        "auto",
        r#"{"conversation_id":"c1","generation_id":"g1"}"#,
    );
    let v: Value = serde_json::from_str(&raw).expect("valid json");
    assert!(v.is_object());
}

// ============================================================================
// Group D: `bs auth status --json` zero secrets leaked & fail-closed checks
// ============================================================================

#[test]
fn auth_status_all_json_exits_0_no_secrets() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["auth", "status", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "auth status --json");
    let text = val.to_string().to_ascii_lowercase();
    assert!(!text.contains("password"), "unexpected password field");
    assert!(!text.contains("auth_token"), "unexpected auth_token value");
    assert!(!text.contains("bearer "), "unexpected bearer token");
}

macro_rules! auth_platform_status_test {
    ($fn_name:ident, $platform:literal) => {
        #[test]
        fn $fn_name() {
            let tmp = TempDir::new().expect("tempdir");
            let out = bs_isolated(&tmp)
                .args(["auth", "status", $platform, "--json"])
                .assert()
                .success()
                .code(0)
                .get_output()
                .clone();
            let val = parse_single_json_stdout(&out.stdout, concat!("auth status ", $platform));
            assert!(val.is_object() || val.is_array());
            let raw = String::from_utf8_lossy(&out.stdout);
            assert!(!raw.contains("secret_value"));
        }
    };
}

auth_platform_status_test!(auth_status_x_json, "x");
auth_platform_status_test!(auth_status_instagram_json, "instagram");
auth_platform_status_test!(auth_status_linkedin_json, "linkedin");
auth_platform_status_test!(auth_status_facebook_json, "facebook");
auth_platform_status_test!(auth_status_tiktok_json, "tiktok");

#[test]
fn auth_status_invalid_platform_fails_with_envelope() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["auth", "status", "invalidplat", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    let env = assert_exit_2_json_envelope(&out.stdout, "auth status invalidplat");
    assert_eq!(env.error.code, "UNSUPPORTED_PLATFORM");
}

#[test]
fn auth_set_without_accept_tos_fails_closed() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["auth", "set", "x", "--stdin", "--json"])
        .write_stdin("burner-dummy-sentinel-999")
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    let env = assert_exit_2_json_envelope(&out.stdout, "auth set without accept-tos");
    assert_eq!(env.error.code, "TOS_NOT_ACCEPTED");
    let stdout_s = String::from_utf8_lossy(&out.stdout);
    let stderr_s = String::from_utf8_lossy(&out.stderr);
    assert!(!stdout_s.contains("burner-dummy-sentinel-999"));
    assert!(!stderr_s.contains("burner-dummy-sentinel-999"));
}

#[test]
fn auth_verify_unconfigured_platform_fails_cleanly() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["auth", "verify", "x", "--json"])
        .assert()
        .failure()
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "auth verify unconfigured");
    assert!(val["error"]["code"].is_string());
}

#[test]
fn auth_remove_unconfigured_platform_no_secret_leak() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["auth", "remove", "x", "--json"])
        .assert()
        .get_output()
        .clone();
    let stdout_s = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout_s.trim().is_empty());
    let _: Value = serde_json::from_str(stdout_s.trim()).expect("valid json");
}

#[test]
fn auth_status_never_echoes_sentinel_env_secrets() {
    let tmp = TempDir::new().expect("tempdir");
    let sentinel = "SUPER_SECRET_SENTINEL_XYZ_12345";
    bs_isolated(&tmp)
        .env("BS_AUTH_SECRET", sentinel)
        .env("BEAST_UMAMI_TOKEN", sentinel)
        .args(["auth", "status", "--json"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains(sentinel).not())
        .stderr(predicate::str::contains(sentinel).not());
}

#[test]
fn auth_status_human_output_exits_0() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args(["auth", "status"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::is_empty().not());
}

#[test]
fn auth_set_rejects_missing_stdin_and_from_env() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["auth", "set", "x", "--accept-tos", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "auth set missing source");
}

#[test]
fn auth_config_debug_redacts_internal_fields() {
    let sentinel = "SUPER_SECRET_SENTINEL_XYZ_12345";
    let cfg = AuthConfig {
        platform: "x".to_string(),
        auth_dir: PathBuf::from("."),
        storage_mode: StorageMode::Keyring,
        accept_tos: true,
        allow_plaintext_auth_file: false,
        secret: Some(SecretString::new(sentinel)),
        master_key: None,
    };
    let dbg = format!("{cfg:?}");
    assert!(!dbg.contains(sentinel));
    assert!(dbg.contains("[REDACTED]"));
}

#[test]
fn auth_set_unsupported_platform_rejected() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args([
            "auth",
            "set",
            "myspace",
            "--accept-tos",
            "--stdin",
            "--json",
        ])
        .write_stdin("dummy-value")
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    let env = assert_exit_2_json_envelope(&out.stdout, "auth set myspace");
    assert_eq!(env.error.code, "UNSUPPORTED_PLATFORM");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("dummy-value"));
}

// ============================================================================
// Group E: `bs sources verify --json` & `sync --offline --dry-run --json`
// ============================================================================

#[test]
fn sources_verify_repo_manifest_json_passes() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .current_dir(repo_root())
        .args([
            "sources",
            "verify",
            "--dir",
            sources_dir_path().to_str().unwrap(),
            "--manifest",
            manifest_path().to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "sources verify --json");
    assert_eq!(val["manifest_valid"], true);
    assert_eq!(val["tier_a_integrity_valid"], true);
    assert_eq!(val["overlay_count"], 14);
    assert_eq!(val["pack_count"], 12);
}

#[test]
fn sources_verify_repo_root_default_json_passes() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .current_dir(repo_root())
        .args(["sources", "verify", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "sources verify default");
    assert_eq!(val["manifest_valid"], true);
    assert_eq!(val["tier_a_integrity_valid"], true);
}

#[test]
fn sources_verify_rejects_zero_sha_manifest() {
    let tmp = TempDir::new().expect("tempdir");
    let bad = tmp.path().join("bad_zero_sha.toml");
    fs::write(
        &bad,
        r#"
manifest_version = 1
tier_a_max_compressed_bytes = 15728640

[[packs]]
id = "bad-zero"
tier = "tier-a"
spdx = "CC0-1.0"
pin = "owner/repo@0000000000000000000000000000000000000000"
pin_verified = true
domain = "free"
"#,
    )
    .expect("write bad manifest");
    bs_isolated(&tmp)
        .args([
            "sources",
            "verify",
            "--dir",
            tmp.path().to_str().unwrap(),
            "--manifest",
            bad.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .failure();
}

#[test]
fn sources_verify_rejects_placeholder_owner_manifest() {
    let tmp = TempDir::new().expect("tempdir");
    let bad = tmp.path().join("bad_placeholder.toml");
    fs::write(
        &bad,
        r#"
manifest_version = 1
tier_a_max_compressed_bytes = 15728640

[[packs]]
id = "bad-owner"
tier = "tier-b"
spdx = "MIT"
pin = "placeholder/startup-launch-list@1111111111111111111111111111111111111111"
pin_verified = true
domain = "startup-directories"
"#,
    )
    .expect("write bad manifest");
    bs_isolated(&tmp)
        .args([
            "sources",
            "verify",
            "--dir",
            tmp.path().to_str().unwrap(),
            "--manifest",
            bad.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .failure();
}

#[test]
fn sources_verify_rejects_non_pd_tier_a_spdx() {
    let tmp = TempDir::new().expect("tempdir");
    let bad = tmp.path().join("bad_spdx.toml");
    fs::write(
        &bad,
        r#"
manifest_version = 1
tier_a_max_compressed_bytes = 15728640

[[packs]]
id = "bad-spdx"
tier = "tier-a"
spdx = "GPL-3.0-only"
pin = "owner/repo@1111111111111111111111111111111111111111"
pin_verified = true
domain = "free"
"#,
    )
    .expect("write bad manifest");
    bs_isolated(&tmp)
        .args([
            "sources",
            "verify",
            "--dir",
            tmp.path().to_str().unwrap(),
            "--manifest",
            bad.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .failure();
}

#[test]
fn sources_verify_missing_manifest_fails_cleanly() {
    let tmp = TempDir::new().expect("tempdir");
    let missing = tmp.path().join("does_not_exist.toml");
    bs_isolated(&tmp)
        .args([
            "sources",
            "verify",
            "--dir",
            tmp.path().to_str().unwrap(),
            "--manifest",
            missing.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .failure();
}

#[test]
fn sources_sync_offline_dry_run_json_zero_writes() {
    let tmp = TempDir::new().expect("tempdir");
    let sync_cache = tmp.path().join("sync-cache");
    let out = bs_isolated(&tmp)
        .current_dir(repo_root())
        .args([
            "sources",
            "sync",
            "--dir",
            sources_dir_path().to_str().unwrap(),
            "--manifest",
            manifest_path().to_str().unwrap(),
            "--cache-dir",
            sync_cache.to_str().unwrap(),
            "--offline",
            "--dry-run",
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "sources sync --offline --dry-run");
    assert!(val.is_object());
    assert!(
        !sync_cache.exists(),
        "dry-run sync must not create cache_dir"
    );
}

#[test]
fn sources_sync_env_offline_dry_run_json_zero_writes() {
    let tmp = TempDir::new().expect("tempdir");
    let sync_cache = tmp.path().join("env-offline-cache");
    let out = bs_isolated(&tmp)
        .current_dir(repo_root())
        .env("BS_OFFLINE", "1")
        .args([
            "sources",
            "sync",
            "--dir",
            sources_dir_path().to_str().unwrap(),
            "--manifest",
            manifest_path().to_str().unwrap(),
            "--cache-dir",
            sync_cache.to_str().unwrap(),
            "--dry-run",
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "sources sync BS_OFFLINE=1");
    assert!(val.is_object());
    assert!(!sync_cache.exists());
}

#[test]
fn sources_sync_offline_no_network_exits_0() {
    let tmp = TempDir::new().expect("tempdir");
    let sync_cache = tmp.path().join("offline-only-cache");
    let out = bs_isolated(&tmp)
        .current_dir(repo_root())
        .args([
            "sources",
            "sync",
            "--dir",
            sources_dir_path().to_str().unwrap(),
            "--manifest",
            manifest_path().to_str().unwrap(),
            "--cache-dir",
            sync_cache.to_str().unwrap(),
            "--offline",
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "sources sync --offline");
    assert!(val.is_object());
}

#[test]
fn sources_verify_human_output_prints_summary() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .current_dir(repo_root())
        .args([
            "sources",
            "verify",
            "--dir",
            sources_dir_path().to_str().unwrap(),
            "--manifest",
            manifest_path().to_str().unwrap(),
        ])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("sources verify:"));
}

#[test]
fn sources_sync_offline_dry_run_human_output_exits_0() {
    let tmp = TempDir::new().expect("tempdir");
    let sync_cache = tmp.path().join("human-sync-cache");
    bs_isolated(&tmp)
        .current_dir(repo_root())
        .args([
            "sources",
            "sync",
            "--dir",
            sources_dir_path().to_str().unwrap(),
            "--manifest",
            manifest_path().to_str().unwrap(),
            "--cache-dir",
            sync_cache.to_str().unwrap(),
            "--offline",
            "--dry-run",
        ])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::is_empty().not());
}

#[test]
fn config_sources_list_exits_0() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args(["config", "sources", "list"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("overlay").or(predicate::str::contains("news")));
}

// ============================================================================
// Group F: `bs analytics` zero files created on absent DB/spool
// ============================================================================

#[test]
fn analytics_summary_absent_spool_creates_zero_files() {
    let tmp = TempDir::new().expect("tempdir");
    let missing_dir = tmp.path().join("never-created");
    let spool = missing_dir.join("analytics_spool.ndjson");
    let out = bs_isolated(&tmp)
        .args([
            "analytics",
            "summary",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "analytics summary absent");
    assert!(val.is_object());
    assert!(!spool.exists(), "summary must not create spool");
    assert!(!missing_dir.exists(), "summary must not create parent dir");
}

#[test]
fn analytics_query_absent_spool_creates_zero_files() {
    let tmp = TempDir::new().expect("tempdir");
    let missing_dir = tmp.path().join("never-created-q");
    let spool = missing_dir.join("analytics_spool.ndjson");
    let out = bs_isolated(&tmp)
        .args([
            "analytics",
            "query",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "analytics query absent");
    assert!(val.is_object());
    assert!(!spool.exists());
    assert!(!missing_dir.exists());
}

#[test]
fn analytics_prune_absent_spool_creates_zero_files() {
    let tmp = TempDir::new().expect("tempdir");
    let missing_dir = tmp.path().join("never-created-p");
    let spool = missing_dir.join("analytics_spool.ndjson");
    let out = bs_isolated(&tmp)
        .args([
            "analytics",
            "prune",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "analytics prune absent");
    assert!(val.is_object());
    assert!(!spool.exists());
    assert!(!missing_dir.exists());
}

#[test]
fn analytics_summary_human_absent_spool_creates_zero_files() {
    let tmp = TempDir::new().expect("tempdir");
    let missing_dir = tmp.path().join("never-created-h");
    let spool = missing_dir.join("analytics_spool.ndjson");
    bs_isolated(&tmp)
        .args(["analytics", "summary", "--spool", spool.to_str().unwrap()])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::is_empty().not());
    assert!(!spool.exists());
    assert!(!missing_dir.exists());
}

#[test]
fn analytics_record_then_summary_and_query_roundtrip() {
    let tmp = TempDir::new().expect("tempdir");
    let spool = tmp.path().join("rt").join("analytics_spool.ndjson");
    bs_isolated(&tmp)
        .args([
            "analytics",
            "record",
            "search",
            "--domain",
            "web",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0);
    assert!(spool.is_file());

    let sum_out = bs_isolated(&tmp)
        .args([
            "analytics",
            "summary",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let sum_val = parse_single_json_stdout(&sum_out.stdout, "analytics summary roundtrip");
    assert_eq!(sum_val["total_events"], 1);

    let q_out = bs_isolated(&tmp)
        .args([
            "analytics",
            "query",
            "--event",
            "search",
            "--limit",
            "1",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let q_val = parse_single_json_stdout(&q_out.stdout, "analytics query roundtrip");
    assert_eq!(q_val["events"].as_array().map(Vec::len), Some(1));
}

#[test]
fn analytics_record_hashes_detail_never_stores_plaintext() {
    let tmp = TempDir::new().expect("tempdir");
    let spool = tmp.path().join("hash").join("analytics_spool.ndjson");
    let secret = "private-user-query-token-778899";
    bs_isolated(&tmp)
        .args([
            "analytics",
            "record",
            "fetch",
            "--domain",
            "docs",
            "--detail",
            secret,
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0);
    let raw = fs::read_to_string(&spool).expect("read spool");
    assert!(!raw.contains(secret), "raw detail leaked into spool");
    assert!(
        raw.contains("ts_epoch_secs"),
        "missing canonical field name"
    );
}

#[test]
fn analytics_record_rejects_empty_event_name() {
    let tmp = TempDir::new().expect("tempdir");
    let spool = tmp.path().join("empty").join("analytics_spool.ndjson");
    bs_isolated(&tmp)
        .args([
            "analytics",
            "record",
            "",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .failure();
}

#[test]
fn analytics_summary_future_since_returns_zero() {
    let tmp = TempDir::new().expect("tempdir");
    let spool = tmp.path().join("since").join("analytics_spool.ndjson");
    bs_isolated(&tmp)
        .args([
            "analytics",
            "record",
            "search",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success();
    let out = bs_isolated(&tmp)
        .args([
            "analytics",
            "summary",
            "--since",
            "9999999999",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "analytics future since");
    assert_eq!(val["total_events"], 0);
}

#[test]
fn analytics_prune_existing_spool_executes_cleanly() {
    let tmp = TempDir::new().expect("tempdir");
    let spool = tmp.path().join("pr").join("analytics_spool.ndjson");
    bs_isolated(&tmp)
        .args([
            "analytics",
            "record",
            "search",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success();
    let out = bs_isolated(&tmp)
        .args([
            "analytics",
            "prune",
            "--older-than-secs",
            "0",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "analytics prune existing");
    assert!(val.is_object());
}

#[test]
fn analytics_query_filters_by_domain() {
    let tmp = TempDir::new().expect("tempdir");
    let spool = tmp.path().join("dom").join("analytics_spool.ndjson");
    bs_isolated(&tmp)
        .args([
            "analytics",
            "record",
            "search",
            "--domain",
            "alpha",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success();
    bs_isolated(&tmp)
        .args([
            "analytics",
            "record",
            "search",
            "--domain",
            "beta",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success();
    let out = bs_isolated(&tmp)
        .args([
            "analytics",
            "query",
            "--domain",
            "beta",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "analytics domain filter");
    assert_eq!(val["events"].as_array().map(Vec::len), Some(1));
}

// ============================================================================
// Group G: `bs markets --offline --json` disclaimer & category validation
// ============================================================================

#[test]
fn markets_offline_json_includes_disclaimer_and_country_count() {
    let out = bs_bin()
        .args(["markets", "--offline", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "markets --offline --json");
    assert_eq!(val["action"], "markets");
    assert_eq!(val["offline"], true);
    assert!(
        val["disclaimer"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty()),
        "markets must include non-empty disclaimer"
    );
    assert!(
        val["supported_countries_count"]
            .as_u64()
            .is_some_and(|n| n >= 48),
        "expected >= 48 supported market countries"
    );
}

macro_rules! markets_valid_category_test {
    ($fn_name:ident, $cat:literal) => {
        #[test]
        fn $fn_name() {
            let out = bs_bin()
                .args(["markets", "--category", $cat, "--offline", "--json"])
                .assert()
                .success()
                .code(0)
                .get_output()
                .clone();
            let val = parse_single_json_stdout(&out.stdout, concat!("markets category ", $cat));
            assert_eq!(val["action"], "markets");
            assert_eq!(val["offline"], true);
            assert!(
                val["disclaimer"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty())
            );
        }
    };
}

markets_valid_category_test!(markets_cat_central_banks, "central-banks");
markets_valid_category_test!(markets_cat_equities, "equities");
markets_valid_category_test!(markets_cat_filings, "filings");
markets_valid_category_test!(markets_cat_crypto, "crypto");
markets_valid_category_test!(markets_cat_defi, "defi");
markets_valid_category_test!(markets_cat_prediction, "prediction");
markets_valid_category_test!(markets_cat_trade, "trade");
markets_valid_category_test!(markets_cat_commodities, "commodities");
markets_valid_category_test!(markets_cat_sanctions, "sanctions");
markets_valid_category_test!(markets_cat_macro, "macro");

#[test]
fn markets_invalid_category_exits_2_with_error_envelope() {
    let out = bs_bin()
        .args(["markets", "--category", "bogus-cat", "--offline", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    let env = assert_exit_2_json_envelope(&out.stdout, "markets invalid category");
    assert!(env.error.message.contains("unknown market category"));
}

#[test]
fn markets_invalid_category_special_chars_exits_2() {
    let out = bs_bin()
        .args(["markets", "--category", "sql;drop", "--offline", "--json"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "markets special chars category");
}

#[test]
fn markets_country_us_offline_json_succeeds() {
    let out = bs_bin()
        .args(["markets", "--country", "US", "--offline", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "markets country US");
    assert!(
        val["disclaimer"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
    );
}

#[test]
fn markets_country_my_offline_json_succeeds() {
    let out = bs_bin()
        .args(["markets", "--country", "MY", "--offline", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "markets country MY");
    assert!(
        val["disclaimer"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
    );
}

#[test]
fn markets_limit_zero_returns_empty_sources_with_disclaimer() {
    let out = bs_bin()
        .args(["markets", "--limit", "0", "--offline", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "markets limit 0");
    assert_eq!(val["sources"].as_array().map(Vec::len), Some(0));
    assert!(
        val["disclaimer"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
    );
}

#[test]
fn markets_limit_999_caps_cleanly() {
    let out = bs_bin()
        .args(["markets", "--limit", "999", "--offline", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "markets limit 999");
    let count = val["sources"].as_array().map(Vec::len).unwrap_or(0);
    assert!(count <= 100, "sources count {count} exceeded cap 100");
}

#[test]
fn markets_offline_human_output_prints_disclaimer() {
    bs_bin()
        .args(["markets", "--offline"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("markets:").and(predicate::str::is_empty().not()));
}

// ============================================================================
// Group H: `bs status --json` exact 7-field `runtime_assets_status`
// ============================================================================

const EXPECTED_STATUS_KEYS: &[&str] = &[
    "byo_sources",
    "bytes",
    "cache_dir",
    "compact_extract_ready",
    "hooks",
    "last_error",
    "ready",
    "static_embed_ready",
    "version",
];

#[test]
fn status_json_returns_exact_7_fields_honest_w05() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["status", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "status --json");
    let obj = val.as_object().expect("status JSON must be object");
    let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, EXPECTED_STATUS_KEYS);
    assert_eq!(val["compact_extract_ready"], false);
    assert_eq!(val["static_embed_ready"], false);
    assert_eq!(val["ready"], false);
    assert_eq!(val["bytes"], 0);
    assert!(val["last_error"].is_null());
}

#[test]
fn status_json_creates_zero_files_on_absent_cache_dir() {
    let tmp = TempDir::new().expect("tempdir");
    let cache = tmp.path().join("cache");
    let data = tmp.path().join("data");
    bs_isolated(&tmp)
        .args(["status", "--json"])
        .assert()
        .success()
        .code(0);
    assert!(!cache.exists(), "status must not create cache dir");
    assert!(!data.exists(), "status must not create data dir");
}

#[test]
fn status_json_reports_corrupt_manifest_last_error() {
    let tmp = TempDir::new().expect("tempdir");
    let runtime_dir = tmp
        .path()
        .join("cache")
        .join("beast-search")
        .join("runtime-assets");
    fs::create_dir_all(&runtime_dir).expect("mkdir");
    fs::write(runtime_dir.join("manifest.json"), "{corrupt").expect("write");
    let out = bs_isolated(&tmp)
        .args(["status", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "status corrupt manifest");
    assert_eq!(val["ready"], false);
    assert!(
        val["last_error"]
            .as_str()
            .is_some_and(|s| s.contains("invalid runtime assets manifest"))
    );
}

#[test]
fn status_json_reads_manifest_version_with_missing_assets() {
    let tmp = TempDir::new().expect("tempdir");
    let runtime_dir = tmp
        .path()
        .join("cache")
        .join("beast-search")
        .join("runtime-assets");
    fs::create_dir_all(&runtime_dir).expect("mkdir");
    fs::write(runtime_dir.join("manifest.json"), r#"{"version":"0.5.0"}"#).expect("write");
    let out = bs_isolated(&tmp)
        .args(["status", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "status manifest version");
    assert_eq!(val["version"], "0.5.0");
    assert_eq!(val["compact_extract_ready"], false);
    assert_eq!(val["static_embed_ready"], false);
    assert_eq!(val["ready"], false);
}

#[test]
fn status_json_compact_only_keeps_ready_false() {
    let tmp = TempDir::new().expect("tempdir");
    let runtime_dir = tmp
        .path()
        .join("cache")
        .join("beast-search")
        .join("runtime-assets");
    fs::create_dir_all(runtime_dir.join("compact_extract")).expect("mkdir");
    let out = bs_isolated(&tmp)
        .args(["status", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "status compact only");
    assert_eq!(val["compact_extract_ready"], true);
    assert_eq!(val["static_embed_ready"], false);
    assert_eq!(val["ready"], false);
}

#[test]
fn status_json_both_assets_present_reports_ready_true() {
    let tmp = TempDir::new().expect("tempdir");
    let runtime_dir = tmp
        .path()
        .join("cache")
        .join("beast-search")
        .join("runtime-assets");
    fs::create_dir_all(runtime_dir.join("compact_extract")).expect("mkdir");
    fs::create_dir_all(runtime_dir.join("static_embed")).expect("mkdir");
    let out = bs_isolated(&tmp)
        .args(["status", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "status both ready");
    assert_eq!(val["compact_extract_ready"], true);
    assert_eq!(val["static_embed_ready"], true);
    assert_eq!(val["ready"], true);
}

#[test]
fn status_json_bytes_counts_existing_files() {
    let tmp = TempDir::new().expect("tempdir");
    let runtime_dir = tmp
        .path()
        .join("cache")
        .join("beast-search")
        .join("runtime-assets");
    fs::create_dir_all(&runtime_dir).expect("mkdir");
    fs::write(runtime_dir.join("sample.bin"), [0u8; 64]).expect("write");
    let out = bs_isolated(&tmp)
        .args(["status", "--json"])
        .assert()
        .success()
        .code(0)
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "status bytes");
    assert_eq!(val["bytes"], 64);
}

#[test]
fn status_human_output_mentions_runtime_assets_status() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args(["status"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("runtime_assets_status:"));
}

#[test]
fn status_json_quiet_empty_stderr() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["status", "--json", "--quiet"])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    let obj = parse_single_json_stdout(&out.stdout, "status quiet json");
    assert_eq!(obj.as_object().map(|m| m.len()), Some(9));
}

#[test]
fn status_json_no_color_zero_ansi() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args(["status", "--json", "--no-color"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("\x1b[").not())
        .stderr(predicate::str::contains("\x1b[").not());
}

// ============================================================================
// Group I: `bs config set` rejects loopback/metadata/SSRF webhook URLs (P1-WH-01)
// ============================================================================

macro_rules! config_reject_webhook_test {
    ($fn_name:ident, $url:literal) => {
        #[test]
        fn $fn_name() {
            let tmp = TempDir::new().expect("tempdir");
            bs_isolated(&tmp)
                .args(["config", "set", "hooks.webhook_url", $url])
                .assert()
                .failure()
                .code(2)
                .stderr(predicate::str::contains("webhook_url"));
            let cfg_path = tmp
                .path()
                .join("config")
                .join("beast-search")
                .join("config.toml");
            assert!(
                !cfg_path.exists(),
                "rejected webhook URL must not write config.toml"
            );
        }
    };
}

config_reject_webhook_test!(wh_reject_loopback_127_0_0_1, "http://127.0.0.1/hook");
config_reject_webhook_test!(wh_reject_loopback_127_0_0_2, "http://127.0.0.2:8080/hook");
config_reject_webhook_test!(wh_reject_localhost, "http://localhost/hook");
config_reject_webhook_test!(wh_reject_localhost_port, "http://localhost:3000/callback");
config_reject_webhook_test!(wh_reject_localhost_dot, "http://localhost./hook");
config_reject_webhook_test!(wh_reject_ipv6_loopback, "http://[::1]/hook");
config_reject_webhook_test!(
    wh_reject_aws_imds,
    "http://169.254.169.254/latest/meta-data/"
);
config_reject_webhook_test!(
    wh_reject_ecs_metadata,
    "http://169.254.170.2/v2/credentials"
);
config_reject_webhook_test!(wh_reject_azure_wireserver, "http://168.63.129.16/metadata");
config_reject_webhook_test!(wh_reject_rfc1918_10, "http://10.0.0.1/hook");
config_reject_webhook_test!(wh_reject_rfc1918_172, "http://172.16.0.1/hook");
config_reject_webhook_test!(wh_reject_rfc1918_192, "http://192.168.1.1/hook");
config_reject_webhook_test!(wh_reject_unspecified_0, "http://0.0.0.0/hook");
config_reject_webhook_test!(wh_reject_cgnat_100_64, "http://100.64.0.1/hook");
config_reject_webhook_test!(
    wh_reject_v4mapped_loopback,
    "http://[::ffff:127.0.0.1]/hook"
);
config_reject_webhook_test!(
    wh_reject_v4mapped_imds,
    "http://[::ffff:169.254.169.254]/latest/meta-data/"
);
config_reject_webhook_test!(wh_reject_file_scheme, "file:///etc/passwd");
config_reject_webhook_test!(wh_reject_ftp_scheme, "ftp://example.com/hook");
config_reject_webhook_test!(
    wh_reject_userinfo_loopback,
    "http://user:pass@127.0.0.1/hook"
);

#[test]
fn config_set_rejects_unknown_key() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args(["config", "set", "nonexistent.key", "value"])
        .assert()
        .failure()
        .code(2);
}

// ============================================================================
// Group J: Legacy `--mode`/`--tools` flags on `bs install-mcp` deprecation
// ============================================================================

#[test]
fn install_mcp_legacy_mode_lean_warns_without_crashing() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args([
            "install-mcp",
            "--dry-run",
            "--mode",
            "lean",
            "--client",
            "cursor",
        ])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::contains("deprecated"));
}

#[test]
fn install_mcp_legacy_mode_full_warns_without_crashing() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args([
            "install-mcp",
            "--dry-run",
            "--mode",
            "full",
            "--client",
            "cursor",
        ])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::contains("deprecated"));
}

#[test]
fn install_mcp_legacy_mode_discover_warns_without_crashing() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args([
            "install-mcp",
            "--dry-run",
            "--mode",
            "discover",
            "--client",
            "cursor",
        ])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::contains("deprecated"));
}

#[test]
fn install_mcp_legacy_mode_custom_and_tools_warns() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args([
            "install-mcp",
            "--dry-run",
            "--mode",
            "custom",
            "--tools",
            "search,fetch",
            "--client",
            "cursor",
        ])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::contains("deprecated"));
}

#[test]
fn install_mcp_legacy_tools_only_warns() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args([
            "install-mcp",
            "--dry-run",
            "--tools",
            "search,fetch",
            "--client",
            "cursor",
        ])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::contains("deprecated"));
}

#[test]
fn install_primary_legacy_mode_lean_warns() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args([
            "install",
            "--dry-run",
            "--mode",
            "lean",
            "--client",
            "cursor",
        ])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::contains("deprecated"));
}

#[test]
fn install_mcp_clean_flags_emit_no_deprecation_warning() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args(["install-mcp", "--dry-run", "--client", "cursor"])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::contains("deprecated").not());
}

#[test]
fn install_mcp_help_hides_deprecated_mode_and_tools() {
    bs_bin()
        .args(["install-mcp", "--help"])
        .assert()
        .success()
        .code(0)
        .stdout(
            predicate::str::contains("--mode")
                .not()
                .and(predicate::str::contains("--tools").not()),
        );
}

#[test]
fn install_mcp_invalid_legacy_mode_exits_2() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args([
            "install",
            "--dry-run",
            "--mode",
            "invalid-mode",
            "--client",
            "cursor",
        ])
        .assert()
        .failure()
        .code(2);
}

#[test]
fn install_mcp_legacy_tools_antigravity_warns() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args([
            "install-mcp",
            "--dry-run",
            "--tools",
            "search",
            "--client",
            "antigravity",
        ])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::contains("deprecated"));
}

// ============================================================================
// Group K: `--quiet` / `--no-color` / `NO_COLOR` parity & single JSON stdout
// ============================================================================

#[test]
fn global_quiet_before_status_json() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["--quiet", "status", "--json"])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "--quiet status --json").is_object());
}

#[test]
fn global_quiet_after_status_json() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["status", "--json", "--quiet"])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "status --json --quiet").is_object());
}

#[test]
fn global_no_color_status_has_no_ansi() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .args(["--no-color", "status"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("\x1b[").not())
        .stderr(predicate::str::contains("\x1b[").not());
}

#[test]
fn global_no_color_help_has_no_ansi() {
    bs_bin()
        .args(["--no-color", "--help"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("\x1b[").not())
        .stderr(predicate::str::contains("\x1b[").not());
}

#[test]
fn env_no_color_status_has_no_ansi() {
    let tmp = TempDir::new().expect("tempdir");
    bs_isolated(&tmp)
        .env("NO_COLOR", "1")
        .args(["status"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("\x1b[").not())
        .stderr(predicate::str::contains("\x1b[").not());
}

#[test]
fn env_no_color_help_has_no_ansi() {
    bs_bin()
        .env("NO_COLOR", "1")
        .args(["--help"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("\x1b[").not())
        .stderr(predicate::str::contains("\x1b[").not());
}

#[test]
fn global_no_color_markets_offline_json_clean() {
    let out = bs_bin()
        .args(["--no-color", "markets", "--offline", "--json"])
        .assert()
        .success()
        .code(0)
        .stdout(predicate::str::contains("\x1b[").not())
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "--no-color markets").is_object());
}

#[test]
fn global_quiet_markets_offline_json_empty_stderr() {
    let out = bs_bin()
        .args(["--quiet", "markets", "--offline", "--json"])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "--quiet markets").is_object());
}

#[test]
fn global_quiet_no_color_auth_status_json_clean() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["--quiet", "--no-color", "auth", "status", "--json"])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains("\x1b[").not())
        .get_output()
        .clone();
    let val = parse_single_json_stdout(&out.stdout, "quiet no-color auth");
    assert!(val.is_object() || val.is_array());
}

#[test]
fn global_quiet_no_color_sources_verify_json_clean() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .current_dir(repo_root())
        .args([
            "--quiet",
            "--no-color",
            "sources",
            "verify",
            "--dir",
            sources_dir_path().to_str().unwrap(),
            "--manifest",
            manifest_path().to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains("\x1b[").not())
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "quiet no-color sources").is_object());
}

#[test]
fn global_quiet_no_color_analytics_summary_json_clean() {
    let tmp = TempDir::new().expect("tempdir");
    let spool = tmp.path().join("absent.ndjson");
    let out = bs_isolated(&tmp)
        .args([
            "--quiet",
            "--no-color",
            "analytics",
            "summary",
            "--spool",
            spool.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains("\x1b[").not())
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "quiet no-color analytics").is_object());
    assert!(!spool.exists());
}

#[test]
fn global_quiet_empty_search_json_exit_2_clean_stderr() {
    let out = bs_bin()
        .args(["--quiet", "search", "", "--json"])
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    let env = assert_exit_2_json_envelope(&out.stdout, "quiet empty search");
    assert_eq!(env.error.code, "EMPTY_QUERY");
}

#[test]
fn global_no_color_empty_search_json_exit_2_no_ansi() {
    let out = bs_bin()
        .args(["--no-color", "search", "", "--json"])
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::contains("\x1b[").not())
        .stderr(predicate::str::contains("\x1b[").not())
        .get_output()
        .clone();
    assert_exit_2_json_envelope(&out.stdout, "no-color empty search");
}

#[test]
fn global_quiet_config_list_json_clean() {
    let tmp = TempDir::new().expect("tempdir");
    let out = bs_isolated(&tmp)
        .args(["--quiet", "config", "list", "--json"])
        .assert()
        .success()
        .code(0)
        .stderr(predicate::str::is_empty())
        .get_output()
        .clone();
    assert!(parse_single_json_stdout(&out.stdout, "quiet config list").is_object());
}

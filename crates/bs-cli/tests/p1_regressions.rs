// SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]
//! Offline regression tests covering W04-W07 P1 fixes in `bs-cli` and `bs-core`.

use std::process::{Command, Output};

use bs_cli::config::{BsConfig, validate_webhook_url};
use bs_cli::input_heal::{KNOWN_GLOBAL_FLAGS, KNOWN_SUBCOMMANDS};
use bs_core::error_envelope::ErrorEnvelope;
use serde_json::Value;

fn run_bs(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bs"))
        .args(args)
        .output()
        .expect("failed to execute bs binary")
}

fn parse_nested_error_envelope(output: &Output, context: &str) -> (Value, ErrorEnvelope) {
    assert_eq!(
        output.status.code(),
        Some(2),
        "{context}: expected exit code 2, got {:?}\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let val: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
        panic!(
            "{context}: stdout was not valid JSON ({e}):\nstdout: {stdout}\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });

    assert_eq!(
        val.get("exit_code").and_then(Value::as_i64),
        Some(2),
        "{context}: expected JSON exit_code == 2, got {val}"
    );

    let err_obj = val
        .get("error")
        .and_then(Value::as_object)
        .unwrap_or_else(|| panic!("{context}: missing nested 'error' object in {val}"));

    assert!(
        err_obj
            .get("code")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty()),
        "{context}: expected non-empty error.code in {val}"
    );
    assert!(
        err_obj
            .get("message")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty()),
        "{context}: expected non-empty error.message in {val}"
    );
    assert_eq!(
        err_obj.get("retryable").and_then(Value::as_bool),
        Some(false),
        "{context}: expected error.retryable == false in {val}"
    );
    assert!(
        err_obj
            .get("hint")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty()),
        "{context}: expected non-empty error.hint in {val}"
    );

    let envelope: ErrorEnvelope = serde_json::from_value(val.clone())
        .unwrap_or_else(|e| panic!("{context}: failed to deserialize ErrorEnvelope ({e}): {val}"));
    assert_eq!(envelope.exit_code, Some(2));

    (val, envelope)
}

#[test]
fn h5_empty_search_json_exits_2_with_canonical_error_envelope() {
    let out = run_bs(&["search", "", "--json"]);
    let (val, env) = parse_nested_error_envelope(&out, "H5 empty search");
    assert_eq!(val["error"]["code"], "EMPTY_QUERY");
    assert_eq!(env.error.code, "EMPTY_QUERY");
    assert_eq!(env.error.field.as_deref(), Some("query"));
    assert!(!env.error.retryable);
    assert!(!env.error.hint.trim().is_empty());
}

#[test]
fn b14_clap_exit_2_errors_emit_nested_error_envelope_with_hints() {
    // 1. Unknown subcommand typo -> did_you_mean includes "search".
    let sub_out = run_bs(&["serach", "--json"]);
    let (_, sub_env) = parse_nested_error_envelope(&sub_out, "unknown subcommand 'serach'");
    assert_eq!(sub_env.error.code, "INVALID_SUBCOMMAND");
    assert!(
        sub_env
            .error
            .did_you_mean
            .as_deref()
            .is_some_and(|list| list.iter().any(|s| s == "search")),
        "expected did_you_mean to include 'search', got {:?}",
        sub_env.error.did_you_mean
    );
    assert!(
        sub_env.error.hint.to_ascii_lowercase().contains("search"),
        "expected hint to mention 'search', got {:?}",
        sub_env.error.hint
    );

    // 2. Unknown flag typo -> did_you_mean includes "--limit".
    let flag_out = run_bs(&["search", "rust", "--lmit", "5", "--json"]);
    let (_, flag_env) = parse_nested_error_envelope(&flag_out, "unknown flag '--lmit'");
    assert_eq!(flag_env.error.code, "INVALID_FLAG");
    assert!(
        flag_env
            .error
            .did_you_mean
            .as_deref()
            .is_some_and(|list| list.iter().any(|s| s == "--limit")),
        "expected did_you_mean to include '--limit', got {:?}",
        flag_env.error.did_you_mean
    );
    assert!(
        flag_env.error.hint.contains("--limit"),
        "expected hint to mention '--limit', got {:?}",
        flag_env.error.hint
    );

    // 3. Missing flag value (--limit at end so --json is not consumed as its value).
    let missing_out = run_bs(&["search", "rust", "--json", "--limit"]);
    let (_, missing_env) = parse_nested_error_envelope(&missing_out, "missing value for '--limit'");
    assert!(
        missing_env.error.hint.contains("--limit"),
        "expected hint to mention '--limit', got {:?}",
        missing_env.error.hint
    );

    // 4. Invalid flag value (--limit abc).
    let invalid_out = run_bs(&["search", "rust", "--limit", "abc", "--json"]);
    let (_, invalid_env) =
        parse_nested_error_envelope(&invalid_out, "invalid value 'abc' for '--limit'");
    assert!(
        invalid_env.error.hint.contains("--limit"),
        "expected hint to mention '--limit', got {:?}",
        invalid_env.error.hint
    );
}

#[test]
fn config_toml_warns_and_ignores_deprecated_local_ai_keys_without_crashing() {
    let dir = tempfile::tempdir().expect("tempdir");

    // Valid-typed legacy local_ai section containing all deprecated keys.
    let valid_legacy_path = dir.path().join("legacy_valid.toml");
    std::fs::write(
        &valid_legacy_path,
        r#"
mcp_mode = "lean"

[local_ai]
tier = "low"
extract_model_path = "/models/extract.bin"
ocr_fallback = true
vision_model_path = "/models/vision.bin"
"#,
    )
    .expect("write legacy_valid.toml");
    let cfg_valid =
        BsConfig::load_from(&valid_legacy_path).expect("valid legacy local_ai keys must load");
    assert_eq!(cfg_valid.mcp_mode, bs_cli::ConfigMcpMode::Lean);

    // Invalid/removed legacy local_ai values must also never crash config loading.
    let invalid_legacy_path = dir.path().join("legacy_invalid.toml");
    std::fs::write(
        &invalid_legacy_path,
        r#"
mcp_mode = "full"

[local_ai]
tier = "removed_future_tier"
extract_model_path = 12345
ocr_fallback = "yes_please"
vision_model_path = true
"#,
    )
    .expect("write legacy_invalid.toml");
    let cfg_invalid =
        BsConfig::load_from(&invalid_legacy_path).expect("invalid legacy local_ai must not crash");
    assert_eq!(cfg_invalid.mcp_mode, bs_cli::ConfigMcpMode::Full);
}

#[test]
fn validate_webhook_url_blocks_ssrf_targets_and_non_http_schemes() {
    for blocked in [
        "http://168.63.129.16/hook",
        "http://[3fff::1]/hook",
        "http://[2001:20::1]/hook",
        "http://[::ffff:127.0.0.1]/hook",
        "http://localhost/hook",
        "file:///etc/passwd",
    ] {
        assert!(
            validate_webhook_url(blocked).is_err(),
            "validate_webhook_url must reject {blocked}"
        );
    }

    assert!(validate_webhook_url("https://example.com/webhook").is_ok());
}

#[test]
fn known_global_flags_and_subcommands_include_p1_additions() {
    for flag in ["--quiet", "--no-color", "--wrap-untrusted"] {
        assert!(
            KNOWN_GLOBAL_FLAGS.contains(&flag),
            "KNOWN_GLOBAL_FLAGS missing '{flag}'"
        );
    }

    for subcmd in [
        "markets",
        "auth",
        "hook",
        "analytics",
        "sources",
        "vuln",
        "site-check",
        "skill-search",
        "mcp-search",
        "status",
    ] {
        assert!(
            KNOWN_SUBCOMMANDS.contains(&subcmd),
            "KNOWN_SUBCOMMANDS missing '{subcmd}'"
        );
    }
}

#[test]
fn help_text_documents_zero_limit_range_for_all_p1_commands() {
    for cmd in [
        "search-batch",
        "prospects",
        "legal",
        "safety",
        "shop",
        "deals",
    ] {
        let out = run_bs(&[cmd, "--help"]);
        assert!(
            out.status.success(),
            "'bs {cmd} --help' exited with {:?}: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains("(0..="),
            "'bs {cmd} --help' missing '(0..=' limit range documentation:\n{stdout}"
        );
    }
}

#[test]
fn main_json_preparse_handles_equals_true_and_double_dash() {
    // --json=true must trigger canonical nested JSON ErrorEnvelope on clap exit 2.
    let out_eq = run_bs(&["serach", "--json=true"]);
    let (_, env_eq) = parse_nested_error_envelope(&out_eq, "unknown subcommand with --json=true");
    assert_eq!(env_eq.error.code, "INVALID_SUBCOMMAND");

    // --json after `--` is a positional argument, not a flag; stdout must not be JSON envelope.
    let out_dd = run_bs(&["search", "--", "--json"]);
    assert!(
        !String::from_utf8_lossy(&out_dd.stdout)
            .trim_start()
            .starts_with("{\"error\""),
        "expected '--json' after '--' not to force JSON envelope, got stdout: {}",
        String::from_utf8_lossy(&out_dd.stdout)
    );
}

#[test]
fn h4_shop_and_deals_invalid_enum_emit_invalid_value_and_clean_human_stderr() {
    let shop_json = run_bs(&["shop", "oat milk", "--kind", "bogus", "--json"]);
    let (val, env) = parse_nested_error_envelope(&shop_json, "H4 shop --kind bogus --json");
    assert_eq!(env.error.code, "INVALID_VALUE");
    assert_eq!(val["error"]["field"], "kind");

    let deals_json = run_bs(&["deals", "laptop", "--category", "bogus", "--json"]);
    let (dval, denv) = parse_nested_error_envelope(&deals_json, "H4 deals --category bogus --json");
    assert_eq!(denv.error.code, "INVALID_VALUE");
    assert_eq!(dval["error"]["field"], "category");

    let shop_human = run_bs(&["shop", "oat milk", "--kind", "bogus"]);
    assert_eq!(shop_human.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&shop_human.stderr);
    assert!(
        !stderr.contains("\"error\":{"),
        "human stderr must not leak raw JSON envelope: {stderr}"
    );
}

#[test]
fn c1_c2_c3_limit_zero_short_circuits_offline() {
    let handle_out = run_bs(&["hunter", "octocat", "--handle", "--limit", "0", "--json"]);
    assert!(
        handle_out.status.success(),
        "C1 handle --limit 0 failed: {}",
        String::from_utf8_lossy(&handle_out.stderr)
    );
    let handle_val: Value =
        serde_json::from_slice(&handle_out.stdout).expect("C1 stdout must be valid JSON");
    assert_eq!(handle_val.as_array().map(Vec::len), Some(0));

    let ioc_out = run_bs(&["hunter", "--ioc", "--limit", "0", "--json"]);
    assert!(
        ioc_out.status.success(),
        "C2 ioc --limit 0 failed: {}",
        String::from_utf8_lossy(&ioc_out.stderr)
    );
    let ioc_val: Value =
        serde_json::from_slice(&ioc_out.stdout).expect("C2 stdout must be valid JSON");
    assert_eq!(ioc_val["entries"].as_array().map(Vec::len), Some(0));

    let docs_out = run_bs(&["docs", "rust", "--limit", "0", "--json"]);
    assert!(
        docs_out.status.success(),
        "C3 docs --limit 0 failed: {}",
        String::from_utf8_lossy(&docs_out.stderr)
    );
    let docs_val: Value =
        serde_json::from_slice(&docs_out.stdout).expect("C3 stdout must be valid JSON");
    assert_eq!(docs_val["chunks"].as_array().map(Vec::len), Some(0));
}

#[test]
fn c5_c6_c7_invalid_enums_and_empty_audit_keywords_exit_2() {
    for (label, args) in [
        (
            "C5 jobs --analyze invalid country",
            &[
                "jobs",
                "rust",
                "--analyze",
                "--country",
                "INVALID",
                "--json",
            ][..],
        ),
        (
            "C5 dataset --preview invalid source",
            &[
                "dataset",
                "rust",
                "--preview",
                "--source",
                "bogus",
                "--json",
            ][..],
        ),
        (
            "C6 fonts invalid category",
            &["fonts", "--category", "bogus", "--json"][..],
        ),
        (
            "C6 fonts invalid source",
            &["fonts", "--source", "bogus", "--json"][..],
        ),
        (
            "C6 fonts scale base-px 0",
            &["fonts", "--scale", "--base-px", "0", "--json"][..],
        ),
        (
            "C6 reddit invalid sort",
            &["reddit", "rust", "--sort", "bogus", "--json"][..],
        ),
        (
            "C6 reddit invalid time",
            &["reddit", "rust", "--time", "bogus", "--json"][..],
        ),
        (
            "C6 local invalid mode",
            &["local", "rust", "--mode", "bogus", "--json"][..],
        ),
        (
            "C6 design invalid cdp-url",
            &[
                "design",
                "https://example.com",
                "--cdp-url",
                "ftp://bad",
                "--json",
            ][..],
        ),
        (
            "C7 audit empty keywords",
            &["audit", "", "--keywords", "--json"][..],
        ),
    ] {
        let out = run_bs(args);
        parse_nested_error_envelope(&out, label);
    }
}

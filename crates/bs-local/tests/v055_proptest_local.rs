#![forbid(unsafe_code)]
//! v0.5.5 integration matrix and property-based tests for `bs-local`:
//! - `security`: drive-relative sensitive paths, ADS suffixes, reserved devices,
//!   traversal, safe paths, and `allow_local_roots` boundary checks
//! - `watch`: `WatchSelector` (`Css`, `JsonPath`, `Preset`, `FullText`),
//!   `build_selector_diff_report` ordering invariants, and
//!   `record_page_snapshot_with_selector` persistence round-trips

use std::path::Path;

use bs_local::error::LocalError;
use bs_local::security::{SecurityPolicy, is_sensitive_path};
use bs_local::watch::{
    WatchAlertKind, WatchSelector, WatchSelectorKind, WatchStateStore, build_selector_diff_report,
    evaluate_watch_selector,
};
use proptest::prelude::*;
use tempfile::tempdir;

// ---------------------------------------------------------------------------
// 1. security::is_sensitive_path — drive-relative sensitive paths (17 tests)
// ---------------------------------------------------------------------------
macro_rules! drive_relative_sensitive_tests {
    ($($name:ident => $path:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(
                    is_sensitive_path(Path::new($path)),
                    "expected drive-relative sensitive path '{}' to be denied",
                    $path
                );
            }
        )+
    };
}

drive_relative_sensitive_tests! {
    sec_drvrel_c_env => "C:.env",
    sec_drvrel_c_lower_env_local => "c:.env.local",
    sec_drvrel_d_env_prod => "D:.env.production",
    sec_drvrel_e_envrc => "E:.envrc",
    sec_drvrel_c_env_ads => "C:.env::$DATA",
    sec_drvrel_d_creds_json => "D:credentials.json",
    sec_drvrel_f_secrets_yaml => "F:secrets.yaml",
    sec_drvrel_c_con => "C:CON",
    sec_drvrel_d_prn => "D:prn",
    sec_drvrel_e_nul => "E:NUL",
    sec_drvrel_c_com1 => "C:COM1",
    sec_drvrel_d_lpt9 => "D:LPT9",
    sec_drvrel_c_con_ext_ads => "C:con.txt::$DATA",
    sec_drvrel_c_id_rsa => "C:id_rsa",
    sec_drvrel_d_mcp_json => "D:mcp.json",
    sec_drvrel_c_pem => "C:server.pem",
    sec_drvrel_d_key => "D:private.key",
}

// ---------------------------------------------------------------------------
// 2. security::is_sensitive_path — ADS, trailing dots/spaces, verbatim (12 tests)
// ---------------------------------------------------------------------------
macro_rules! ads_and_prefix_sensitive_tests {
    ($($name:ident => $path:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(
                    is_sensitive_path(Path::new($path)),
                    "expected path '{}' to be denied",
                    $path
                );
            }
        )+
    };
}

ads_and_prefix_sensitive_tests! {
    sec_ads_env_data => r"C:\app\.env::$DATA",
    sec_ads_env_custom_stream => r"C:\app\.env:secret:$DATA",
    sec_ads_creds_stream => r"C:\app\credentials.json:stream:$DATA",
    sec_ads_id_ed25519 => r"C:\Users\dev\.ssh\id_ed25519::$DATA",
    sec_trailing_dot_env => r"C:\app\.env.",
    sec_trailing_dots_spaces_env => r"C:\app\.env. . ",
    sec_trailing_dot_creds => r"C:\app\credentials.json.",
    sec_verbatim_ssh => r"\\?\C:\Users\dev\.ssh\id_rsa",
    sec_verbatim_aws_ads => r"\\?\C:\Users\dev\.aws\credentials::$DATA",
    sec_verbatim_unc_env => r"\\?\UNC\server\share\.env",
    sec_device_prefix_env => r"\\.\C:\app\.env",
    sec_device_prefix_ssh => r"\\.\C:\app\.ssh\id_ed25519",
}

// ---------------------------------------------------------------------------
// 3. security::is_sensitive_path — dirs & multi-segment subpaths (15 tests)
// ---------------------------------------------------------------------------
macro_rules! dir_and_subpath_sensitive_tests {
    ($($name:ident => $path:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(
                    is_sensitive_path(Path::new($path)),
                    "expected dir/subpath '{}' to be denied",
                    $path
                );
            }
        )+
    };
}

dir_and_subpath_sensitive_tests! {
    sec_dir_git => "/repo/.git/config",
    sec_dir_ssh => "/home/u/.ssh/config",
    sec_dir_gnupg => "/home/u/.gnupg/secring.gpg",
    sec_dir_aws => "/home/u/.aws/credentials",
    sec_dir_kube => "/home/u/.kube/config",
    sec_dir_azure => "/home/u/.azure/accessTokens.json",
    sec_dir_gcloud => "/home/u/.gcloud/creds.json",
    sec_sub_docker => "/home/u/.docker/config.json",
    sec_sub_config_gcloud => "/home/u/.config/gcloud/properties",
    sec_sub_gh_hosts => "/home/u/.config/gh/hosts.yml",
    sec_sub_codex_auth => "/home/u/.codex/auth.json",
    sec_sub_claude_creds => "/home/u/.claude/.credentials.json",
    sec_sub_bs_config => "/home/u/.config/bs/config.toml",
    sec_sub_mac_keychains => "/Users/u/Library/Keychains/login.keychain-db",
    sec_sub_linux_keyrings => "/home/u/.local/share/keyrings/login.keyring",
}

// ---------------------------------------------------------------------------
// 4. security::is_sensitive_path — safe paths (12 tests)
// ---------------------------------------------------------------------------
macro_rules! safe_path_tests {
    ($($name:ident => $path:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(
                    !is_sensitive_path(Path::new($path)),
                    "expected safe path '{}' to be allowed",
                    $path
                );
            }
        )+
    };
}

safe_path_tests! {
    sec_safe_readme => "/repo/README.md",
    sec_safe_drvrel_readme => "C:README.md",
    sec_safe_main_rs => "/repo/src/main.rs",
    sec_safe_config_rs => "/repo/src/config.rs",
    sec_safe_console_rs => "/repo/src/console.rs",
    sec_safe_keychain_rs => "/repo/src/keychain.rs",
    sec_safe_mcp_rs => "/repo/src/mcp.rs",
    sec_safe_com10 => "/repo/com10.txt",
    sec_safe_docs_guide => r"C:\repo\docs\guide.md",
    sec_safe_cargo_toml => r"D:\projects\app\Cargo.toml",
    sec_safe_integration_test => "/repo/tests/integration.rs",
    sec_safe_logo_png => "/repo/assets/logo.png",
}

// ---------------------------------------------------------------------------
// 5. SecurityPolicy allow_local_roots boundary checks (8 tests)
// ---------------------------------------------------------------------------
#[test]
fn policy_empty_roots_fails_closed() {
    let dir = tempdir().unwrap();
    let policy = SecurityPolicy::new(vec![]);
    assert!(matches!(
        policy.validate_root(dir.path()),
        Err(LocalError::RootNotAllowed(_))
    ));
}

#[test]
fn policy_allows_subdir_inside_root() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("src");
    std::fs::create_dir_all(&sub).unwrap();
    let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
    let validated = policy.validate_root(&sub).unwrap();
    assert!(!validated.to_string_lossy().starts_with(r"\\?\"));
}

#[test]
fn policy_denies_outside_root() {
    let allowed = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let policy = SecurityPolicy::new(vec![allowed.path().to_path_buf()]);
    assert!(matches!(
        policy.validate_root(outside.path()),
        Err(LocalError::RootNotAllowed(_))
    ));
}

#[test]
fn policy_denies_dotdot_traversal_escape() {
    let parent = tempdir().unwrap();
    let allowed = parent.path().join("allowed");
    let secret = parent.path().join("secret");
    std::fs::create_dir_all(&allowed).unwrap();
    std::fs::create_dir_all(&secret).unwrap();
    let policy = SecurityPolicy::new(vec![allowed.clone()]);
    let escape = allowed.join("..").join("secret").join("data.txt");
    assert!(matches!(
        policy.validate_path(&escape),
        Err(LocalError::RootNotAllowed(_))
    ));
}

#[test]
fn policy_denies_sibling_prefix_collision() {
    let parent = tempdir().unwrap();
    let app = parent.path().join("app");
    let app2 = parent.path().join("app2");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&app2).unwrap();
    let policy = SecurityPolicy::new(vec![app]);
    assert!(matches!(
        policy.validate_path(&app2.join("notes.txt")),
        Err(LocalError::RootNotAllowed(_))
    ));
}

#[test]
fn policy_denies_sensitive_file_inside_allowed_root() {
    let dir = tempdir().unwrap();
    let env_file = dir.path().join(".env");
    std::fs::write(&env_file, "TOKEN=abc").unwrap();
    let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
    assert!(matches!(
        policy.validate_path(&env_file),
        Err(LocalError::SensitivePathDenied(_))
    ));
}

#[test]
fn policy_denies_sensitive_dir_inside_allowed_root() {
    let dir = tempdir().unwrap();
    let git_dir = dir.path().join(".git");
    std::fs::create_dir_all(&git_dir).unwrap();
    let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
    assert!(matches!(
        policy.validate_root(&git_dir),
        Err(LocalError::SensitivePathDenied(_))
    ));
}

#[test]
fn policy_validate_root_rejects_regular_file() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("file.txt");
    std::fs::write(&file, "hello").unwrap();
    let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
    assert!(matches!(
        policy.validate_root(&file),
        Err(LocalError::InvalidRoot(_))
    ));
}

// ---------------------------------------------------------------------------
// 6. WatchSelector extraction matrix (20 tests)
// ---------------------------------------------------------------------------
const SAMPLE_JSON: &str = r#"{
    "store": {
        "name": "Beast Books",
        "items": [
            { "title": "Rust", "price": 29.99 },
            { "title": "Systems", "price": 39.50 }
        ]
    }
}"#;

const SAMPLE_HTML: &str = r#"
<html><body>
  <h1 id="hero">Launch Day</h1>
  <h2>Highlights</h2>
  <a href="/docs">Docs</a>
  <a href="/blog">Blog</a>
  <span class="price featured">$19.99</span>
  <span class="price">$49.00</span>
  <p class="status">In Stock</p>
</body></html>
"#;

macro_rules! watch_selector_tests {
    ($($name:ident => $sel:expr, $body:expr, $matched:expr, $expected:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let res = evaluate_watch_selector(&$sel, $body);
                assert_eq!(res.matched, $matched);
                let expected: Vec<String> = $expected.into_iter().map(String::from).collect();
                assert_eq!(res.extracted, expected);
                assert_eq!(res.fingerprint_sha256.len(), 64);
                assert!(res.fingerprint_sha256.chars().all(|c| c.is_ascii_hexdigit()));
            }
        )+
    };
}

watch_selector_tests! {
    ws_json_scalar => WatchSelector::json_path("$.store.name"), SAMPLE_JSON, true, vec!["Beast Books"],
    ws_json_array_index => WatchSelector::json_path("$.store.items[0].price"), SAMPLE_JSON, true, vec!["29.99"],
    ws_json_array_index_1 => WatchSelector::json_path("$.store.items[1].title"), SAMPLE_JSON, true, vec!["Systems"],
    ws_json_wildcard => WatchSelector::json_path("$.store.items[*].price"), SAMPLE_JSON, true, vec!["29.99", "39.5"],
    ws_json_missing_key => WatchSelector::json_path("$.store.missing"), SAMPLE_JSON, false, Vec::<&str>::new(),
    ws_json_oob_index => WatchSelector::json_path("$.store.items[9].price"), SAMPLE_JSON, false, Vec::<&str>::new(),
    ws_json_invalid_body => WatchSelector::json_path("$.price"), "{not json", false, Vec::<&str>::new(),
    ws_css_id => WatchSelector::css("#hero"), SAMPLE_HTML, true, vec!["Launch Day"],
    ws_css_class => WatchSelector::css(".price"), SAMPLE_HTML, true, vec!["$19.99", "$49.00"],
    ws_css_tag_class => WatchSelector::css("span.price"), SAMPLE_HTML, true, vec!["$19.99", "$49.00"],
    ws_css_multi_class => WatchSelector::css("span.price.featured"), SAMPLE_HTML, true, vec!["$19.99"],
    ws_css_tag_p => WatchSelector::css("p.status"), SAMPLE_HTML, true, vec!["In Stock"],
    ws_css_missing => WatchSelector::css(".nonexistent"), SAMPLE_HTML, false, Vec::<&str>::new(),
    ws_css_empty_expr => WatchSelector::css(""), SAMPLE_HTML, false, Vec::<&str>::new(),
    ws_preset_headings => WatchSelector::preset("headings"), SAMPLE_HTML, true, vec!["Launch Day", "Highlights"],
    ws_preset_links => WatchSelector::preset("links"), SAMPLE_HTML, true, vec!["Docs", "Blog"],
    ws_preset_prices => WatchSelector::preset("prices"), SAMPLE_HTML, true, vec!["$19.99", "$49.00"],
    ws_preset_unknown => WatchSelector::preset("does_not_exist"), SAMPLE_HTML, false, Vec::<&str>::new(),
    ws_full_text_norm => WatchSelector::full_text(), "  hello \n\t  world  ", true, vec!["hello world"],
    ws_full_text_empty => WatchSelector::full_text(), "   \n\t  ", false, Vec::<&str>::new(),
}

// ---------------------------------------------------------------------------
// 7. build_selector_diff_report invariants (14 tests)
// ---------------------------------------------------------------------------
#[test]
fn diff_report_none_to_empty_is_same() {
    let r = build_selector_diff_report(&WatchSelector::full_text(), None, &[], false);
    assert_eq!(r.status, "same");
    assert_eq!(r.added_lines, 0);
    assert_eq!(r.removed_lines, 0);
    assert_eq!(r.unchanged_lines, 0);
    assert!(r.entries.is_empty());
    assert!(r.summary.is_empty());
}

#[test]
fn diff_report_none_to_items_is_new_ordered() {
    let next = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let r = build_selector_diff_report(&WatchSelector::css(".x"), None, &next, true);
    assert_eq!(r.status, "new");
    assert_eq!(r.added_lines, 3);
    assert_eq!(r.removed_lines, 0);
    assert_eq!(r.unchanged_lines, 0);
    assert_eq!(r.entries.len(), 3);
    for (i, e) in r.entries.iter().enumerate() {
        assert_eq!(e.index, i);
        assert_eq!(e.change, "added");
        assert!(e.before.is_none());
        assert_eq!(e.after.as_deref(), Some(next[i].as_str()));
    }
    assert!(r.summary.starts_with("--- prev\n+++ next\n"));
}

#[test]
fn diff_report_same_items_is_same() {
    let next = vec!["$10".to_string(), "$20".to_string()];
    let r =
        build_selector_diff_report(&WatchSelector::css(".price"), Some("$10\n$20"), &next, true);
    assert_eq!(r.status, "same");
    assert_eq!(r.unchanged_lines, 2);
    assert_eq!(r.added_lines, 0);
    assert_eq!(r.removed_lines, 0);
    assert!(r.summary.is_empty());
    assert!(r.entries.iter().all(|e| e.change == "unchanged"));
}

#[test]
fn diff_report_some_to_empty_is_removed() {
    let r = build_selector_diff_report(&WatchSelector::css(".price"), Some("$10\n$20"), &[], false);
    assert_eq!(r.status, "removed");
    assert_eq!(r.removed_lines, 2);
    assert_eq!(r.added_lines, 0);
    assert_eq!(r.unchanged_lines, 0);
    assert_eq!(r.entries[0].change, "removed");
    assert_eq!(r.entries[0].before.as_deref(), Some("$10"));
    assert!(r.entries[0].after.is_none());
    assert_eq!(r.entries[1].change, "removed");
    assert!(r.summary.contains("-$10"));
    assert!(r.summary.contains("-$20"));
}

#[test]
fn diff_report_single_line_changed() {
    let next = vec!["$15".to_string()];
    let r = build_selector_diff_report(
        &WatchSelector::json_path("$.price"),
        Some("$10"),
        &next,
        true,
    );
    assert_eq!(r.status, "changed");
    assert_eq!(r.added_lines, 1);
    assert_eq!(r.removed_lines, 1);
    assert_eq!(r.unchanged_lines, 0);
    assert_eq!(r.entries[0].change, "changed");
    assert_eq!(r.entries[0].before.as_deref(), Some("$10"));
    assert_eq!(r.entries[0].after.as_deref(), Some("$15"));
}

#[test]
fn diff_report_mixed_unchanged_changed_added() {
    let next = vec![
        "a".to_string(),
        "B".to_string(),
        "c".to_string(),
        "d".to_string(),
    ];
    let r = build_selector_diff_report(
        &WatchSelector::preset("headings"),
        Some("a\nb\nc"),
        &next,
        true,
    );
    assert_eq!(r.status, "changed");
    assert_eq!(r.unchanged_lines, 2);
    assert_eq!(r.removed_lines, 1);
    assert_eq!(r.added_lines, 2);
    assert_eq!(
        r.entries
            .iter()
            .map(|e| e.change.as_str())
            .collect::<Vec<_>>(),
        vec!["unchanged", "changed", "unchanged", "added"]
    );
}

#[test]
fn diff_report_mixed_unchanged_and_removed_tail() {
    let next = vec!["x".to_string()];
    let r = build_selector_diff_report(&WatchSelector::css("li"), Some("x\ny\nz"), &next, true);
    assert_eq!(r.status, "changed");
    assert_eq!(r.unchanged_lines, 1);
    assert_eq!(r.removed_lines, 2);
    assert_eq!(r.added_lines, 0);
    assert_eq!(
        r.entries
            .iter()
            .map(|e| e.change.as_str())
            .collect::<Vec<_>>(),
        vec!["unchanged", "removed", "removed"]
    );
}

#[test]
fn diff_report_preserves_selector_metadata() {
    let sel = WatchSelector::json_path("$.offers[0].amount");
    let r = build_selector_diff_report(&sel, None, &["42".to_string()], true);
    assert_eq!(r.selector.kind, WatchSelectorKind::JsonPath);
    assert_eq!(r.selector.expression, "$.offers[0].amount");
}

#[test]
fn diff_report_empty_previous_string_with_next_is_new() {
    let r = build_selector_diff_report(
        &WatchSelector::full_text(),
        Some(""),
        &["hi".to_string()],
        true,
    );
    assert_eq!(r.status, "changed");
    assert_eq!(r.added_lines, 1);
    assert_eq!(r.removed_lines, 0);
    assert_eq!(r.entries[0].change, "added");
}

#[test]
fn diff_report_entry_indices_strictly_monotonic() {
    let next = vec!["1", "2", "3", "4", "5"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
    let r = build_selector_diff_report(&WatchSelector::css("p"), Some("1\n0\n3"), &next, true);
    let indices: Vec<usize> = r.entries.iter().map(|e| e.index).collect();
    assert_eq!(indices, vec![0, 1, 2, 3, 4]);
}

#[test]
fn diff_report_summary_has_expected_prefixes_when_changed() {
    let r = build_selector_diff_report(
        &WatchSelector::css("span"),
        Some("old"),
        &["new".to_string()],
        true,
    );
    let lines: Vec<&str> = r.summary.lines().collect();
    assert_eq!(lines[0], "--- prev");
    assert_eq!(lines[1], "+++ next");
    assert_eq!(lines[2], "-old");
    assert_eq!(lines[3], "+new");
}

#[test]
fn diff_report_serde_round_trip() {
    let r = build_selector_diff_report(
        &WatchSelector::preset("prices"),
        Some("$10"),
        &["$9".to_string(), "$12".to_string()],
        true,
    );
    let encoded = serde_json::to_string(&r).unwrap();
    let decoded: bs_local::watch::SelectorDiffReport = serde_json::from_str(&encoded).unwrap();
    assert_eq!(r, decoded);
}

#[test]
fn watch_selector_kind_serde_snake_case() {
    assert_eq!(
        serde_json::to_string(&WatchSelectorKind::JsonPath).unwrap(),
        "\"json_path\""
    );
    assert_eq!(
        serde_json::to_string(&WatchSelectorKind::Css).unwrap(),
        "\"css\""
    );
    assert_eq!(
        serde_json::to_string(&WatchSelectorKind::Preset).unwrap(),
        "\"preset\""
    );
    assert_eq!(
        serde_json::to_string(&WatchSelectorKind::FullText).unwrap(),
        "\"full_text\""
    );
}

#[test]
fn diff_report_unicode_lines_handled_cleanly() {
    let next = vec!["€19.99".to_string(), "日本語".to_string()];
    let r = build_selector_diff_report(
        &WatchSelector::css(".p"),
        Some("€29.99\n日本語"),
        &next,
        true,
    );
    assert_eq!(r.status, "changed");
    assert_eq!(r.unchanged_lines, 1);
    assert_eq!(r.entries[0].before.as_deref(), Some("€29.99"));
    assert_eq!(r.entries[0].after.as_deref(), Some("€19.99"));
}

// ---------------------------------------------------------------------------
// 8. record_page_snapshot_with_selector persistence round-trips (10 tests)
// ---------------------------------------------------------------------------
#[test]
fn persist_css_selector_baseline_same_changed_removed() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("state.json");
    let store = WatchStateStore::new(&path);
    let sel = WatchSelector::css("span.price");

    let (a1, r1) = store
        .record_page_snapshot_with_selector("k", r#"<span class="price">$50</span>"#, &sel, 10)
        .unwrap();
    assert!(a1.is_none());
    assert_eq!(r1.status, "new");

    // Fresh store instance verifies persistence on disk.
    let store2 = WatchStateStore::new(&path);
    let (a2, r2) = store2
        .record_page_snapshot_with_selector(
            "k",
            r#"<div>noise</div><span class="price">$50</span>"#,
            &sel,
            20,
        )
        .unwrap();
    assert!(a2.is_none());
    assert_eq!(r2.status, "same");

    let (a3, r3) = store2
        .record_page_snapshot_with_selector("k", r#"<span class="price">$40</span>"#, &sel, 30)
        .unwrap();
    assert!(matches!(
        a3.as_ref().map(|a| &a.kind),
        Some(WatchAlertKind::PageDiff { .. })
    ));
    assert_eq!(r3.status, "changed");

    let (a4, r4) = store2
        .record_page_snapshot_with_selector("k", r#"<div>gone</div>"#, &sel, 40)
        .unwrap();
    assert!(a4.is_some());
    assert_eq!(r4.status, "removed");
    assert!(!r4.matched);
}

#[test]
fn persist_json_path_selector_round_trip() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("json.json");
    let store = WatchStateStore::new(&path);
    let sel = WatchSelector::json_path("$.data.status");

    let (_, r1) = store
        .record_page_snapshot_with_selector("api", r#"{"data":{"status":"ok"}}"#, &sel, 100)
        .unwrap();
    assert_eq!(r1.status, "new");

    let reloaded = WatchStateStore::new(&path).load().unwrap();
    assert_eq!(
        reloaded.items["api"].last_page_extracted.as_deref(),
        Some("ok")
    );

    let (a2, r2) = WatchStateStore::new(&path)
        .record_page_snapshot_with_selector("api", r#"{"data":{"status":"degraded"}}"#, &sel, 200)
        .unwrap();
    assert!(a2.is_some());
    assert_eq!(r2.status, "changed");
    assert_eq!(r2.entries[0].before.as_deref(), Some("ok"));
    assert_eq!(r2.entries[0].after.as_deref(), Some("degraded"));
}

#[test]
fn persist_preset_headings_round_trip() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("preset.json"));
    let sel = WatchSelector::preset("headings");

    let (_, r1) = store
        .record_page_snapshot_with_selector("doc", "<h1>v1</h1><h2>Intro</h2>", &sel, 1)
        .unwrap();
    assert_eq!(r1.status, "new");
    assert_eq!(r1.added_lines, 2);

    let (a2, r2) = store
        .record_page_snapshot_with_selector("doc", "<h1>v2</h1><h2>Intro</h2>", &sel, 2)
        .unwrap();
    assert!(a2.is_some());
    assert_eq!(r2.status, "changed");
    assert_eq!(r2.unchanged_lines, 1);
    assert_eq!(r2.entries[0].change, "changed");
    assert_eq!(r2.entries[1].change, "unchanged");
}

#[test]
fn persist_full_text_whitespace_only_change_is_same() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("ft.json"));
    let sel = WatchSelector::full_text();

    let (a1, r1) = store
        .record_page_snapshot_with_selector("p", "hello   world", &sel, 1)
        .unwrap();
    assert!(a1.is_none());
    assert_eq!(r1.status, "new");

    let (a2, r2) = store
        .record_page_snapshot_with_selector("p", "\nhello\tworld\n", &sel, 2)
        .unwrap();
    assert!(a2.is_none());
    assert_eq!(r2.status, "same");
}

#[test]
fn persist_multiple_keys_are_isolated() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("multi.json"));
    let sel = WatchSelector::css(".v");

    store
        .record_page_snapshot_with_selector("a", r#"<span class="v">1</span>"#, &sel, 1)
        .unwrap();
    store
        .record_page_snapshot_with_selector("b", r#"<span class="v">2</span>"#, &sel, 1)
        .unwrap();

    let state = store.load().unwrap();
    assert_eq!(state.items.len(), 2);
    assert_eq!(state.items["a"].last_page_extracted.as_deref(), Some("1"));
    assert_eq!(state.items["b"].last_page_extracted.as_deref(), Some("2"));
}

#[test]
fn persist_no_leftover_tmp_files_after_selector_writes() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("clean.json"));
    let sel = WatchSelector::json_path("$.x");

    for i in 0..5 {
        store
            .record_page_snapshot_with_selector("k", &format!(r#"{{"x":{i}}}"#), &sel, i)
            .unwrap();
    }
    let tmps: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(tmps.is_empty(), "leftover tmp files: {tmps:?}");
}

#[test]
fn persist_updates_last_observed_at_unix() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("ts.json"));
    let sel = WatchSelector::css("b");

    store
        .record_page_snapshot_with_selector("k", "<b>one</b>", &sel, 1234)
        .unwrap();
    store
        .record_page_snapshot_with_selector("k", "<b>one</b>", &sel, 5678)
        .unwrap();
    let state = store.load().unwrap();
    assert_eq!(state.items["k"].last_observed_at_unix, 5678);
}

#[test]
fn persist_excerpt_populated_from_extracted_text() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("ex.json"));
    let sel = WatchSelector::css("span");

    store
        .record_page_snapshot_with_selector("k", "<span>alpha</span><span>beta</span>", &sel, 1)
        .unwrap();
    let state = store.load().unwrap();
    assert_eq!(
        state.items["k"].last_page_excerpt.as_deref(),
        Some("alpha beta")
    );
}

#[test]
fn persist_missing_selector_on_first_run_does_not_alert() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("miss.json"));
    let sel = WatchSelector::css(".missing");

    let (a1, r1) = store
        .record_page_snapshot_with_selector("k", "<div>hello</div>", &sel, 1)
        .unwrap();
    assert!(a1.is_none());
    assert!(!r1.matched);
    assert_eq!(r1.status, "same");
}

#[test]
fn persist_sha256_changes_only_when_extracted_changes() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("sha.json"));
    let sel = WatchSelector::css(".target");

    store
        .record_page_snapshot_with_selector(
            "k",
            r#"<div>a</div><span class="target">ok</span>"#,
            &sel,
            1,
        )
        .unwrap();
    let sha1 = store.load().unwrap().items["k"].last_page_sha256.clone();

    store
        .record_page_snapshot_with_selector(
            "k",
            r#"<div>b</div><span class="target">ok</span>"#,
            &sel,
            2,
        )
        .unwrap();
    let sha2 = store.load().unwrap().items["k"].last_page_sha256.clone();
    assert_eq!(sha1, sha2);

    store
        .record_page_snapshot_with_selector("k", r#"<span class="target">changed</span>"#, &sel, 3)
        .unwrap();
    let sha3 = store.load().unwrap().items["k"].last_page_sha256.clone();
    assert_ne!(sha2, sha3);
}

// ---------------------------------------------------------------------------
// 9. proptest! property-based tests (12 properties)
// ---------------------------------------------------------------------------
proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_drive_relative_sensitive_files_always_denied(
        drive in prop::char::range('A', 'Z'),
        lower_drive in any::<bool>(),
        name in prop_oneof![
            Just(".env"),
            Just(".env.local"),
            Just(".envrc"),
            Just("credentials.json"),
            Just("secrets.yaml"),
            Just("id_rsa"),
            Just("mcp.json"),
            Just("server.pem"),
        ],
        ads in prop_oneof![Just(""), Just("::$DATA"), Just(":stream:$DATA")],
    ) {
        let d = if lower_drive { drive.to_ascii_lowercase() } else { drive };
        let path = format!("{d}:{name}{ads}");
        prop_assert!(is_sensitive_path(Path::new(&path)), "expected denied: {path}");
    }

    #[test]
    fn prop_drive_relative_safe_files_allowed(
        drive in prop::char::range('A', 'Z'),
        stem in "[a-z]{5,12}",
        ext in prop_oneof!["rs", "md", "txt", "toml", "png"],
    ) {
        let path = format!("{drive}:{stem}.{ext}");
        prop_assert!(!is_sensitive_path(Path::new(&path)), "expected allowed: {path}");
    }

    #[test]
    fn prop_windows_reserved_devices_always_denied(
        dev in prop_oneof![
            Just("CON"),
            Just("con"),
            Just("PRN"),
            Just("AUX"),
            Just("NUL"),
            Just("COM1"),
            Just("com9"),
            Just("LPT1"),
            Just("lpt9"),
        ],
        ext in prop_oneof![Just(""), Just(".txt"), Just(".json"), Just(".log")],
        tail in prop_oneof![Just(""), Just("."), Just(" "), Just("::$DATA")],
    ) {
        let path = format!(r"C:\repo\{dev}{ext}{tail}");
        prop_assert!(is_sensitive_path(Path::new(&path)), "expected denied: {path}");
    }

    #[test]
    fn prop_sensitive_dir_under_any_prefix_denied(
        prefix in "[a-zA-Z0-9_-]{1,10}",
        dir in prop_oneof![
            Just(".git"),
            Just(".ssh"),
            Just(".gnupg"),
            Just(".aws"),
            Just(".kube"),
            Just(".azure"),
            Just(".gcloud"),
        ],
        file in "[a-z0-9_]{1,8}",
    ) {
        let path = format!("/{prefix}/{dir}/{file}");
        prop_assert!(is_sensitive_path(Path::new(&path)), "expected denied: {path}");
    }

    #[test]
    fn prop_diff_report_ordering_and_length_invariants(
        prev in prop::collection::vec("[a-z0-9]{1,8}", 0..8),
        next in prop::collection::vec("[a-z0-9]{1,8}", 0..8),
    ) {
        let prev_str = prev.join("\n");
        let prev_opt = if prev.is_empty() { None } else { Some(prev_str.as_str()) };
        let r = build_selector_diff_report(&WatchSelector::css(".i"), prev_opt, &next, !next.is_empty());

        prop_assert_eq!(r.entries.len(), prev.len().max(next.len()));
        for (idx, e) in r.entries.iter().enumerate() {
            prop_assert_eq!(e.index, idx);
        }
        let added = r.entries.iter().filter(|e| matches!(e.change.as_str(), "added" | "changed")).count();
        let removed = r.entries.iter().filter(|e| matches!(e.change.as_str(), "removed" | "changed")).count();
        let unchanged = r.entries.iter().filter(|e| e.change == "unchanged").count();
        prop_assert_eq!(r.added_lines, added);
        prop_assert_eq!(r.removed_lines, removed);
        prop_assert_eq!(r.unchanged_lines, unchanged);
    }

    #[test]
    fn prop_diff_report_same_iff_equal(
        lines in prop::collection::vec("[a-z0-9]{1,8}", 1..8),
    ) {
        let prev = lines.join("\n");
        let r = build_selector_diff_report(&WatchSelector::full_text(), Some(&prev), &lines, true);
        prop_assert_eq!(r.status, "same");
        prop_assert_eq!(r.unchanged_lines, lines.len());
        prop_assert!(r.summary.is_empty());
    }

    #[test]
    fn prop_diff_report_new_when_no_previous(
        lines in prop::collection::vec("[a-z0-9]{1,8}", 1..8),
    ) {
        let r = build_selector_diff_report(&WatchSelector::css("li"), None, &lines, true);
        prop_assert_eq!(r.status, "new");
        prop_assert_eq!(r.added_lines, lines.len());
        prop_assert_eq!(r.removed_lines, 0);
        prop_assert_eq!(r.unchanged_lines, 0);
    }

    #[test]
    fn prop_diff_report_removed_when_next_empty(
        lines in prop::collection::vec("[a-z0-9]{1,8}", 1..8),
    ) {
        let prev = lines.join("\n");
        let r = build_selector_diff_report(&WatchSelector::css("li"), Some(&prev), &[], false);
        prop_assert_eq!(r.status, "removed");
        prop_assert_eq!(r.removed_lines, lines.len());
        prop_assert_eq!(r.added_lines, 0);
        prop_assert_eq!(r.unchanged_lines, 0);
    }

    #[test]
    fn prop_watch_selector_serde_round_trip(
        kind in prop_oneof![
            Just(WatchSelectorKind::JsonPath),
            Just(WatchSelectorKind::Css),
            Just(WatchSelectorKind::Preset),
            Just(WatchSelectorKind::FullText),
        ],
        expr in "[a-zA-Z0-9$._# -]{0,20}",
    ) {
        let sel = WatchSelector { kind, expression: expr };
        let encoded = serde_json::to_string(&sel).unwrap();
        let decoded: WatchSelector = serde_json::from_str(&encoded).unwrap();
        prop_assert_eq!(sel, decoded);
    }

    #[test]
    fn prop_evaluate_full_text_whitespace_idempotent(
        words in prop::collection::vec("[a-zA-Z0-9]{1,8}", 1..6),
        pad in prop_oneof![" ", "  ", "\t", "\n"],
    ) {
        let body = format!("{pad}{}{pad}", words.join(&pad));
        let r1 = evaluate_watch_selector(&WatchSelector::full_text(), &body);
        let r2 = evaluate_watch_selector(&WatchSelector::full_text(), &r1.extracted[0]);
        prop_assert_eq!(r1.extracted, r2.extracted);
        prop_assert_eq!(r1.fingerprint_sha256, r2.fingerprint_sha256);
    }

    #[test]
    fn prop_evaluate_fingerprint_is_64_lowercase_hex(
        body in "[a-zA-Z0-9 <>\"'={}:.,-]{0,40}",
    ) {
        let r = evaluate_watch_selector(&WatchSelector::full_text(), &body);
        prop_assert_eq!(r.fingerprint_sha256.len(), 64);
        prop_assert!(r.fingerprint_sha256.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
    }

    #[test]
    fn prop_persist_round_trip_single_line_json(
        val in "[a-zA-Z0-9_-]{1,16}",
    ) {
        let dir = tempdir().unwrap();
        let store = WatchStateStore::new(dir.path().join("p.json"));
        let sel = WatchSelector::json_path("$.v");
        let body = format!(r#"{{"v":"{val}"}}"#);
        let (a1, r1) = store.record_page_snapshot_with_selector("k", &body, &sel, 1).unwrap();
        prop_assert!(a1.is_none());
        prop_assert_eq!(r1.status, "new");
        let (a2, r2) = store.record_page_snapshot_with_selector("k", &body, &sel, 2).unwrap();
        prop_assert!(a2.is_none());
        prop_assert_eq!(r2.status, "same");
    }
}

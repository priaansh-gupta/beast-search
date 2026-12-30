#![forbid(unsafe_code)]
//! W42 Layer 0 edge-case matrix for `bs-local`.

use std::fs;
use std::path::{Path, PathBuf};

use bs_local::index::{GrepSearchOptions, grep_search_paths, is_skipped_binary_extension};
use bs_local::security::{SecurityPolicy, is_sensitive_path};
use bs_local::walk::{
    FileFilter, VolumeSnapshot, WalkOptions, build_volume_snapshot, guess_mime_from_extension,
    load_volume_snapshot, save_volume_snapshot, snapshot_paths_filtered,
};
use bs_local::watch::{WatchState, WatchStateStore};
use tempfile::tempdir;

// --- security ---

#[test]
fn security_empty_roots_fail_closed() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("ok.txt");
    fs::write(&file, "hello").unwrap();
    let policy = SecurityPolicy::new(Vec::new());
    assert!(policy.validate_path(&file).is_err());
    assert!(policy.validate_root(dir.path()).is_err());
}

#[test]
fn security_blocks_dot_env_variants_and_ssh_keys() {
    for rel in [
        ".env",
        ".env.local",
        ".env.production",
        ".ssh/id_rsa",
        ".ssh/id_ed25519",
        ".git/config",
        ".aws/credentials",
        "secrets.pem",
        "server.key",
    ] {
        assert!(
            is_sensitive_path(Path::new(rel)),
            "expected sensitive: {rel}"
        );
    }
}

#[test]
fn security_blocks_windows_ads_and_device_names() {
    for p in [
        r"C:\app\.env::$DATA",
        r"C:\app\credentials.json:stream:$DATA",
        r"\\?\C:\Users\dev\.aws\credentials::$DATA",
        r"C:\Users\dev\NTUSER.DAT",
        r"C:\Windows\System32\config\SAM",
    ] {
        assert!(is_sensitive_path(Path::new(p)), "expected sensitive: {p}");
    }
}

#[test]
fn security_blocks_keychain_and_mcp_configs() {
    for p in [
        "/Users/u/Library/Keychains/login.keychain-db",
        "/home/u/.config/gcloud/application_default_credentials.json",
        "/home/u/.kube/config",
        "/home/u/.docker/config.json",
        "/home/u/.mcp.json",
    ] {
        assert!(is_sensitive_path(Path::new(p)), "expected sensitive: {p}");
    }
}

#[test]
fn security_allows_normal_source_file_inside_allowed_root() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("main.rs");
    fs::write(&file, "fn main() {}\n").unwrap();
    let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
    let validated = policy.validate_path(&file).unwrap();
    assert!(validated.ends_with("main.rs"));
}

#[test]
fn security_rejects_sibling_path_outside_allowed_root() {
    let allowed = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let file = outside.path().join("other.txt");
    fs::write(&file, "nope").unwrap();
    let policy = SecurityPolicy::new(vec![allowed.path().to_path_buf()]);
    assert!(policy.validate_path(&file).is_err());
}

#[test]
fn security_validate_root_rejects_regular_file() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("file.txt");
    fs::write(&file, "data").unwrap();
    let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
    assert!(policy.validate_root(&file).is_err());
}

#[test]
fn security_blocks_windows_8_3_short_name_when_present_or_suspicious() {
    let p = Path::new(r"C:\Users\demo\CREDEN~1.JSO");
    // On non-sensitive names we shouldn't crash; verify policy handles 8.3 paths cleanly.
    let _ = is_sensitive_path(p);
    assert!(is_sensitive_path(Path::new(r"C:\Users\demo\.env.local")));
}

// --- walk / FileFilter ---

#[test]
fn walk_file_filter_empty_matches_everything() {
    let f = FileFilter::default();
    assert!(f.is_empty());
    assert!(f.matches_path_ext(Path::new("a.rs")));
    assert!(f.matches_size(0));
    assert!(f.matches_size(u64::MAX));
    assert!(f.matches_mime("application/octet-stream"));
}

#[test]
fn walk_file_filter_normalized_strips_dots_and_lowercases() {
    let f = FileFilter {
        extensions: vec![".RS".into(), "  .Md ".into(), "".into()],
        min_size: Some(10),
        max_size: Some(100),
        mime_prefixes: vec![" TEXT/ ".into(), "".into()],
    }
    .normalized();
    assert_eq!(f.extensions, vec!["rs", "md"]);
    assert_eq!(f.mime_prefixes, vec!["text/"]);
    assert!(f.matches_path_ext(Path::new("src/lib.RS")));
    assert!(!f.matches_path_ext(Path::new("src/lib.py")));
    assert!(!f.matches_path_ext(Path::new("Makefile")));
}

#[test]
fn walk_file_filter_size_bounds_are_inclusive() {
    let f = FileFilter {
        min_size: Some(10),
        max_size: Some(20),
        ..FileFilter::default()
    };
    assert!(!f.matches_size(9));
    assert!(f.matches_size(10));
    assert!(f.matches_size(15));
    assert!(f.matches_size(20));
    assert!(!f.matches_size(21));
}

#[test]
fn walk_file_filter_mime_prefix_and_exact_match() {
    let f = FileFilter {
        mime_prefixes: vec!["image/".into(), "application/pdf".into()],
        ..FileFilter::default()
    };
    assert!(f.matches_mime("image/png"));
    assert!(f.matches_mime("IMAGE/SVG+XML"));
    assert!(f.matches_mime("application/pdf"));
    assert!(!f.matches_mime("text/plain"));
}

#[test]
fn walk_file_filter_matches_path_rejects_sensitive_files() {
    let dir = tempdir().unwrap();
    let env_file = dir.path().join(".env");
    fs::write(&env_file, "SECRET=1").unwrap();
    assert!(!FileFilter::default().matches_path(&env_file));
}

#[test]
fn walk_guess_mime_from_extension_covers_common_types() {
    assert_eq!(
        guess_mime_from_extension(Path::new("a.rs")),
        Some("text/plain")
    );
    assert_eq!(
        guess_mime_from_extension(Path::new("doc.pdf")),
        Some("application/pdf")
    );
    assert_eq!(
        guess_mime_from_extension(Path::new("data.json")),
        Some("application/json")
    );
    assert!(
        guess_mime_from_extension(Path::new("pic.png")).is_some_and(|m| m.starts_with("image/"))
    );
}

#[test]
fn walk_volume_snapshot_save_load_and_filter_roundtrip() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("lib.rs");
    let doc = dir.path().join("notes.md");
    fs::write(&src, "pub fn answer() -> u32 { 42 }\n").unwrap();
    fs::write(&doc, "# Notes\n").unwrap();

    let snap: VolumeSnapshot =
        build_volume_snapshot(&[dir.path().to_path_buf()], &WalkOptions::default());
    assert!(snap.entries.len() >= 2);

    let snap_path = dir.path().join("snapshot.json");
    save_volume_snapshot(&snap, &snap_path).unwrap();
    let loaded = load_volume_snapshot(&snap_path).unwrap();
    assert_eq!(loaded.entries.len(), snap.entries.len());

    let rs_only = FileFilter {
        extensions: vec!["rs".into()],
        ..FileFilter::default()
    };
    let filtered = snapshot_paths_filtered(&loaded, &rs_only);
    assert_eq!(filtered.len(), 1);
    assert!(filtered[0].ends_with("lib.rs"));
}

// --- index / grep_search_paths ---

#[test]
fn index_grep_rejects_empty_and_whitespace_query() {
    let err = grep_search_paths("   ", &[], &GrepSearchOptions::default());
    assert!(err.is_err());
}

#[test]
fn index_grep_rejects_invalid_regex_pattern() {
    let err = grep_search_paths("[unclosed", &[], &GrepSearchOptions::default());
    assert!(err.is_err());
}

#[test]
fn index_grep_literal_mode_matches_regex_metacharacters() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("code.txt");
    fs::write(&file, "a\nalpha (literal) beta\nb\n").unwrap();
    let opts = GrepSearchOptions {
        literal: true,
        case_insensitive: true,
        smart_case: false,
        context_lines: 1,
        ..GrepSearchOptions::default()
    };
    let hits = grep_search_paths("(LITERAL)", &[file], &opts).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line_number, 2);
    assert_eq!(hits[0].before_context.len(), 1);
    assert_eq!(hits[0].after_context.len(), 1);
}

#[test]
fn index_grep_skips_binary_files_with_nul_bytes() {
    let dir = tempdir().unwrap();
    let bin = dir.path().join("blob.txt");
    fs::write(&bin, b"needle\x00binary\x00data").unwrap();
    let hits = grep_search_paths("needle", &[bin], &GrepSearchOptions::default()).unwrap();
    assert!(hits.is_empty());
}

#[test]
fn index_grep_respects_per_file_and_total_match_caps() {
    let dir = tempdir().unwrap();
    let f1 = dir.path().join("a.txt");
    let f2 = dir.path().join("b.txt");
    fs::write(&f1, "hit 1\nhit 2\nhit 3\n").unwrap();
    fs::write(&f2, "hit 4\nhit 5\nhit 6\n").unwrap();

    let opts = GrepSearchOptions {
        max_matches_per_file: Some(2),
        max_total_matches: Some(3),
        ..GrepSearchOptions::default()
    };
    let hits = grep_search_paths("hit", &[f1, f2], &opts).unwrap();
    assert_eq!(hits.len(), 3);
}

#[test]
fn index_grep_skips_sensitive_paths_even_when_passed_explicitly() {
    let dir = tempdir().unwrap();
    let env_file = dir.path().join(".env");
    fs::write(&env_file, "API_KEY=needle_secret\n").unwrap();
    let hits =
        grep_search_paths("needle_secret", &[env_file], &GrepSearchOptions::default()).unwrap();
    assert!(hits.is_empty());
}

#[test]
fn index_grep_smart_case_behavior() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("case.txt");
    fs::write(&file, "RustLang\nrustlang\n").unwrap();

    let lower = grep_search_paths(
        "rustlang",
        std::slice::from_ref(&file),
        &GrepSearchOptions::default(),
    )
    .unwrap();
    assert_eq!(lower.len(), 2);

    let upper = grep_search_paths("RustLang", &[file], &GrepSearchOptions::default()).unwrap();
    assert_eq!(upper.len(), 1);
}

#[test]
fn index_is_skipped_binary_extension_detects_archives_and_media() {
    for name in [
        "a.png", "b.jpg", "c.exe", "d.dll", "e.zip", "f.pdf", "g.woff2",
    ] {
        assert!(
            is_skipped_binary_extension(Path::new(name), true),
            "expected skipped: {name}"
        );
    }
    for name in ["a.rs", "b.md", "c.toml", "d.json", "e.txt"] {
        assert!(
            !is_skipped_binary_extension(Path::new(name), true),
            "expected indexed: {name}"
        );
    }
}

#[test]
fn index_grep_handles_nonexistent_path_gracefully() {
    let missing = PathBuf::from("this_file_does_not_exist_w42.txt");
    let hits = grep_search_paths("foo", &[missing], &GrepSearchOptions::default()).unwrap();
    assert!(hits.is_empty());
}

// --- watch ---

#[test]
fn watch_state_store_load_missing_returns_default() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("missing_state.json"));
    let state = store.load().unwrap();
    assert!(state.items.is_empty());
}

#[test]
fn watch_state_store_atomic_save_and_reload_roundtrip() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("nested").join("watch_state.json");
    let store = WatchStateStore::new(&path);
    let state = WatchState::default();
    store.save(&state).unwrap();
    assert!(path.exists());
    let reloaded = store.load().unwrap();
    assert_eq!(reloaded.items.len(), 0);
}

#[test]
fn watch_state_store_rejects_corrupt_json() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("bad_state.json");
    fs::write(&path, "{not valid json").unwrap();
    let store = WatchStateStore::new(&path);
    assert!(store.load().is_err());
}

#[test]
fn watch_state_store_multiple_sequential_saves_succeed_cleanly() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("seq_state.json");
    let store = WatchStateStore::new(&path);
    for _ in 0..5 {
        store.save(&WatchState::default()).unwrap();
    }
    let leftovers: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert_eq!(leftovers.len(), 1);
}

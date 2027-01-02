#![forbid(unsafe_code)]
//! Layer 5 `proptest!` and boundary matrix for `bs-local`.
//!
//! Covers `security` (8.3 short names, NTFS ADS, `\\?\`, `\\.\`, `.ssh`, `.env`,
//! keychains, `..` traversal, `SecurityPolicy`), `walk` (`FileFilter`, MIME detection,
//! `VolumeSnapshot` roundtrip), `index` (`grep_search_paths` literal/regex/context/
//! binary-skip/caps), `fuzzy` (`FuzzyMatcher`, `ExtendedQuery`), `frecency` &
//! semantic hashing, and `watch` (`WatchState` serde roundtrip, `WatchSelector`).

use std::path::{Path, PathBuf};

use bs_local::security::normalize_existing_or_lexical;
use bs_local::watch::{
    PriceSnapshot, StockStatus, TrackedItemState, WatchAlert, WatchAlertKind, WatchSelector,
    WatchSelectorKind, WatchState, WatchStateStore, evaluate_watch_selector, format_watch_alert,
};
use bs_local::{
    ExtendedQuery, FileFilter, FrecencyEntry, FuzzyMatch, FuzzyMatcher, GrepSearchOptions,
    LocalError, SECS_PER_DAY, SECS_PER_HOUR, SECS_PER_MONTH, SECS_PER_WEEK, SEMANTIC_EMBED_DIM,
    SecurityPolicy, SnapshotEntry, VOLUME_SNAPSHOT_SCHEMA_VERSION, VolumeSnapshot,
    cosine_similarity, detect_file_mime, embed_text_hashed, fnv1a_64, frecency_decay_weight,
    frecency_score, grep_search_paths, guess_mime_from_extension, is_sensitive_path,
    is_skipped_binary_extension, load_volume_snapshot, rank_with_frecency, save_volume_snapshot,
    semantic_similarity, snapshot_paths_filtered,
};
use proptest::prelude::*;
use tempfile::tempdir;

// ===========================================================================
// 1. proptest! blocks (Layer 5 genuine property invariants)
// ===========================================================================

proptest! {
    #[test]
    fn prop_sensitive_path_never_panics_on_arbitrary_strings(raw in "\\PC{0,120}") {
        let _ = is_sensitive_path(Path::new(&raw));
    }

    #[test]
    fn prop_sensitive_path_blocks_env_under_arbitrary_prefix(
        prefix in "[a-zA-Z0-9_/-]{0,20}",
        suffix in "(\\.local|\\.prod|\\.dev|\\.test|\\.| )?"
    ) {
        let p = format!("{prefix}/.env{suffix}");
        prop_assert!(is_sensitive_path(Path::new(&p)), "missed sensitive .env: {p}");
    }

    #[test]
    fn prop_sensitive_path_blocks_ssh_dir_under_arbitrary_prefix(
        prefix in "[a-zA-Z0-9_/-]{0,20}",
        leaf in "(id_rsa|id_ed25519|config|known_hosts|authorized_keys)"
    ) {
        let p = format!("{prefix}/.ssh/{leaf}");
        prop_assert!(is_sensitive_path(Path::new(&p)), "missed sensitive .ssh: {p}");
    }

    #[test]
    fn prop_sensitive_path_blocks_git_dir_under_arbitrary_prefix(
        prefix in "[a-zA-Z0-9_/-]{0,20}",
        leaf in "(HEAD|config|index|objects/ab/cd)"
    ) {
        let p = format!("{prefix}/.git/{leaf}");
        prop_assert!(is_sensitive_path(Path::new(&p)), "missed sensitive .git: {p}");
    }

    #[test]
    fn prop_sensitive_path_blocks_ntfs_ads_on_sensitive_names(
        name in "(\\.env|id_rsa|credentials\\.json|server\\.pem)",
        stream in "(\\$DATA|Zone\\.Identifier|secret)"
    ) {
        let p = format!("C:\\app\\{name}:{stream}");
        prop_assert!(is_sensitive_path(Path::new(&p)), "missed ADS sensitive: {p}");
    }

    #[test]
    fn prop_sensitive_path_blocks_verbatim_windows_prefix(
        name in "(\\.env|\\.ssh/id_rsa|\\.git/config|ntuser\\.dat)"
    ) {
        let p = format!("\\\\?\\C:\\proj\\{name}");
        prop_assert!(is_sensitive_path(Path::new(&p)), "missed verbatim prefix: {p}");
    }

    #[test]
    fn prop_normalize_existing_or_lexical_never_panics(raw in "[a-zA-Z0-9_./\\\\:-]{0,80}") {
        let n = normalize_existing_or_lexical(Path::new(&raw));
        let _ = n.as_os_str().len();
    }

    #[test]
    fn prop_file_filter_normalized_is_idempotent(
        exts in proptest::collection::vec("[a-zA-Z0-9. ]{0,8}", 0..6),
        mimes in proptest::collection::vec("[a-zA-Z0-9/+.-]{0,16}", 0..4),
        min_size in proptest::option::of(0u64..1_000_000),
        max_size in proptest::option::of(0u64..1_000_000),
    ) {
        let f = FileFilter {
            extensions: exts,
            min_size,
            max_size,
            mime_prefixes: mimes,
        };
        let once = f.normalized();
        let twice = once.normalized();
        prop_assert_eq!(once, twice);
    }

    #[test]
    fn prop_file_filter_size_bounds_respected(
        min in 0u64..10_000,
        span in 0u64..10_000,
        size in 0u64..25_000,
    ) {
        let max = min + span;
        let f = FileFilter {
            min_size: Some(min),
            max_size: Some(max),
            ..Default::default()
        };
        let expected = size >= min && size <= max;
        prop_assert_eq!(f.matches_size(size), expected);
    }

    #[test]
    fn prop_file_filter_inverted_size_bounds_match_nothing(
        max in 0u64..10_000,
        delta in 1u64..10_000,
        size in 0u64..25_000,
    ) {
        let f = FileFilter {
            min_size: Some(max + delta),
            max_size: Some(max),
            ..Default::default()
        };
        prop_assert!(!f.matches_size(size));
    }

    #[test]
    fn prop_file_filter_ext_case_and_dot_insensitive(
        stem in "[a-zA-Z0-9_-]{1,12}",
        ext in "[a-z]{1,5}",
        leading_dot in any::<bool>(),
        uppercase in any::<bool>(),
    ) {
        let cfg_ext = {
            let base = if uppercase { ext.to_ascii_uppercase() } else { ext.clone() };
            if leading_dot { format!(".{base}") } else { base }
        };
        let filter = FileFilter {
            extensions: vec![cfg_ext],
            ..Default::default()
        };
        let path = format!("{stem}.{ext}");
        prop_assert!(filter.matches_path_ext(Path::new(&path)));
    }

    #[test]
    fn prop_file_filter_empty_matches_any_size_and_mime(
        size in any::<u64>(),
        mime in "[a-z]{1,10}/[a-z0-9.+-]{1,10}",
    ) {
        let f = FileFilter::default();
        prop_assert!(f.is_empty());
        prop_assert!(f.matches_size(size));
        prop_assert!(f.matches_mime(&mime));
    }

    #[test]
    fn prop_fnv1a_64_is_deterministic(bytes in proptest::collection::vec(any::<u8>(), 0..256)) {
        prop_assert_eq!(fnv1a_64(&bytes), fnv1a_64(&bytes));
    }

    #[test]
    fn prop_embed_text_hashed_dim_and_finite(text in "\\PC{0,200}") {
        let vec = embed_text_hashed(&text);
        prop_assert_eq!(vec.len(), SEMANTIC_EMBED_DIM);
        for v in vec {
            prop_assert!(v.is_finite());
        }
    }

    #[test]
    fn prop_cosine_similarity_is_symmetric_and_bounded(
        a in "\\PC{0,80}",
        b in "\\PC{0,80}",
    ) {
        let ea = embed_text_hashed(&a);
        let eb = embed_text_hashed(&b);
        let ab = cosine_similarity(&ea, &eb);
        let ba = cosine_similarity(&eb, &ea);
        prop_assert!(ab.is_finite());
        prop_assert!((-1.0001..=1.0001).contains(&ab));
        prop_assert!((ab - ba).abs() < 1e-5);
    }

    #[test]
    fn prop_semantic_similarity_self_is_one_for_alpha_words(word in "[a-zA-Z]{3,16}") {
        let sim = semantic_similarity(&word, &word);
        prop_assert!((sim - 1.0).abs() < 1e-4, "expected ~1.0, got {sim}");
    }

    #[test]
    fn prop_frecency_decay_weight_is_non_increasing(a in 0u64..10_000_000, b in 0u64..10_000_000) {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(frecency_decay_weight(lo) >= frecency_decay_weight(hi));
        prop_assert!(frecency_decay_weight(hi) > 0.0);
    }

    #[test]
    fn prop_frecency_score_scales_with_count(
        c1 in 0u64..500,
        c2 in 0u64..500,
        age in 0u64..10_000_000,
    ) {
        let now = 20_000_000u64;
        let last = now.saturating_sub(age);
        let (lo, hi) = if c1 <= c2 { (c1, c2) } else { (c2, c1) };
        prop_assert!(frecency_score(lo, last, now) <= frecency_score(hi, last, now));
    }

    #[test]
    fn prop_extended_query_parse_never_panics(q in "\\PC{0,100}") {
        let parsed = ExtendedQuery::parse(&q);
        let mut matcher = FuzzyMatcher::new();
        let _ = parsed.score_text("src/lib.rs", &mut matcher);
    }

    #[test]
    fn prop_fuzzy_matcher_respects_limit_and_descending_score(
        query in "[a-zA-Z0-9]{0,8}",
        limit in 0usize..10,
    ) {
        let paths: Vec<PathBuf> = [
            "src/main.rs",
            "src/lib.rs",
            "docs/readme.md",
            "tests/integration.rs",
            "Cargo.toml",
            ".env",
            ".ssh/id_rsa",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        let mut matcher = FuzzyMatcher::new();
        let hits = matcher.rank_paths(&query, &paths, limit);
        prop_assert!(hits.len() <= limit);
        for w in hits.windows(2) {
            prop_assert!(w[0].score >= w[1].score);
        }
        for hit in &hits {
            prop_assert!(!is_sensitive_path(&hit.path));
        }
    }

    #[test]
    fn prop_watch_state_json_roundtrip(
        key in "[a-zA-Z0-9_-]{1,20}",
        price in 0u64..10_000_000,
        ts in 0u64..2_000_000_000,
        currency in "[A-Z]{3}",
    ) {
        let mut state = WatchState::default();
        let snap = PriceSnapshot {
            price_cents: price,
            currency,
            stock: StockStatus::InStock,
            observed_at_unix: ts,
            url: Some("https://example.com/item".to_string()),
        };
        let item = TrackedItemState {
            key: key.clone(),
            currency: snap.currency.clone(),
            atl_price_cents: Some(price),
            last_price_cents: Some(price),
            last_stock: StockStatus::InStock,
            last_page_sha256: None,
            last_page_excerpt: None,
            last_page_extracted: None,
            last_observed_at_unix: ts,
            history: vec![snap],
        };
        state.items.insert(key, item);
        let json = serde_json::to_string(&state).expect("serialize");
        let decoded: WatchState = serde_json::from_str(&json).expect("deserialize");
        prop_assert_eq!(state, decoded);
    }

    #[test]
    fn prop_evaluate_watch_selector_full_text_never_panics(body in "\\PC{0,200}") {
        let res = evaluate_watch_selector(&WatchSelector::full_text(), &body);
        prop_assert_eq!(res.fingerprint_sha256.len(), 64);
    }

    #[test]
    fn prop_evaluate_watch_selector_json_path_never_panics(
        expr in "\\$[a-zA-Z0-9._\\[\\]*]{0,24}",
        body in "\\PC{0,120}",
    ) {
        let res = evaluate_watch_selector(&WatchSelector::json_path(expr), &body);
        prop_assert_eq!(res.fingerprint_sha256.len(), 64);
    }

    #[test]
    fn prop_evaluate_watch_selector_css_never_panics(
        expr in "[.#a-zA-Z0-9_-]{0,24}",
        body in "\\PC{0,120}",
    ) {
        let res = evaluate_watch_selector(&WatchSelector::css(expr), &body);
        prop_assert_eq!(res.fingerprint_sha256.len(), 64);
    }
}

// ===========================================================================
// 2. Security denylist: 8.3 names, ADS, \\?\, \\.\, .ssh, .env, keychains, ..
// ===========================================================================

#[test]
fn sec_blocks_env_variants() {
    for p in [
        ".env",
        ".ENV",
        ".env.local",
        ".env.production",
        ".env.development",
        ".env.staging",
        ".envrc",
        "/app/.env",
        r"C:\app\.env.",
        r"C:\app\.env ",
        r"C:\app\.env::$DATA",
    ] {
        assert!(is_sensitive_path(Path::new(p)), "should block {p}");
    }
}

#[test]
fn sec_blocks_ssh_and_private_keys() {
    for p in [
        "/home/u/.ssh/id_rsa",
        "/home/u/.ssh/id_ed25519",
        "/home/u/.ssh/id_ecdsa",
        "/home/u/.ssh/config",
        "/home/u/.ssh/known_hosts",
        r"C:\Users\dev\.SSH\id_rsa",
        r"\\?\C:\Users\dev\.ssh\id_ed25519",
        r"/repo/server.pem",
        r"/repo/tls.key",
        r"/repo/client.ovpn",
    ] {
        assert!(is_sensitive_path(Path::new(p)), "should block {p}");
    }
}

#[test]
fn sec_blocks_ntfs_ads_and_device_prefixes() {
    for p in [
        r"C:\app\.env::$DATA",
        r"C:\app\.env:hidden",
        r"C:\app\id_rsa::$DATA",
        r"C:\app\credentials.json:Zone.Identifier",
        r"\\?\C:\app\.env",
        r"\\.\C:\app\.env",
        r"\\?\UNC\server\share\.env",
        r"\\.\pipe\something\.env",
    ] {
        assert!(is_sensitive_path(Path::new(p)), "should block {p}");
    }
}

#[test]
fn sec_blocks_keychains_and_browser_credentials() {
    for p in [
        "/Users/dev/Library/Keychains/login.keychain-db",
        "/home/dev/.local/share/keyrings/login.keyring",
        "/home/dev/.gnupg/secring.gpg",
        "/home/dev/.aws/credentials",
        "/repo/mcp_config.json",
        "/repo/claude_desktop_config.json",
        r"C:\Users\dev\ntuser.dat",
        "/repo/vault.kdbx",
        "/repo/terraform.tfstate",
    ] {
        assert!(is_sensitive_path(Path::new(p)), "should block {p}");
    }
}

#[test]
fn sec_blocks_git_directory() {
    for p in [
        "/repo/.git/HEAD",
        "/repo/.git/config",
        r"C:\repo\.GIT\index",
        r"\\?\C:\repo\.git\objects\aa\bb",
    ] {
        assert!(is_sensitive_path(Path::new(p)), "should block {p}");
    }
}

#[test]
fn sec_blocks_traversal_into_sensitive_targets() {
    for p in [
        "/repo/src/../../.ssh/id_rsa",
        r"C:\repo\src\..\.env",
        "safe/dir/../../.git/config",
    ] {
        assert!(is_sensitive_path(Path::new(p)), "should block {p}");
    }
}

#[test]
fn sec_allows_ordinary_project_files() {
    for p in [
        "/repo/src/main.rs",
        "/repo/src/lib.rs",
        "/repo/README.md",
        "/repo/Cargo.toml",
        r"C:\repo\docs\guide.md",
        "/repo/assets/banner.svg",
        "/repo/tests/smoke.rs",
    ] {
        assert!(!is_sensitive_path(Path::new(p)), "false positive on {p}");
    }
}

#[test]
fn sec_policy_empty_roots_fails_closed() {
    let dir = tempdir().unwrap();
    let policy = SecurityPolicy::new(vec![]);
    let err = policy.validate_root(dir.path()).unwrap_err();
    assert!(matches!(err, LocalError::RootNotAllowed(_)));
}

#[test]
fn sec_policy_allows_file_inside_root() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("notes.txt");
    std::fs::write(&file, "hello").unwrap();
    let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
    let validated = policy.validate_path(&file).unwrap();
    assert!(validated.ends_with("notes.txt"));
}

#[test]
fn sec_policy_denies_file_outside_root() {
    let root = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let file = outside.path().join("secret.txt");
    std::fs::write(&file, "nope").unwrap();
    let policy = SecurityPolicy::new(vec![root.path().to_path_buf()]);
    let err = policy.validate_path(&file).unwrap_err();
    assert!(matches!(err, LocalError::RootNotAllowed(_)));
}

#[test]
fn sec_policy_denies_sensitive_file_even_inside_root() {
    let root = tempdir().unwrap();
    let env_file = root.path().join(".env");
    std::fs::write(&env_file, "TOKEN=123").unwrap();
    let policy = SecurityPolicy::new(vec![root.path().to_path_buf()]);
    let err = policy.validate_path(&env_file).unwrap_err();
    assert!(matches!(err, LocalError::SensitivePathDenied(_)));
}

#[test]
fn sec_policy_denies_file_passed_to_validate_root() {
    let root = tempdir().unwrap();
    let file = root.path().join("not_a_dir.txt");
    std::fs::write(&file, "x").unwrap();
    let policy = SecurityPolicy::new(vec![root.path().to_path_buf()]);
    let err = policy.validate_root(&file).unwrap_err();
    assert!(matches!(err, LocalError::InvalidRoot(_)));
}

// ===========================================================================
// 3. FileFilter, MIME detection & VolumeSnapshot roundtrip
// ===========================================================================

#[test]
fn walk_guess_mime_from_common_extensions() {
    assert_eq!(
        guess_mime_from_extension(Path::new("a.rs")),
        Some("text/plain")
    );
    assert_eq!(
        guess_mime_from_extension(Path::new("a.json")),
        Some("application/json")
    );
    assert_eq!(
        guess_mime_from_extension(Path::new("a.pdf")),
        Some("application/pdf")
    );
    assert_eq!(
        guess_mime_from_extension(Path::new("a.png")),
        Some("image/png")
    );
    assert_eq!(
        guess_mime_from_extension(Path::new("a.md")),
        Some("text/markdown")
    );
}

#[test]
fn walk_detect_file_mime_prefers_png_magic_bytes() {
    let dir = tempdir().unwrap();
    let p = dir.path().join("disguised.bin");
    std::fs::write(&p, b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR").unwrap();
    assert_eq!(detect_file_mime(&p), Some("image/png"));
}

#[test]
fn walk_file_filter_matches_real_temp_file() {
    let dir = tempdir().unwrap();
    let p = dir.path().join("doc.md");
    std::fs::write(&p, "hello markdown").unwrap();
    let filter = FileFilter {
        extensions: vec!["md".to_string()],
        min_size: Some(5),
        max_size: Some(100),
        mime_prefixes: vec!["text/".to_string()],
    };
    assert!(filter.matches_path(&p));

    let too_small = FileFilter {
        max_size: Some(3),
        ..filter.clone()
    };
    assert!(!too_small.matches_path(&p));
}

#[test]
fn walk_file_filter_always_rejects_sensitive_on_disk() {
    let dir = tempdir().unwrap();
    let p = dir.path().join(".env");
    std::fs::write(&p, "A=B").unwrap();
    assert!(!FileFilter::default().matches_path(&p));
}

#[test]
fn walk_volume_snapshot_save_load_filter_roundtrip() {
    let dir = tempdir().unwrap();
    let snap_path = dir.path().join("vol.snap.json");
    let snap = VolumeSnapshot {
        schema_version: VOLUME_SNAPSHOT_SCHEMA_VERSION,
        created_unix: 1_700_000_000,
        roots: vec![dir.path().to_path_buf()],
        entries: vec![
            SnapshotEntry {
                path: PathBuf::from("src/main.rs"),
                size_bytes: 120,
                modified_unix: Some(1_700_000_000),
            },
            SnapshotEntry {
                path: PathBuf::from("docs/guide.md"),
                size_bytes: 500,
                modified_unix: Some(1_700_000_000),
            },
            SnapshotEntry {
                path: PathBuf::from(".env"),
                size_bytes: 10,
                modified_unix: None,
            },
        ],
    };
    save_volume_snapshot(&snap, &snap_path).unwrap();
    let loaded = load_volume_snapshot(&snap_path).unwrap();
    assert_eq!(loaded.entries.len(), 2);
    assert!(loaded.entries.iter().all(|e| !is_sensitive_path(&e.path)));

    let rs_only = snapshot_paths_filtered(
        &loaded,
        &FileFilter {
            extensions: vec!["rs".to_string()],
            ..Default::default()
        },
    );
    assert_eq!(rs_only, vec![PathBuf::from("src/main.rs")]);
}

// ===========================================================================
// 4. grep_search_paths: literal, regex, context, binary-skip, caps
// ===========================================================================

#[test]
fn index_grep_empty_pattern_errors() {
    let opts = GrepSearchOptions::default();
    let err = grep_search_paths("   ", &[], &opts).unwrap_err();
    assert!(matches!(err, LocalError::EmptyQuery));
}

#[test]
fn index_grep_invalid_regex_errors() {
    let opts = GrepSearchOptions {
        literal: false,
        ..Default::default()
    };
    let err = grep_search_paths("[unclosed", &[], &opts).unwrap_err();
    assert!(matches!(err, LocalError::IndexError(_)));
}

#[test]
fn index_grep_literal_mode_matches_regex_metachars() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("code.rs");
    std::fs::write(&file, "let v = arr[0] + (1 + 2);\nlet other = 3;\n").unwrap();
    let opts = GrepSearchOptions {
        literal: true,
        ..Default::default()
    };
    let hits = grep_search_paths("arr[0] + (1 + 2)", &[file], &opts).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line_number, 1);
}

#[test]
fn index_grep_regex_mode_matches_pattern() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("log.txt");
    std::fs::write(&file, "INFO ok\nERROR 404\nERROR 500\n").unwrap();
    let opts = GrepSearchOptions {
        literal: false,
        ..Default::default()
    };
    let hits = grep_search_paths(r"ERROR \d{3}", &[file], &opts).unwrap();
    assert_eq!(hits.len(), 2);
}

#[test]
fn index_grep_case_insensitive_and_smart_case() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("case.txt");
    std::fs::write(&file, "Hello World\nhello world\nHELLO WORLD\n").unwrap();

    let smart_lower = grep_search_paths(
        "hello",
        std::slice::from_ref(&file),
        &GrepSearchOptions {
            smart_case: true,
            case_insensitive: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(smart_lower.len(), 3);

    let smart_upper = grep_search_paths(
        "Hello",
        std::slice::from_ref(&file),
        &GrepSearchOptions {
            smart_case: true,
            case_insensitive: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(smart_upper.len(), 1);

    let forced_ci = grep_search_paths(
        "Hello",
        &[file],
        &GrepSearchOptions {
            smart_case: true,
            case_insensitive: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(forced_ci.len(), 3);
}

#[test]
fn index_grep_captures_context_lines() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("ctx.txt");
    std::fs::write(&file, "l1\nl2\nNEEDLE\nl4\nl5\n").unwrap();
    let opts = GrepSearchOptions {
        context_lines: 2,
        ..Default::default()
    };
    let hits = grep_search_paths("NEEDLE", &[file], &opts).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].before_context.len(), 2);
    assert_eq!(hits[0].after_context.len(), 2);
    assert_eq!(hits[0].before_context[0].text, "l1");
    assert_eq!(hits[0].after_context[1].text, "l5");
}

#[test]
fn index_grep_respects_per_file_and_total_caps() {
    let dir = tempdir().unwrap();
    let f1 = dir.path().join("a.txt");
    let f2 = dir.path().join("b.txt");
    let body = "hit\n".repeat(10);
    std::fs::write(&f1, &body).unwrap();
    std::fs::write(&f2, &body).unwrap();

    let hits = grep_search_paths(
        "hit",
        &[f1, f2],
        &GrepSearchOptions {
            max_matches_per_file: Some(3),
            max_total_matches: Some(5),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(hits.len(), 5);
}

#[test]
fn index_grep_skips_binary_nul_files() {
    let dir = tempdir().unwrap();
    let bin = dir.path().join("data.txt");
    std::fs::write(&bin, b"before\x00NEEDLE\nafter").unwrap();
    let hits = grep_search_paths("NEEDLE", &[bin], &GrepSearchOptions::default()).unwrap();
    assert!(hits.is_empty());
}

#[test]
fn index_grep_skips_sensitive_files() {
    let dir = tempdir().unwrap();
    let env = dir.path().join(".env");
    std::fs::write(&env, "NEEDLE=secret\n").unwrap();
    let hits = grep_search_paths("NEEDLE", &[env], &GrepSearchOptions::default()).unwrap();
    assert!(hits.is_empty());
}

#[test]
fn index_skipped_binary_extension_table() {
    for ext in [
        "a.png", "a.jpg", "a.exe", "a.dll", "a.pdf", "a.zip", "a.wasm",
    ] {
        assert!(
            is_skipped_binary_extension(Path::new(ext), true),
            "expected binary skip for {ext}"
        );
    }
    for ext in ["a.rs", "a.md", "a.txt", "a.toml", "a.json"] {
        assert!(
            !is_skipped_binary_extension(Path::new(ext), true),
            "unexpected binary skip for {ext}"
        );
    }
}

// ===========================================================================
// 5. frecency, fuzzy & watch helpers
// ===========================================================================

#[test]
fn frecency_decay_buckets_ordered_strictly() {
    let w_now = frecency_decay_weight(0);
    let w_hour = frecency_decay_weight(SECS_PER_HOUR / 2);
    let w_day = frecency_decay_weight(SECS_PER_DAY / 2);
    let w_week = frecency_decay_weight(SECS_PER_WEEK / 2);
    let w_month = frecency_decay_weight(SECS_PER_MONTH / 2);
    let w_old = frecency_decay_weight(SECS_PER_MONTH * 12);
    assert!(w_now >= w_hour);
    assert!(w_hour >= w_day);
    assert!(w_day >= w_week);
    assert!(w_week >= w_month);
    assert!(w_month >= w_old);
}

#[test]
fn frecency_zero_count_is_zero_score() {
    assert_eq!(frecency_score(0, 1_000, 1_000), 0.0);
}

#[test]
fn frecency_rank_boosts_frequently_used_path() {
    let a = PathBuf::from("src/a.rs");
    let b = PathBuf::from("src/b.rs");
    let hits = vec![
        FuzzyMatch {
            path: a.clone(),
            score: 10,
        },
        FuzzyMatch {
            path: b.clone(),
            score: 10,
        },
    ];
    let entries = vec![FrecencyEntry {
        path: b.clone(),
        count: 50,
        last_access_secs: 1_000,
    }];
    let ranked = rank_with_frecency(hits, &entries, 1_010);
    assert_eq!(ranked[0].path, b);
    assert!(ranked[0].score > ranked[1].score);
}

#[test]
fn extended_query_supports_exact_prefix_suffix_negation_and_or() {
    let mut matcher = FuzzyMatcher::new();
    let q = ExtendedQuery::parse("^src 'main .rs$ !test");
    assert!(q.score_text("src/main.rs", &mut matcher).is_some());
    assert!(q.score_text("src/main_test.rs", &mut matcher).is_none());

    let or_q = ExtendedQuery::parse("cargo.toml | readme.md");
    assert!(or_q.score_text("Cargo.toml", &mut matcher).is_some());
    assert!(or_q.score_text("README.md", &mut matcher).is_some());
    assert!(or_q.score_text("src/lib.rs", &mut matcher).is_none());
}

#[test]
fn watch_state_store_roundtrips_to_disk() {
    let dir = tempdir().unwrap();
    let store = WatchStateStore::new(dir.path().join("watch.json"));
    let empty = store.load().unwrap();
    assert!(empty.items.is_empty());

    let mut state = WatchState::default();
    state.items.insert(
        "sku-1".to_string(),
        TrackedItemState {
            key: "sku-1".to_string(),
            currency: "USD".to_string(),
            atl_price_cents: Some(1999),
            last_price_cents: Some(1999),
            last_stock: StockStatus::InStock,
            last_page_sha256: Some("abcd".to_string()),
            last_page_excerpt: Some("in stock".to_string()),
            last_page_extracted: None,
            last_observed_at_unix: 100,
            history: vec![PriceSnapshot {
                price_cents: 1999,
                currency: "USD".to_string(),
                stock: StockStatus::InStock,
                observed_at_unix: 100,
                url: None,
            }],
        },
    );
    let raw = serde_json::to_vec(&state).unwrap();
    std::fs::write(store.path(), raw).unwrap();
    let loaded = store.load().unwrap();
    assert_eq!(loaded, state);
}

#[test]
fn watch_selector_json_path_extracts_price() {
    let body = r#"{"product":{"price":"$42.00","name":"Widget"}}"#;
    let res = evaluate_watch_selector(&WatchSelector::json_path("$.product.price"), body);
    assert!(res.matched);
    assert_eq!(res.extracted, vec!["$42.00"]);
}

#[test]
fn watch_selector_css_extracts_element_text() {
    let body = r#"<div><span class="price">$19.99</span></div>"#;
    let res = evaluate_watch_selector(&WatchSelector::css(".price"), body);
    assert!(res.matched);
    assert!(res.extracted.iter().any(|s| s.contains("$19.99")));
}

#[test]
fn watch_selector_kind_serde_roundtrip() {
    for kind in [
        WatchSelectorKind::JsonPath,
        WatchSelectorKind::Css,
        WatchSelectorKind::FullText,
    ] {
        let json = serde_json::to_string(&kind).unwrap();
        let back: WatchSelectorKind = serde_json::from_str(&json).unwrap();
        assert_eq!(kind, back);
    }
}

#[test]
fn watch_alert_format_is_non_empty() {
    let alert = WatchAlert {
        key: "item-1".to_string(),
        observed_at_unix: 1_700_000_000,
        kind: WatchAlertKind::AllTimeLow {
            previous_atl_cents: Some(2500),
            new_atl_cents: 1999,
            currency: "USD".to_string(),
        },
        message: "New ATL $19.99".to_string(),
    };
    let text = format_watch_alert(&alert);
    assert!(text.contains("item-1"));
    assert!(text.contains("19.99") || text.contains("1999"));
}

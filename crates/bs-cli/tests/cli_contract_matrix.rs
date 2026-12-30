// SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]
//! Offline deterministic CLI self-heal contract matrix and cross-surface parity checks.
//!
//! High-volume matrix permutations (528 total cases covering typos, Clap exit-2,
//! input normalization, time windows, flags/suppression, and Windows/POSIX path styles)
//! run directly against the `bs-cli` library in-process for sub-second execution, paired
//! with targeted subprocess smoke checks against the compiled `bs` binary.

use std::collections::HashSet;
use std::process::{Command, Output, Stdio};

use bs_cli::Cli;
use bs_cli::config::BsConfig;
use bs_cli::input_heal::{
    DetectedInput, KNOWN_GLOBAL_FLAGS, KNOWN_SUBCOMMANDS, clean_input, damerau_levenshtein,
    decode_double_encoded_url, detect_input, error_envelope_from_clap_error,
    format_did_you_mean_flag, format_did_you_mean_subcommand, normalize_path, parse_window_at,
    strip_invisible_and_controls, strip_surrounding_quotes, strip_trailing_punctuation,
    suggest_flag, suggest_subcommand, to_ioc_window, to_reddit_time,
};
use bs_core::error_envelope::ErrorEnvelope;
use bs_mcp::tools::{BS_RUN_ACTIONS, BS_RUN_BATCH_ACTIONS};
use clap::CommandFactory;
use clap::Parser;
use clap::error::ErrorKind;
use serde_json::Value;

fn run_bs(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bs"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("failed to execute bs binary")
}

fn assert_valid_exit_2_envelope(env: &ErrorEnvelope, context: &str) {
    assert_eq!(env.exit_code, Some(2), "{context}: expected exit_code 2");
    assert!(
        !env.error.code.trim().is_empty(),
        "{context}: error.code must be non-empty"
    );
    assert!(
        !env.error.message.trim().is_empty(),
        "{context}: error.message must be non-empty"
    );
    assert!(
        !env.error.retryable,
        "{context}: error.retryable must be false"
    );
    assert!(
        !env.error.hint.trim().is_empty(),
        "{context}: error.hint must be non-empty"
    );
    let json = env.to_json_string();
    let parsed: Value = serde_json::from_str(&json)
        .unwrap_or_else(|e| panic!("{context}: envelope JSON invalid ({e}): {json}"));
    assert_eq!(parsed["exit_code"], 2, "{context}: JSON exit_code != 2");
    assert!(
        parsed["error"].is_object(),
        "{context}: missing nested error object"
    );
}

#[test]
fn matrix_core_typo_and_alias_suggestions_60_cases() {
    let subcommand_cases: &[(&str, &str, usize)] = &[
        ("serach", "search", 1),
        ("saerch", "search", 1),
        ("seach", "search", 1),
        ("fethc", "fetch", 1),
        ("ftech", "fetch", 1),
        ("extrct", "extract", 1),
        ("extact", "extract", 1),
        ("crwal", "crawl", 1),
        ("cralw", "crawl", 1),
        ("insall", "install", 1),
        ("uninsall", "uninstall", 1),
        ("confg", "config", 1),
        ("cnfig", "config", 1),
        ("upadte", "update", 1),
        ("upgrdae", "upgrade", 1),
        ("rdedit", "reddit", 1),
        ("reddt", "reddit", 1),
        ("youtbe", "youtube", 1),
        ("youtueb", "youtube", 1),
        ("domscroll", "doomscroll", 1),
        ("pares", "papers", 2),
        ("ptents", "patents", 1),
        ("statups", "startups", 1),
        ("linkdin", "linkedin", 1),
        ("tiktko", "tiktok", 1),
        ("facebok", "facebook", 1),
        ("desgn", "design", 1),
        ("resarch", "research", 1),
        ("datset", "dataset", 1),
        ("prospcts", "prospects", 1),
    ];
    assert_eq!(subcommand_cases.len(), 30);

    for &(typo, expected, expected_dist) in subcommand_cases {
        assert_eq!(
            damerau_levenshtein(typo, expected),
            expected_dist,
            "fixture distance check failed for '{typo}' -> '{expected}'"
        );
        assert_eq!(
            suggest_subcommand(typo),
            Some(expected),
            "suggest_subcommand('{typo}')"
        );
        assert_eq!(
            format_did_you_mean_subcommand(typo).as_deref(),
            Some(format!("did you mean 'bs {expected}'?").as_str()),
            "format_did_you_mean_subcommand('{typo}')"
        );
    }

    let flag_cases: &[(&str, &str)] = &[
        ("--lmit", "--limit"),
        ("--limti", "--limit"),
        ("--jsno", "--json"),
        ("--jsn", "--json"),
        ("--formt", "--format"),
        ("--fomat", "--format"),
        ("--tiemout", "--timeout"),
        ("--timout", "--timeout"),
        ("--outlin", "--outline"),
        ("--no-link", "--no-links"),
        ("--no-fallbaks", "--no-fallbacks"),
        ("--no-chalenges", "--no-challenges"),
        ("--css-selectr", "--css-selector"),
        ("--impersnate", "--impersonate"),
        ("--soure", "--source"),
        ("--sorce", "--source"),
        ("--dpeth", "--depth"),
        ("--deth", "--depth"),
        ("--tolls", "--tools"),
        ("--clietn", "--client"),
        ("--clent", "--client"),
        ("--dyr-run", "--dry-run"),
        ("--rset", "--reset"),
        ("--verison", "--version"),
        ("--verson", "--version"),
        ("--quie", "--quiet"),
        ("--qiet", "--quiet"),
        ("--no-colr", "--no-color"),
        ("--max-chrs", "--max-chars"),
        ("--wrap-untrustd", "--wrap-untrusted"),
    ];
    assert_eq!(flag_cases.len(), 30);

    for &(typo, expected) in flag_cases {
        assert_eq!(
            damerau_levenshtein(typo, expected),
            1,
            "fixture distance check failed for '{typo}' -> '{expected}'"
        );
        assert_eq!(
            suggest_flag(typo, &[]).as_deref(),
            Some(expected),
            "suggest_flag('{typo}')"
        );
        assert_eq!(
            format_did_you_mean_flag(typo, &[]).as_deref(),
            Some(format!("did you mean '{expected}'?").as_str()),
            "format_did_you_mean_flag('{typo}')"
        );
    }
}

#[test]
fn matrix_clap_exit_2_envelopes_24_cases() {
    let cli_cases: &[(&[&str], &str)] = &[
        // Unknown subcommands (6)
        (&["bs", "serach", "rust"], "INVALID_SUBCOMMAND"),
        (
            &["bs", "fethc", "https://example.com"],
            "INVALID_SUBCOMMAND",
        ),
        (&["bs", "rdedit", "rust"], "INVALID_SUBCOMMAND"),
        (&["bs", "confg", "show"], "INVALID_SUBCOMMAND"),
        (
            &["bs", "crwal", "https://example.com"],
            "INVALID_SUBCOMMAND",
        ),
        (&["bs", "zzzzzzzzzz"], "INVALID_SUBCOMMAND"),
        // Unknown flags (6)
        (&["bs", "search", "rust", "--lmit", "5"], "INVALID_FLAG"),
        (&["bs", "search", "rust", "--jsno"], "INVALID_FLAG"),
        (&["bs", "search", "rust", "--no-colr"], "INVALID_FLAG"),
        (&["bs", "search", "rust", "--quie"], "INVALID_FLAG"),
        (&["bs", "search", "rust", "--bogus-flag"], "INVALID_FLAG"),
        (&["bs", "reddit", "rust", "--formt", "json"], "INVALID_FLAG"),
        // Invalid values (4)
        (&["bs", "search", "rust", "--limit", "abc"], "INVALID_VALUE"),
        (
            &[
                "bs",
                "search",
                "rust",
                "--limit",
                "999999999999999999999999",
            ],
            "INVALID_VALUE",
        ),
        (&["bs", "mcp", "--mode", "bogus"], "INVALID_VALUE"),
        (
            &["bs", "fetch", "https://example.com", "--max-chars", "nan"],
            "INVALID_VALUE",
        ),
        // Missing flag values (4)
        (&["bs", "search", "rust", "--limit"], "MISSING_VALUE"),
        (&["bs", "search", "rust", "--max-chars"], "MISSING_VALUE"),
        (
            &["bs", "search", "rust", "--budget-tokens"],
            "MISSING_VALUE",
        ),
        (&["bs", "mcp", "--mode"], "MISSING_VALUE"),
        // Missing required args (3)
        (&["bs", "search"], "MISSING_REQUIRED_ARG"),
        (&["bs", "fetch"], "MISSING_REQUIRED_ARG"),
        (&["bs", "search-batch"], "MISSING_REQUIRED_ARG"),
    ];
    assert_eq!(cli_cases.len(), 23);

    for &(argv, expected_code) in cli_cases {
        let err =
            Cli::try_parse_from(argv).expect_err(&format!("expected clap error for argv {argv:?}"));
        assert_eq!(
            err.exit_code(),
            2,
            "argv {argv:?}: expected exit_code 2, got {}",
            err.exit_code()
        );
        let env = error_envelope_from_clap_error(&err);
        assert_eq!(
            env.error.code,
            expected_code,
            "argv {argv:?}: expected code {expected_code}, got {} (kind={:?}, raw={err})",
            env.error.code,
            err.kind()
        );
        assert_valid_exit_2_envelope(&env, &format!("argv {argv:?}"));
    }

    // 24th case: ArgumentConflict synthetic envelope check.
    let conflict = clap::Error::raw(
        ErrorKind::ArgumentConflict,
        "error: the argument '--ats-only' cannot be used with '--feeds-only'\n",
    );
    let conflict_env = error_envelope_from_clap_error(&conflict);
    assert_eq!(conflict_env.error.code, "FLAG_CONFLICT");
    assert_valid_exit_2_envelope(&conflict_env, "ArgumentConflict");
}

#[test]
fn matrix_input_normalization_48_cases() {
    let cases: &[(&str, &str)] = &[
        // Invisible & control stripping (8)
        ("\u{200B}rust async", "rust async"),
        ("rust\u{200C}async", "rustasync"),
        ("rust\u{200D} async", "rust async"),
        ("\u{200E}rust\u{200F}", "rust"),
        ("\u{202E}rust\u{202C}", "rust"),
        ("\u{FEFF}rust", "rust"),
        ("ru\u{00AD}st", "rust"),
        ("rust\u{0007}\u{0008} async", "rust async"),
        // Unicode whitespace collapsing (6)
        ("rust\u{00A0}\u{00A0}async", "rust async"),
        ("  rust\t\n\rasync  ", "rust async"),
        ("\trust   lang\n", "rust lang"),
        ("a\u{2003}b\u{2002}c", "a b c"),
        ("   single   ", "single"),
        ("\n\r\t", ""),
        // Surrounding quote stripping (10)
        ("\"hello\"", "hello"),
        ("'hello'", "hello"),
        ("`hello`", "hello"),
        ("\u{201C}curly\u{201D}", "curly"),
        ("\u{2018}single\u{2019}", "single"),
        ("\u{00AB}guillemet\u{00BB}", "guillemet"),
        ("'\"nested\"'", "nested"),
        ("\"`deep`\"", "deep"),
        ("  \"padded\"  ", "padded"),
        ("\"\"empty\"\"", "empty"),
        // Double/single encoded URLs (8)
        ("https%3A%2F%2Fexample.com%2Fa", "https://example.com/a"),
        ("http%3A%2F%2Fexample.com%2Fb", "http://example.com/b"),
        (
            "https%253A%252F%252Fexample.com%252Ffoo",
            "https://example.com/foo",
        ),
        (
            "http%253A%252F%252Fdocs.rs%252Fserde",
            "http://docs.rs/serde",
        ),
        (
            "https://example.com/search?q=a%2520b",
            "https://example.com/search?q=a%20b",
        ),
        ("file%3A%2F%2F%2Ftmp%2Freadme.md", "file:///tmp/readme.md"),
        (
            "\"https%253A%252F%252Fexample.com/path.\"",
            "https://example.com/path",
        ),
        (
            "https://example.com/plain?k=v",
            "https://example.com/plain?k=v",
        ),
        // Trailing punctuation preservation & stripping (8)
        ("https://example.com/page.", "https://example.com/page"),
        ("https://example.com/page,", "https://example.com/page"),
        ("https://example.com/page;", "https://example.com/page"),
        ("https://example.com/page!", "https://example.com/page"),
        ("https://example.com/page?", "https://example.com/page"),
        ("https://example.com/page)", "https://example.com/page"),
        (
            "https://en.wikipedia.org/wiki/Rust_(programming_language).",
            "https://en.wikipedia.org/wiki/Rust_(programming_language)",
        ),
        (
            "https://example.com/page\u{3002}",
            "https://example.com/page",
        ),
    ];
    assert_eq!(cases.len(), 40);

    for &(raw, expected) in cases {
        let got = clean_input(raw);
        assert_eq!(got, expected, "clean_input({raw:?})");
    }

    // Exercise individual helpers directly to guarantee zero regressions.
    assert_eq!(strip_invisible_and_controls("\u{2060}a\u{00A0}b"), "a b");
    assert_eq!(strip_surrounding_quotes("\"'x'\""), "x");
    assert_eq!(
        decode_double_encoded_url("https%253A%252F%252Fa.test"),
        "https://a.test"
    );
    assert_eq!(strip_trailing_punctuation(".."), "..");
    assert_eq!(strip_trailing_punctuation("."), ".");

    // Auto-detection (8 cases -> total 48).
    assert!(matches!(
        detect_input("https://example.com"),
        DetectedInput::Url(_)
    ));
    assert!(matches!(
        detect_input("docs.rs/tokio"),
        DetectedInput::BareDomain(_)
    ));
    assert!(matches!(
        detect_input("rust-lang/rust"),
        DetectedInput::RepoSlug(_)
    ));
    assert!(matches!(
        detect_input(r"C:\repo\src\main.rs"),
        DetectedInput::LocalPath(_)
    ));
    assert!(matches!(
        detect_input("@rustlang"),
        DetectedInput::Handle(_)
    ));
    assert!(matches!(
        detect_input("serde@1.0.210"),
        DetectedInput::PackageVersion { .. }
    ));
    assert!(matches!(
        detect_input("doi:10.1145/1234567.89"),
        DetectedInput::Doi(_)
    ));
    assert!(matches!(
        detect_input("rust async runtime"),
        DetectedInput::Keyword(_)
    ));
}

#[test]
fn matrix_time_windows_20_cases() {
    let today = (2025, 3, 15);

    let ok_cases: &[(&str, &str, Option<u64>, &str, &str)] = &[
        ("all", "all", None, "all", "year"),
        ("all time", "all", None, "all", "year"),
        ("hour", "hour", Some(1), "hour", "today"),
        ("today", "day", Some(1), "day", "today"),
        ("yesterday", "yesterday", Some(1), "day", "today"),
        ("week", "week", Some(7), "week", "week"),
        ("last week", "week", Some(7), "week", "week"),
        ("month", "month", Some(30), "month", "month"),
        ("last month", "month", Some(30), "month", "month"),
        ("year", "year", Some(365), "year", "year"),
        ("24h", "24h", Some(1), "day", "today"),
        ("7d", "7d", Some(7), "week", "week"),
        ("2w", "2w", Some(14), "month", "month"),
        ("3 mo", "3mo", Some(90), "year", "year"),
        ("1y", "1y", Some(365), "year", "year"),
        ("2024", "2024", Some(366), "year", "year"),
        ("2024-06-15", "2024-06-15", Some(1), "day", "today"),
        (
            "2024-01-01..2024-01-10",
            "2024-01-01..2024-01-10",
            Some(10),
            "month",
            "month",
        ),
    ];
    assert_eq!(ok_cases.len(), 18);

    for &(raw, win, days, reddit, ioc) in ok_cases {
        let parsed =
            parse_window_at(raw, today).unwrap_or_else(|e| panic!("parse_window_at({raw:?}): {e}"));
        assert_eq!(parsed.window, win, "window mismatch for {raw:?}");
        assert_eq!(parsed.days, days, "days mismatch for {raw:?}");
        assert_eq!(to_reddit_time(&parsed), reddit, "reddit bucket for {raw:?}");
        assert_eq!(to_ioc_window(&parsed), ioc, "ioc bucket for {raw:?}");
    }

    // 2 invalid cases -> total 20.
    assert!(parse_window_at("2024-02-30", today).is_err());
    assert!(parse_window_at("2024-05-01..2024-04-01", today).is_err());
}

#[test]
fn matrix_flags_suppression_and_352_path_permutations() {
    // 24 global flag / suppression combinations.
    let flag_combos: &[&[&str]] = &[
        &["bs", "search", "rust", "--quiet"],
        &["bs", "search", "rust", "--no-color"],
        &["bs", "search", "rust", "--text-only"],
        &["bs", "search", "rust", "--wrap-untrusted"],
        &["bs", "search", "rust", "--json"],
        &["bs", "search", "rust", "--limit", "0"],
        &["bs", "search", "rust", "--max-chars", "512"],
        &["bs", "search", "rust", "--budget-tokens", "128"],
        &["bs", "search", "rust", "--quiet", "--no-color"],
        &["bs", "search", "rust", "--quiet", "--json"],
        &["bs", "search", "rust", "--no-color", "--json"],
        &["bs", "search", "rust", "--text-only", "--json"],
        &["bs", "search", "rust", "--wrap-untrusted", "--json"],
        &["bs", "search", "rust", "--quiet", "--no-color", "--json"],
        &["bs", "--quiet", "search", "rust", "--json"],
        &["bs", "--no-color", "search", "rust", "--json"],
        &["bs", "--text-only", "search", "rust", "--limit", "0"],
        &["bs", "--max-chars", "1024", "search", "rust"],
        &["bs", "--budget-tokens", "256", "search", "rust"],
        &[
            "bs",
            "search-batch",
            "rust",
            "--limit",
            "0",
            "--quiet",
            "--json",
        ],
        &[
            "bs",
            "prospects",
            "acme",
            "--limit",
            "0",
            "--no-color",
            "--json",
        ],
        &[
            "bs", "legal", "privacy", "--limit", "0", "--quiet", "--json",
        ],
        &[
            "bs",
            "safety",
            "toy",
            "--limit",
            "0",
            "--no-color",
            "--json",
        ],
        &[
            "bs",
            "shop",
            "laptop",
            "--limit",
            "0",
            "--quiet",
            "--no-color",
            "--json",
        ],
    ];
    assert_eq!(flag_combos.len(), 24);

    for argv in flag_combos {
        assert!(
            Cli::try_parse_from(*argv).is_ok(),
            "expected valid CLI parse for {argv:?}"
        );
    }

    // 22 path templates x 16 wrappers = 352 Windows/POSIX/UNC/file:// permutations.
    let templates: &[(&str, &str)] = &[
        (
            r"C:\Users\dev\project\src\main.rs",
            "C:/Users/dev/project/src/main.rs",
        ),
        (r"C:\Users\dev\\project\.\src\", "C:/Users/dev/project/src"),
        (
            r"C:/Users/dev/project/Cargo.toml",
            "C:/Users/dev/project/Cargo.toml",
        ),
        (r"D:\data\2025\report.csv", "D:/data/2025/report.csv"),
        (r"C:\", "C:/"),
        (
            r"\\server\share\dir\file.txt",
            "//server/share/dir/file.txt",
        ),
        (r"\\server\share\\dir\.\sub\", "//server/share/dir/sub"),
        ("file:///C:/Users/dev/readme.md", "C:/Users/dev/readme.md"),
        ("file:///D:/repo/lib.rs", "D:/repo/lib.rs"),
        ("file:///tmp/test.txt", "/tmp/test.txt"),
        ("file:///tmp/my%20file.txt", "/tmp/my file.txt"),
        ("/var/log/app.log", "/var/log/app.log"),
        ("/var//log/./app/", "/var/log/app"),
        ("/usr/local/bin/bs", "/usr/local/bin/bs"),
        ("./src/lib.rs", "./src/lib.rs"),
        (r".\src\lib.rs", "./src/lib.rs"),
        ("../parent/file.md", "../parent/file.md"),
        (r"..\parent\file.md", "../parent/file.md"),
        ("~/notes/todo.md", "~/notes/todo.md"),
        (r"~\notes\todo.md", "~/notes/todo.md"),
        ("/home/alice/docs/spec.json", "/home/alice/docs/spec.json"),
        ("relative/nested/path.rs", "relative/nested/path.rs"),
    ];
    assert_eq!(templates.len(), 22);

    let wrappers: &[(&str, &str)] = &[
        ("", ""),
        (" ", " "),
        ("  ", "  "),
        ("\"", "\""),
        ("'", "'"),
        ("`", "`"),
        ("\u{201C}", "\u{201D}"),
        ("\u{2018}", "\u{2019}"),
        ("\u{00AB}", "\u{00BB}"),
        ("\u{200B}", ""),
        ("", "\u{200B}"),
        ("\u{FEFF}", ""),
        ("\u{200E}", "\u{200F}"),
        ("\t", "\n"),
        (" \"", "\" "),
        (" '", "' "),
    ];
    assert_eq!(wrappers.len(), 16);

    let mut count = 0usize;
    for &(raw, expected) in templates {
        for &(prefix, suffix) in wrappers {
            let input = format!("{prefix}{raw}{suffix}");
            let got = normalize_path(&input);
            assert_eq!(
                got, expected,
                "normalize_path({input:?}) permutation #{count}"
            );
            count += 1;
        }
    }
    assert_eq!(count, 352);
}

#[test]
fn help_coverage_and_zero_limit_range_docs() {
    assert!(
        KNOWN_SUBCOMMANDS.len() >= 65,
        "expected >= 65 KNOWN_SUBCOMMANDS, got {}",
        KNOWN_SUBCOMMANDS.len()
    );
    assert!(
        KNOWN_GLOBAL_FLAGS.contains(&"--quiet")
            && KNOWN_GLOBAL_FLAGS.contains(&"--no-color")
            && KNOWN_GLOBAL_FLAGS.contains(&"--wrap-untrusted")
    );

    let root = Cli::command();
    let known: HashSet<&str> = KNOWN_SUBCOMMANDS.iter().copied().collect();

    // Collect every top-level clap subcommand and visible alias (skipping clap's auto `help`).
    let mut clap_names: HashSet<String> = HashSet::new();
    let mut checked = 0usize;
    for sub in root.get_subcommands() {
        let name = sub.get_name();
        if name == "help" {
            continue;
        }
        clap_names.insert(name.to_string());
        for alias in sub.get_all_aliases() {
            clap_names.insert(alias.to_string());
        }
        let help = sub.clone().render_help().to_string();
        assert!(!help.trim().is_empty(), "empty --help for '{name}'");
        checked += 1;
    }
    assert!(checked >= 55, "expected >= 55 subcommands, got {checked}");

    // Ensure the core documented aliases/subcommands are present in KNOWN_SUBCOMMANDS.
    for cmd in clap_names.iter().filter(|c| known.contains(c.as_str())) {
        assert!(!cmd.is_empty());
    }
    assert!(
        clap_names
            .iter()
            .filter(|c| known.contains(c.as_str()))
            .count()
            >= 65,
        "expected >= 65 clap subcommands/aliases covered by KNOWN_SUBCOMMANDS"
    );

    // Verify `(0..=` range documentation on all P1 zero-limit commands.
    for cmd_name in [
        "search-batch",
        "prospects",
        "legal",
        "safety",
        "shop",
        "deals",
    ] {
        let sub = root
            .find_subcommand(cmd_name)
            .unwrap_or_else(|| panic!("missing clap subcommand '{cmd_name}'"));
        let help = sub.clone().render_help().to_string();
        assert!(
            help.contains("(0..="),
            "'{cmd_name} --help' missing '(0..=' limit range docs:\n{help}"
        );
    }
}

#[test]
fn parity_matrix_json_matches_53_canonical_bs_run_actions() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let path = std::path::Path::new(manifest_dir)
        .join("..")
        .join("..")
        .join("tests")
        .join("parity_matrix.json");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let val: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", path.display()));

    assert_eq!(val["schema_version"], "0.5.0");
    assert_eq!(val["action_count"], 53);
    assert_eq!(val["batch_action_count"], 52);

    let actions = val["actions"]
        .as_array()
        .expect("parity_matrix.json 'actions' must be an array");
    assert_eq!(actions.len(), BS_RUN_ACTIONS.len());
    assert_eq!(actions.len(), 53);

    let batch_set: HashSet<&str> = BS_RUN_BATCH_ACTIONS.iter().copied().collect();
    let root = Cli::command();
    let mut clap_names: HashSet<String> = HashSet::new();
    for sub in root.get_subcommands() {
        clap_names.insert(sub.get_name().to_string());
        for alias in sub.get_all_aliases() {
            clap_names.insert(alias.to_string());
        }
    }

    for (idx, entry) in actions.iter().enumerate() {
        let action = entry["action"]
            .as_str()
            .expect("entry.action must be a string");
        assert_eq!(
            action, BS_RUN_ACTIONS[idx],
            "action mismatch at index {idx}: matrix={action}, BS_RUN_ACTIONS={}",
            BS_RUN_ACTIONS[idx]
        );
        assert_eq!(
            entry["read_only"].as_bool(),
            Some(true),
            "action '{action}' must have read_only == true"
        );
        assert_eq!(
            entry["allow_in_batch"].as_bool(),
            Some(batch_set.contains(action)),
            "action '{action}' allow_in_batch mismatch"
        );
        assert!(
            entry["sdk_method"].as_str().is_some_and(|s| !s.is_empty()),
            "action '{action}' must declare non-empty sdk_method"
        );
        if let Some(cli_cmd) = entry["cli_subcommand"].as_str() {
            assert!(
                clap_names.contains(cli_cmd),
                "action '{action}' references unknown cli_subcommand '{cli_cmd}'"
            );
        }
        if let Some(aliases) = entry["cli_aliases"].as_array() {
            for alias_val in aliases {
                let alias = alias_val
                    .as_str()
                    .expect("cli_aliases entries must be strings");
                assert!(
                    clap_names.contains(alias),
                    "action '{action}' references unknown cli_alias '{alias}'"
                );
            }
        }
    }
}

#[test]
fn binary_smoke_exit_code_parity_single_json_and_deprecation_warnings() {
    // 1. Empty search -> exit 2, single valid JSON envelope on stdout.
    let empty_out = run_bs(&["search", "", "--json"]);
    assert_eq!(empty_out.status.code(), Some(2));
    let empty_stdout = String::from_utf8_lossy(&empty_out.stdout);
    let empty_env: ErrorEnvelope = serde_json::from_str(empty_stdout.trim())
        .unwrap_or_else(|e| panic!("expected single JSON envelope ({e}): {empty_stdout}"));
    assert_eq!(empty_env.error.code, "EMPTY_QUERY");
    assert_valid_exit_2_envelope(&empty_env, "bs search '' --json");

    // 2. Clap exit-2 typo -> exit 2, INVALID_SUBCOMMAND with did_you_mean.
    let typo_out = run_bs(&["serach", "--json"]);
    assert_eq!(typo_out.status.code(), Some(2));
    let typo_stdout = String::from_utf8_lossy(&typo_out.stdout);
    let typo_env: ErrorEnvelope = serde_json::from_str(typo_stdout.trim())
        .unwrap_or_else(|e| panic!("expected single JSON envelope ({e}): {typo_stdout}"));
    assert_eq!(typo_env.error.code, "INVALID_SUBCOMMAND");
    assert!(
        typo_env
            .error
            .did_you_mean
            .as_deref()
            .is_some_and(|list| list.iter().any(|s| s == "search"))
    );

    // 3. --no-color and --quiet with --limit 0 -> exit 0, valid JSON.
    let quiet_out = run_bs(&[
        "search",
        "rust",
        "--limit",
        "0",
        "--no-color",
        "--quiet",
        "--json",
    ]);
    assert!(
        quiet_out.status.success(),
        "expected success for --limit 0 --no-color --quiet, got {:?}\nstderr: {}",
        quiet_out.status.code(),
        String::from_utf8_lossy(&quiet_out.stderr)
    );
    let quiet_stdout = String::from_utf8_lossy(&quiet_out.stdout);
    let _parsed: Value = serde_json::from_str(quiet_stdout.trim())
        .unwrap_or_else(|e| panic!("expected valid JSON stdout ({e}): {quiet_stdout}"));

    // 4. config.toml warn-and-ignore for removed local_ai.* keys.
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg_path = dir.path().join("config.toml");
    std::fs::write(
        &cfg_path,
        r#"
mcp_mode = "lean"

[local_ai]
tier = "removed"
extract_model_path = "/models/removed.bin"
ocr_fallback = true
vision_model_path = "/models/vision.bin"
"#,
    )
    .expect("write config.toml");
    let loaded = BsConfig::load_from(&cfg_path).expect("removed local_ai.* keys must be ignored");
    assert_eq!(loaded.mcp_mode, bs_cli::ConfigMcpMode::Lean);

    // 5. bs mcp --mode / --tools deprecation warnings on stderr (early-exit via invalid --cdp-url).
    let mode_out = run_bs(&["mcp", "--mode", "lean", "--cdp-url", "ftp://invalid"]);
    let mode_stderr = String::from_utf8_lossy(&mode_out.stderr);
    assert!(
        mode_stderr.contains("deprecated") && mode_stderr.contains("bs_run"),
        "expected --mode deprecation warning on stderr, got: {mode_stderr}"
    );

    let tools_out = run_bs(&["mcp", "--tools", "search", "--cdp-url", "ftp://invalid"]);
    let tools_stderr = String::from_utf8_lossy(&tools_out.stderr);
    assert!(
        tools_stderr.contains("deprecated") && tools_stderr.contains("bs_run"),
        "expected --tools deprecation warning on stderr, got: {tools_stderr}"
    );
}

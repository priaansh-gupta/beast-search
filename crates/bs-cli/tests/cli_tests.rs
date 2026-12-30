#![forbid(unsafe_code)]
//! Integration tests for `bs-cli` argument parsing, MCP installation,
//! helper functions, and binary stdio execution.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use bs_cli::bench::percentile_stats;
use bs_cli::cli::{Cli, Commands, ConfigMcpModeArg, ExtractMethod, McpClientArg, McpModeArg};
use bs_cli::install_mcp::{
    McpClient, inspect_interactive_clients, install_mcp_configs, install_mcp_configs_for_clients,
    normalize_native_binary_path,
};
use bs_cli::tui::{FilterableItem, FilterableMultiSelectState, KeyAction, SelectItem, StepOutcome};
use bs_cli::uninstall::{
    InstalledState, inspect_installed_beast_clients, uninstall_mcp_configs_for_clients,
};
use bs_cli::wire::{parse_extract_format, parse_impersonate};
use bs_core::traits::{ExtractFormat, ImpersonateProfile};
use clap::Parser;
use serde_json::Value;

#[test]
fn cli_parses_all_subcommands() {
    let c1 = Cli::try_parse_from(["bs", "search", "rust lang", "--limit", "5", "--json"]).unwrap();
    assert!(matches!(
        c1.command,
        Commands::Search {
            limit: 5,
            json: true,
            ..
        }
    ));

    let c2 = Cli::try_parse_from([
        "bs",
        "fetch",
        "https://example.com/",
        "--format",
        "text",
        "--impersonate",
        "chrome",
        "--no-fallbacks",
    ])
    .unwrap();
    assert!(matches!(
        c2.command,
        Commands::Fetch(ref a) if a.no_fallbacks
    ));

    let c3 = Cli::try_parse_from([
        "bs",
        "extract",
        "post",
        "https://example.com/",
        "out.md",
        "-H",
        "X-Test: 1",
        "-d",
        "a=b",
    ])
    .unwrap();
    assert!(matches!(
        c3.command,
        Commands::Extract(ref a) if a.method == ExtractMethod::Post
    ));

    let c4 = Cli::try_parse_from([
        "bs",
        "crawl",
        "https://example.com/",
        "--depth",
        "3",
        "--max-pages",
        "100",
        "--robots",
    ])
    .unwrap();
    assert!(matches!(
        c4.command,
        Commands::Crawl(ref a) if a.depth == 3 && a.max_pages == 100 && a.robots
    ));

    let c5 = Cli::try_parse_from([
        "bs",
        "mcp",
        "--http",
        "--port",
        "9090",
        "--mode",
        "full",
        "--allowed-host",
        "localhost:9090",
    ])
    .unwrap();
    assert!(matches!(
        c5.command,
        Commands::Mcp(ref a) if a.http && a.port == 9090 && a.mode == Some(McpModeArg::Full)
    ));

    let c6 = Cli::try_parse_from(["bs", "install-mcp", "--client", "claude", "--dry-run"]).unwrap();
    assert!(matches!(
        c6.command,
        Commands::InstallMcp {
            client: Some(McpClientArg::Claude),
            dry_run: true,
            ..
        }
    ));

    let c7 = Cli::try_parse_from(["bs", "bench", "--bots", "--limit", "5"]).unwrap();
    assert!(matches!(
        c7.command,
        Commands::Bench(ref a) if a.bots && a.limit == Some(5)
    ));
}

#[test]
fn install_mcp_preserves_existing_entries_across_clients() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let appdata = tmp.path().join("appdata");
    let bin = Path::new("/opt/bin/bs");

    // Pre-populate Claude & Codex configs to verify non-destructive merge.
    std::fs::write(
        home.join(".claude.json"),
        r#"{"mcpServers":{"existing":{"command":"foo","args":[]}}}"#,
    )
    .unwrap();
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::write(
        home.join(".codex").join("config.toml"),
        "[mcp_servers.other]\ncommand = \"other\"\n",
    )
    .unwrap();
    std::fs::create_dir_all(home.join(".gemini").join("antigravity")).unwrap();
    std::fs::write(
        home.join(".gemini").join("antigravity").join("marker.json"),
        "{}",
    )
    .unwrap();
    std::fs::create_dir_all(home.join(".cursor")).unwrap();
    std::fs::write(home.join(".cursor").join("argv.json"), "{}").unwrap();
    let vscode_dir = if cfg!(windows) {
        appdata.join("Code").join("User")
    } else if cfg!(target_os = "macos") {
        home.join("Library")
            .join("Application Support")
            .join("Code")
            .join("User")
    } else {
        home.join(".config").join("Code").join("User")
    };
    std::fs::create_dir_all(&vscode_dir).unwrap();
    std::fs::write(vscode_dir.join("settings.json"), "{}").unwrap();
    let claude_desktop_dir = if cfg!(windows) {
        appdata.join("Claude")
    } else if cfg!(target_os = "macos") {
        home.join("Library")
            .join("Application Support")
            .join("Claude")
    } else {
        home.join(".config").join("Claude")
    };
    std::fs::create_dir_all(&claude_desktop_dir).unwrap();
    std::fs::write(claude_desktop_dir.join("config.json"), "{}").unwrap();

    // Dry run writes nothing to disk for cursor
    let dry = install_mcp_configs(
        Some(McpClient::Cursor),
        bin,
        McpModeArg::Lean,
        true,
        Some(home),
        Some(&appdata),
    )
    .unwrap();
    assert!(!dry[0].written);
    assert!(!home.join(".cursor").join("mcp.json").exists());

    // Auto-detect updates all 6 detected clients
    let reports = install_mcp_configs(
        None,
        bin,
        McpModeArg::Full,
        false,
        Some(home),
        Some(&appdata),
    )
    .unwrap();
    assert_eq!(reports.len(), 6);

    let claude: Value =
        serde_json::from_str(&std::fs::read_to_string(home.join(".claude.json")).unwrap()).unwrap();
    assert!(claude["mcpServers"]["existing"].is_object());
    assert_eq!(
        claude["mcpServers"]["beast-search"]["args"],
        serde_json::json!(["mcp", "--mode", "full"])
    );

    let claude_desktop: Value = serde_json::from_str(
        &std::fs::read_to_string(claude_desktop_dir.join("claude_desktop_config.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        claude_desktop["mcpServers"]["beast-search"]["args"],
        serde_json::json!(["mcp", "--mode", "full"])
    );

    let vscode: Value =
        serde_json::from_str(&std::fs::read_to_string(vscode_dir.join("mcp.json")).unwrap())
            .unwrap();
    assert!(vscode["servers"]["beast-search"].is_object());

    let codex = std::fs::read_to_string(home.join(".codex").join("config.toml")).unwrap();
    assert!(codex.contains("[mcp_servers.other]"));
    assert!(codex.contains("[mcp_servers.beast-search]"));
}

#[test]
fn wire_parsers_and_percentile_stats_work() {
    assert_eq!(
        parse_impersonate("Safari").unwrap(),
        ImpersonateProfile::Safari
    );
    assert_eq!(
        parse_impersonate("chrome").unwrap(),
        ImpersonateProfile::Chrome
    );
    assert!(parse_impersonate("opera").is_err());

    assert_eq!(parse_extract_format("md").unwrap(), ExtractFormat::Markdown);
    assert_eq!(parse_extract_format("txt").unwrap(), ExtractFormat::Text);
    assert_eq!(parse_extract_format("html").unwrap(), ExtractFormat::Html);
    assert!(parse_extract_format("xml").is_err());

    let mut samples = vec![0.4, 0.1, 0.3, 0.2, 0.5];
    let (med, p95) = percentile_stats(&mut samples);
    assert!((med - 0.3).abs() < 1e-9);
    assert!((p95 - 0.5).abs() < 1e-9);
}

#[test]
fn compiled_bs_binary_serves_mcp_stdio_and_early_eof() {
    let exe = env!("CARGO_BIN_EXE_bs");
    let mut child = Command::new(exe)
        .args(["mcp", "--mode", "lean"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn bs mcp");

    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-11-25"}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
        )
        .unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"fetch","arguments":{{"url":"http://192.168.1.1/"}}}}}}"#
        )
        .unwrap();
    } // Close stdin immediately (early EOF)

    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    let msgs: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(msgs.len(), 3);
    assert!(
        msgs.iter()
            .any(|m| m["id"] == 1 && m["result"]["serverInfo"]["name"] == "beast-search")
    );
    assert!(msgs.iter().any(|m| {
        m["id"] == 2
            && m["result"]["tools"].as_array().unwrap().len() == 1
            && m["result"]["tools"][0]["name"] == "bs_run"
    }));
    assert!(msgs.iter().any(|m| {
        m["id"] == 3
            && m["result"]["isError"] == true
            && m["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("is not a public address")
    }));
}

#[test]
fn cli_parses_fetch_flags_map_and_search_batch() {
    let f = Cli::try_parse_from([
        "bs",
        "fetch",
        "https://example.com/",
        "--raw",
        "--outline",
        "--no-links",
        "--max-chars",
        "500",
    ])
    .unwrap();
    assert!(matches!(
        f.command,
        Commands::Fetch(ref a) if a.raw && a.outline && a.no_links
    ));
    assert_eq!(f.max_chars, Some(500));

    let m = Cli::try_parse_from([
        "bs",
        "map",
        "https://example.com/",
        "--max-urls",
        "50",
        "--no-links",
        "--json",
    ])
    .unwrap();
    assert!(matches!(
        m.command,
        Commands::Map {
            max_urls: 50,
            no_links: true,
            json: true,
            ..
        }
    ));

    let sb = Cli::try_parse_from([
        "bs",
        "search-batch",
        "rust",
        "tokio",
        "--limit",
        "5",
        "--json",
    ])
    .unwrap();
    assert!(matches!(
        sb.command,
        Commands::SearchBatch {
            limit: 5,
            json: true,
            ..
        }
    ));

    assert!(
        Cli::try_parse_from(["bs", "search-batch", "q1", "q2", "q3", "q4", "q5", "q6"]).is_err(),
        "search-batch must reject more than 5 queries"
    );
}

#[test]
fn cli_parses_config_and_extended_install_mcp_flags() {
    let cfg = Cli::try_parse_from([
        "bs",
        "config",
        "--mode",
        "custom",
        "--tools",
        "search,fetch,map",
        "--allow-local-root",
        "/tmp/docs",
    ])
    .unwrap();
    assert!(matches!(
        cfg.command,
        Commands::Config(ref a)
            if a.mode == Some(ConfigMcpModeArg::Custom)
                && a.tools.is_some()
                && a.allow_local_roots.is_some()
                && !a.show
                && !a.reset
    ));

    let cfg_show_alias = Cli::try_parse_from(["bs", "config", "show"]).unwrap();
    assert!(matches!(
        cfg_show_alias.command,
        Commands::Config(ref a) if a.action.as_deref() == Some("show")
    ));

    let cfg_set_alias = Cli::try_parse_from(["bs", "config", "set", "mode", "full"]).unwrap();
    assert!(matches!(
        cfg_set_alias.command,
        Commands::Config(ref a)
            if a.action.as_deref() == Some("set")
                && a.key.as_deref() == Some("mode")
                && a.value.as_deref() == Some("full")
    ));

    let map_limit =
        Cli::try_parse_from(["bs", "map", "https://example.com", "--limit", "5"]).unwrap();
    assert!(matches!(
        map_limit.command,
        Commands::Map { max_urls: 5, .. }
    ));

    let local_root = Cli::try_parse_from(["bs", "local", "cargo", "--root", "/tmp"]).unwrap();
    assert!(matches!(
        local_root.command,
        Commands::Local(ref a) if a.allow_local_roots.len() == 1
    ));

    let local_path = Cli::try_parse_from(["bs", "local", "cargo", "--path", "/tmp"]).unwrap();
    assert!(matches!(
        local_path.command,
        Commands::Local(ref a) if a.allow_local_roots.len() == 1
    ));

    let git_search = Cli::try_parse_from(["bs", "git", "search", "ripgrep"]).unwrap();
    assert!(matches!(
        git_search.command,
        Commands::Git(ref a) if a.target == "search" && a.target_arg.as_deref() == Some("ripgrep")
    ));

    let ag_client = Cli::try_parse_from(["bs", "install-mcp", "--client", "antigravity"]).unwrap();
    assert!(matches!(
        ag_client.command,
        Commands::InstallMcp {
            client: Some(McpClientArg::Antigravity),
            ..
        }
    ));

    let cd_client =
        Cli::try_parse_from(["bs", "install-mcp", "--client", "claude-desktop"]).unwrap();
    assert!(matches!(
        cd_client.command,
        Commands::InstallMcp {
            client: Some(McpClientArg::ClaudeDesktop),
            ..
        }
    ));

    let cfg_show = Cli::try_parse_from(["bs", "config", "--show"]).unwrap();
    assert!(matches!(
        cfg_show.command,
        Commands::Config(ref a) if a.show
    ));

    let cfg_reset = Cli::try_parse_from(["bs", "config", "--reset"]).unwrap();
    assert!(matches!(
        cfg_reset.command,
        Commands::Config(ref a) if a.reset
    ));

    for (arg, expected) in [
        ("claude-code", McpClientArg::ClaudeCode),
        ("windsurf", McpClientArg::Windsurf),
        ("cline", McpClientArg::Cline),
        ("zed", McpClientArg::Zed),
        ("opencode", McpClientArg::Opencode),
    ] {
        let parsed = Cli::try_parse_from([
            "bs",
            "install-mcp",
            "--client",
            arg,
            "--mode",
            "custom",
            "--tools",
            "search,map",
            "--dry-run",
        ])
        .unwrap();
        assert!(matches!(
            parsed.command,
            Commands::InstallMcp {
                client: Some(c),
                mode: Some(McpModeArg::Custom),
                dry_run: true,
                ..
            } if c == expected
        ));
    }
}

#[test]
fn install_mcp_writes_all_ten_interactive_clients() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let appdata = tmp.path().join("appdata");
    let bin = Path::new("/opt/bin/bs");

    let reports = install_mcp_configs_for_clients(
        &McpClient::INTERACTIVE_CLIENTS,
        bin,
        McpModeArg::Custom,
        &["search".to_string(), "map".to_string()],
        false,
        Some(home),
        Some(&appdata),
    )
    .unwrap();
    assert_eq!(reports.len(), 12);
    assert!(reports.iter().all(|r| r.written && r.path.exists()));

    let zed: Value = serde_json::from_str(
        &std::fs::read_to_string(
            &reports
                .iter()
                .find(|r| r.client == McpClient::Zed)
                .unwrap()
                .path,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(zed["context_servers"]["beast-search"].is_object());

    let opencode: Value = serde_json::from_str(
        &std::fs::read_to_string(
            &reports
                .iter()
                .find(|r| r.client == McpClient::Opencode)
                .unwrap()
                .path,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(opencode["mcp"]["beast-search"]["type"], "local");
    assert_eq!(opencode["mcp"]["beast-search"]["enabled"], true);
}

#[test]
fn cli_parses_all_social_dev_and_local_subcommands() {
    assert!(matches!(
        Cli::try_parse_from(["bs", "news", "rust", "--source", "hn,lobsters", "--json"])
            .unwrap()
            .command,
        Commands::News(ref a) if a.json
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "reddit", "tokio", "-r", "rust", "--sort", "top"])
            .unwrap()
            .command,
        Commands::Reddit(_)
    ));
    assert!(matches!(
        Cli::try_parse_from([
            "bs",
            "youtube",
            "dQw4w9WgXcQ",
            "--transcript",
            "--lang",
            "en"
        ])
        .unwrap()
        .command,
        Commands::Youtube(ref a) if a.transcript
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "youtube", "UC123", "--rss"])
            .unwrap()
            .command,
        Commands::Youtube(ref a) if a.rss
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "doomscroll", "ai agents"])
            .unwrap()
            .command,
        Commands::Doomscroll(_)
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "intent", "notion", "--kind", "alternative"])
            .unwrap()
            .command,
        Commands::Intent { .. }
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "media", "cyberpunk", "--kind", "audio"])
            .unwrap()
            .command,
        Commands::Media(_)
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "papers", "transformers", "--source", "arxiv"])
            .unwrap()
            .command,
        Commands::Papers(_)
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "startups", "search", "--batch", "W24"])
            .unwrap()
            .command,
        Commands::Startups(_)
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "maps", "coffee", "--osm"])
            .unwrap()
            .command,
        Commands::Maps(ref a) if a.osm
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "x", "rustlang"])
            .unwrap()
            .command,
        Commands::X { .. }
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "linkedin", "rust"])
            .unwrap()
            .command,
        Commands::Linkedin { .. }
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "insta", "rust"])
            .unwrap()
            .command,
        Commands::Insta { .. }
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "tiktok", "rust"])
            .unwrap()
            .command,
        Commands::Tiktok { .. }
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "git", "tokio-rs/tokio", "--diagram", "--compress"])
            .unwrap()
            .command,
        Commands::Git(ref a) if a.diagram && a.compress
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "git", "ratatui", "--search", "crates", "--awesome"])
            .unwrap()
            .command,
        Commands::Git(ref a) if a.awesome
    ));
    assert!(matches!(
        Cli::try_parse_from([
            "bs",
            "design",
            "https://example.com/",
            "--cdp-url",
            "http://127.0.0.1:9222"
        ])
        .unwrap()
        .command,
        Commands::Design(_)
    ));
    assert!(matches!(
        Cli::try_parse_from(["bs", "seo", "https://example.com/", "--keywords"])
            .unwrap()
            .command,
        Commands::Audit(ref a) if a.keywords
    ));
    assert!(matches!(
        Cli::try_parse_from([
            "bs",
            "local",
            "fn main",
            "--sessions",
            "--allow-local-root",
            ".",
            "--watch"
        ])
        .unwrap()
        .command,
        Commands::Local(ref a) if a.sessions && a.watch
    ));
    assert!(matches!(
        Cli::try_parse_from([
            "bs",
            "batch",
            r#"{"steps":[{"id":"s1","tool":"search","args":{"query":"rust"}}]}"#,
            "--compact",
            "--json"
        ])
        .unwrap()
        .command,
        Commands::Batch {
            compact: true,
            json: true,
            ..
        }
    ));
}

#[test]
fn cli_parses_v020_flags_discover_uninstall_and_optional_positionals() {
    let disc = Cli::try_parse_from([
        "bs",
        "--text-only",
        "--max-chars",
        "1200",
        "--budget-tokens",
        "300",
        "mcp",
        "--mode",
        "discover",
        "--compact-schemas",
        "--wrap-untrusted",
    ])
    .unwrap();
    assert!(disc.text_only);
    assert_eq!(disc.max_chars, Some(1200));
    assert_eq!(disc.budget_tokens, Some(300));
    assert!(matches!(
        disc.command,
        Commands::Mcp(ref a)
            if a.mode == Some(McpModeArg::Discover) && a.compact_schemas && a.wrap_untrusted
    ));

    let ff = Cli::try_parse_from(["bs", "news", "--source", "forexfactory"]).unwrap();
    assert!(matches!(ff.command, Commands::News(ref a) if a.query.is_none()));

    let ioc = Cli::try_parse_from(["bs", "hunter", "--ioc"]).unwrap();
    assert!(matches!(ioc.command, Commands::Osint(ref a) if a.ioc && a.target.is_none()));

    let un = Cli::try_parse_from([
        "bs",
        "uninstall-mcp",
        "--client",
        "cursor,codex",
        "--dry-run",
        "--yes",
    ])
    .unwrap();
    assert!(matches!(
        un.command,
        Commands::Uninstall {
            ref clients,
            dry_run: true,
            yes: true,
            ..
        } if clients == &vec!["cursor".to_string(), "codex".to_string()]
    ));
}

#[test]
fn install_detection_ignores_empty_dirs_and_prefers_native_binary() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let appdata = home.join("appdata");

    // Empty parent directories must NOT trigger false-positive detection.
    std::fs::create_dir_all(home.join(".codeium").join("windsurf")).unwrap();
    std::fs::create_dir_all(home.join(".cursor")).unwrap();
    std::fs::create_dir_all(home.join(".gemini").join("config").join("plugins")).unwrap();
    std::fs::create_dir_all(home.join(".gemini").join("antigravity")).unwrap();
    let inspected = inspect_interactive_clients(Some(home), Some(&appdata)).unwrap();
    assert!(
        inspected.iter().all(|(_, _, detected)| !*detected),
        "empty dirs caused false positives: {inspected:?}"
    );

    // Populating a real marker file detects only that client.
    std::fs::write(home.join(".cursor").join("mcp.json"), "{}").unwrap();
    let inspected2 = inspect_interactive_clients(Some(home), Some(&appdata)).unwrap();
    let detected_names: Vec<_> = inspected2
        .iter()
        .filter(|(_, _, d)| *d)
        .map(|(c, _, _)| *c)
        .collect();
    assert_eq!(detected_names, vec![McpClient::Cursor]);

    // Native binary preference over .cmd shim.
    let bin_dir = home.join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let shim = bin_dir.join("bs.cmd");
    let native_name = if cfg!(windows) { "bs.exe" } else { "bs" };
    let native = bin_dir.join(native_name);
    std::fs::write(&shim, "@echo off\n").unwrap();
    std::fs::write(&native, "bin").unwrap();
    assert_eq!(normalize_native_binary_path(&shim, Some(home)), native);

    // Malformed JSON must error cleanly without clobbering.
    let bad_path = home.join(".claude.json");
    std::fs::write(&bad_path, "{broken json").unwrap();
    assert!(
        install_mcp_configs(
            Some(McpClient::Claude),
            &native,
            McpModeArg::Lean,
            false,
            Some(home),
            Some(&appdata),
        )
        .is_err()
    );
    assert_eq!(std::fs::read_to_string(&bad_path).unwrap(), "{broken json");
}

#[test]
fn uninstall_surgically_removes_entries_preserves_siblings_and_is_idempotent() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let appdata = home.join("appdata");
    let bin = Path::new("/opt/bin/bs");

    // Seed sibling MCP servers and unrelated Antigravity plugin.
    std::fs::write(
        home.join(".claude.json"),
        r#"{"theme":"dark","mcpServers":{"keep-me":{"command":"node","args":["s.js"]}}}"#,
    )
    .unwrap();
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::write(
        home.join(".codex").join("config.toml"),
        "[mcp_servers.other]\ncommand = \"other\"\n",
    )
    .unwrap();
    let other_plugin = home
        .join(".gemini")
        .join("config")
        .join("plugins")
        .join("other-plugin");
    std::fs::create_dir_all(&other_plugin).unwrap();
    std::fs::write(other_plugin.join("plugin.json"), r#"{"name":"other"}"#).unwrap();

    // Install into Claude, Codex, and Antigravity (twice to verify idempotency + no BOM).
    let targets = [McpClient::Claude, McpClient::Codex, McpClient::Antigravity];
    for _ in 0..2 {
        install_mcp_configs_for_clients(
            &targets,
            bin,
            McpModeArg::Discover,
            &[],
            false,
            Some(home),
            Some(&appdata),
        )
        .unwrap();
    }
    let claude_bytes = std::fs::read(home.join(".claude.json")).unwrap();
    assert!(!claude_bytes.starts_with(&[0xEF, 0xBB, 0xBF]));

    // Inspect reports all 3 installed.
    let before = inspect_installed_beast_clients(Some(home), Some(&appdata)).unwrap();
    let installed_clients: Vec<_> = before
        .iter()
        .filter(|i| i.state == InstalledState::Installed)
        .map(|i| i.client)
        .collect();
    assert_eq!(
        installed_clients,
        vec![McpClient::Antigravity, McpClient::Claude, McpClient::Codex]
    );

    // Dry-run removes nothing.
    let dry =
        uninstall_mcp_configs_for_clients(&targets, true, Some(home), Some(&appdata)).unwrap();
    assert!(dry.iter().all(|r| r.removed && !r.modified));
    assert!(
        home.join(".gemini")
            .join("config")
            .join("plugins")
            .join("beast-search")
            .is_dir()
    );

    // Actual uninstall removes only Beast Search and preserves siblings & parent dirs.
    let res =
        uninstall_mcp_configs_for_clients(&targets, false, Some(home), Some(&appdata)).unwrap();
    assert!(res.iter().all(|r| r.removed && r.modified));
    assert!(
        !home
            .join(".gemini")
            .join("config")
            .join("plugins")
            .join("beast-search")
            .exists()
    );
    assert!(other_plugin.join("plugin.json").is_file());

    let claude_after_bytes = std::fs::read(home.join(".claude.json")).unwrap();
    assert!(!claude_after_bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    let claude_after: Value = serde_json::from_slice(&claude_after_bytes).unwrap();
    assert_eq!(claude_after["theme"], "dark");
    assert!(claude_after["mcpServers"]["keep-me"].is_object());
    assert!(claude_after["mcpServers"].get("beast-search").is_none());

    let codex_after = std::fs::read_to_string(home.join(".codex").join("config.toml")).unwrap();
    assert!(codex_after.contains("[mcp_servers.other]"));
    assert!(!codex_after.contains("[mcp_servers.beast-search]"));

    // Idempotent re-run reports no-op.
    let rerun =
        uninstall_mcp_configs_for_clients(&targets, false, Some(home), Some(&appdata)).unwrap();
    assert!(rerun.iter().all(|r| !r.removed && !r.modified));

    // Malformed JSON refuses to clobber during uninstall.
    let bad = home.join(".cursor");
    std::fs::create_dir_all(&bad).unwrap();
    let bad_file = bad.join("mcp.json");
    std::fs::write(&bad_file, "{bad").unwrap();
    assert!(
        uninstall_mcp_configs_for_clients(&[McpClient::Cursor], false, Some(home), Some(&appdata))
            .is_err()
    );
    assert_eq!(std::fs::read_to_string(&bad_file).unwrap(), "{bad");

    // Codex TOML writer properly escapes quotes and control characters in binary path / args.
    let special_bin = Path::new("/opt/bin/bs\"quoted");
    install_mcp_configs_for_clients(
        &[McpClient::Codex],
        special_bin,
        McpModeArg::Custom,
        &["search".to_string(), "a\"b".to_string()],
        false,
        Some(home),
        Some(&appdata),
    )
    .unwrap();
    let codex_escaped = std::fs::read_to_string(home.join(".codex").join("config.toml")).unwrap();
    assert!(
        codex_escaped.contains(r#"bs\"quoted"#) && codex_escaped.contains(r#"a\"b"#),
        "unexpected TOML: {codex_escaped}"
    );
}

#[test]
fn filterable_multi_select_hides_uninstalled_until_toggled() {
    let entries = vec![
        FilterableItem {
            item: SelectItem::new("cursor", "cursor", "installed", true),
            primary: true,
        },
        FilterableItem {
            item: SelectItem::new("windsurf", "windsurf", "not found", false),
            primary: false,
        },
    ];
    let mut state = FilterableMultiSelectState::new("Select clients", entries);
    assert!(!state.show_all);
    let initial = state.render();
    assert!(initial.contains("cursor"));
    assert!(!initial.contains("windsurf"));
    assert!(initial.contains("Show all clients"));

    // Toggle "Show all clients" via KeyAction::ToggleShowAll.
    assert_eq!(
        state.handle_key(KeyAction::ToggleShowAll),
        StepOutcome::Continue
    );
    assert!(state.show_all);
    let expanded = state.render();
    assert!(expanded.contains("windsurf"));
    assert!(expanded.contains("Show installed clients only"));
}

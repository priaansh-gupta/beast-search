#![forbid(unsafe_code)]
//! Interactive terminal helpers: Beast Search ASCII banner, `bs>` REPL,
//! `install-mcp` wizard, and TTY-only `stderr` progress lines.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;

use bs_core::error::{BeastError, Result};
use clap::Parser;

use crate::cli::{Cli, McpModeArg, dispatch};
use crate::config::{AVAILABLE_TOOLS, BsConfig, ConfigMcpMode, DEFAULT_LEAN_TOOLS};
use crate::install_mcp::{
    InstallReport, McpClient, inspect_interactive_clients, install_mcp_configs_for_clients,
};
use crate::tui::{
    BOLD, FilterableItem, RESET, RUST_GOLD, RUST_PRIMARY, RUST_SAGE, SelectItem, multi_select,
    multi_select_filterable, select_one,
};
use crate::uninstall::{
    InstalledState, UninstallReport, inspect_installed_beast_clients,
    uninstall_mcp_configs_for_clients,
};

const BANNER: &str = r#"
 ██████╗ ███████╗ █████╗ ███████╗████████╗   ███████╗███████╗ █████╗ ██████╗  ██████╗██╗  ██╗
 ██╔══██╗██╔════╝██╔══██╗██╔════╝╚══██╔══╝   ██╔════╝██╔════╝██╔══██╗██╔══██╗██╔════╝██║  ██║
 ██████╔╝█████╗  ███████║███████╗   ██║      ███████╗█████╗  ███████║██████╔╝██║     ███████║
 ██╔══██╗██╔══╝  ██╔══██║╚════██║   ██║      ╚════██║██╔══╝  ██╔══██║██╔══██╗██║     ██╔══██║
 ██████╔╝███████╗██║  ██║███████║   ██║      ███████║███████╗██║  ██║██║  ██║╚██████╗██║  ██║
 ╚═════╝ ╚══════╝╚═╝  ╚═╝╚══════╝   ╚═╝      ╚══════╝╚══════╝╚═╝  ╚═╝╚═╝  ╚═╝ ╚═════╝╚═╝  ╚═╝
"#;

/// Prints the Beast Search ASCII art banner to `stderr` when running in a TTY.
pub fn print_banner() {
    if !io::stderr().is_terminal() {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    eprintln!(
        "{RUST_PRIMARY}{BOLD}{BANNER}{RESET}  {RUST_GOLD}v{version}{RESET} {RUST_SAGE}· Stealth Search · Fetch · Extract · Crawl · MCP{RESET}\n"
    );
}

/// Prints a concise progress line to `stderr` only when `stderr` is a TTY and `quiet` is false.
pub fn status_line(quiet: bool, tag: &str, message: &str) {
    if quiet || !io::stderr().is_terminal() {
        return;
    }
    eprintln!("{RUST_GOLD}[{tag}]{RESET} {message}");
}

/// Returns `true` when `bs` was launched with no arguments inside an interactive TTY.
pub fn should_launch_repl() -> bool {
    std::env::args_os().len() == 1 && io::stdin().is_terminal() && io::stdout().is_terminal()
}

/// Runs the interactive `bs>` command loop until `exit`, `quit`, or EOF.
pub async fn run_repl() -> Result<()> {
    print_banner();
    println!(
        "Quick commands: search <query> | fetch <url> | crawl <url> | install-mcp | update | help | exit\n"
    );

    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let mut line = String::new();

    loop {
        print!("{RUST_PRIMARY}{BOLD}bs>{RESET} ");
        io::stdout().flush()?;
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            println!();
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if matches!(trimmed, "exit" | "quit" | ":q") {
            break;
        }
        if trimmed == "help" {
            println!(
                "Examples:\n  search \"rust html5ever\" --limit 5\n  fetch https://example.com/ --format md\n  crawl https://example.com/docs --depth 1 --max-pages 20\n  install-mcp\n  update --check\n  exit"
            );
            continue;
        }
        let words = split_shell_words(trimmed)?;
        let mut argv = Vec::with_capacity(words.len() + 1);
        argv.push("bs".to_string());
        argv.extend(words);
        match Cli::try_parse_from(argv) {
            Ok(cli) => {
                if let Err(err) = Box::pin(dispatch(cli)).await {
                    eprintln!("error: {err}");
                }
            }
            Err(err) => {
                let _ = err.print();
            }
        }
    }
    Ok(())
}

/// Interactive 3-step `bs install-mcp` wizard when run without flags in a TTY.
pub fn run_install_mcp_interactive(
    exe: &Path,
    default_mode: McpModeArg,
) -> Result<Vec<InstallReport>> {
    print_banner();

    // Step 1: Choose Lean / Discover / Full / Custom
    let default_idx = match default_mode {
        McpModeArg::Lean => 0,
        McpModeArg::Discover => 1,
        McpModeArg::Full => 2,
        McpModeArg::Custom => 3,
    };
    let mode_choice = select_one(
        "Step 1/3 · Choose MCP tool exposure mode:",
        vec![
            SelectItem::new(
                "lean",
                "Lean",
                "2 tools: search, fetch (<= 1,100 chars schema)",
                false,
            ),
            SelectItem::new(
                "discover",
                "Discover",
                "2-tool meta-router (search_tools + call_tool) -> all 32+ tools",
                false,
            ),
            SelectItem::new(
                "full",
                "Full",
                "All 32 tools (web, dev, design, social, jobs, books, hunter, batch)",
                false,
            ),
            SelectItem::new(
                "custom",
                "Custom",
                "Multi-select exact tools to enable",
                false,
            ),
        ],
        default_idx,
    )?;

    let (mode, config_mode, tools) = match mode_choice.as_str() {
        "discover" => (McpModeArg::Discover, ConfigMcpMode::Full, Vec::new()),
        "full" => (
            McpModeArg::Full,
            ConfigMcpMode::Full,
            AVAILABLE_TOOLS
                .iter()
                .map(|(n, _)| (*n).to_string())
                .collect::<Vec<_>>(),
        ),
        "custom" => {
            // Step 2: Multi-select exact tools/domains
            let existing = BsConfig::load().unwrap_or_default();
            let tool_items: Vec<SelectItem> = AVAILABLE_TOOLS
                .iter()
                .map(|(name, desc)| {
                    let checked = if existing.enabled_tools.is_empty() {
                        DEFAULT_LEAN_TOOLS.contains(name)
                    } else {
                        existing.enabled_tools.iter().any(|t| t == name)
                    };
                    SelectItem::new(*name, *name, *desc, checked)
                })
                .collect();
            let chosen = multi_select("Step 2/3 · Select MCP tools to enable:", tool_items)?;
            (McpModeArg::Custom, ConfigMcpMode::Custom, chosen)
        }
        _ => (
            McpModeArg::Lean,
            ConfigMcpMode::Lean,
            DEFAULT_LEAN_TOOLS
                .iter()
                .map(|s| (*s).to_string())
                .collect::<Vec<_>>(),
        ),
    };

    // Persist selection in config.toml (best-effort if config dir is writable)
    if let Ok(mut cfg) = BsConfig::load() {
        cfg.mcp_mode = config_mode;
        cfg.enabled_tools = tools.clone();
        let _ = cfg.save();
    }

    // Step 3: Multi-select installed coding IDEs/clients (with "Show all clients" toggle)
    let inspected = inspect_interactive_clients(None, None)?;
    let client_entries: Vec<FilterableItem> = inspected
        .iter()
        .map(|(client, path, detected)| {
            let status = if *detected { "installed" } else { "not found" };
            FilterableItem {
                item: SelectItem::new(
                    client.to_string(),
                    format!("{client:<14}"),
                    format!("{} ({status})", path.display()),
                    *detected,
                ),
                primary: *detected,
            }
        })
        .collect();
    let any_detected = client_entries.iter().any(|e| e.primary);
    let step_label = if !any_detected {
        "Step 2/2 · No installed clients auto-detected — select target(s):"
    } else if mode == McpModeArg::Custom {
        "Step 3/3 · Select installed IDEs/clients to configure:"
    } else {
        "Step 2/2 · Select installed IDEs/clients to configure:"
    };
    let selected_ids = multi_select_filterable(step_label, client_entries)?;
    let selected_clients: Vec<McpClient> = inspected
        .into_iter()
        .filter(|(c, _, _)| selected_ids.iter().any(|id| id == &c.to_string()))
        .map(|(c, _, _)| c)
        .collect();

    if selected_clients.is_empty() {
        return Ok(Vec::new());
    }

    install_mcp_configs_for_clients(&selected_clients, exe, mode, &tools, false, None, None)
}

/// Interactive `bs uninstall` multi-select menu with explicit confirmation step.
pub fn run_uninstall_interactive(dry_run: bool) -> Result<Vec<UninstallReport>> {
    print_banner();
    let inspected = inspect_installed_beast_clients(None, None)?;
    let installed: Vec<_> = inspected
        .into_iter()
        .filter(|info| info.state != InstalledState::NotInstalled)
        .collect();

    if installed.is_empty() {
        return Ok(Vec::new());
    }

    let items: Vec<SelectItem> = installed
        .iter()
        .map(|info| {
            let (desc, checked) = match &info.state {
                InstalledState::Installed => (info.path.display().to_string(), true),
                InstalledState::MalformedJson(err) => (
                    format!("{} (invalid JSON: {err})", info.path.display()),
                    false,
                ),
                InstalledState::NotInstalled => (info.path.display().to_string(), false),
            };
            SelectItem::new(
                info.client.to_string(),
                format!("{:<14}", info.client),
                desc,
                checked,
            )
        })
        .collect();

    let selected_ids = multi_select(
        "Step 1/2 · Select Beast Search installations to remove:",
        items,
    )?;
    let selected_clients: Vec<McpClient> = installed
        .into_iter()
        .filter(|info| selected_ids.iter().any(|id| id == &info.client.to_string()))
        .map(|info| info.client)
        .collect();

    if selected_clients.is_empty() {
        return Ok(Vec::new());
    }

    let confirm_label = if dry_run {
        format!(
            "Step 2/2 · Preview removal for {} client(s)?",
            selected_clients.len()
        )
    } else {
        format!(
            "Step 2/2 · Remove Beast Search from {} client(s)? (sibling MCP servers preserved)",
            selected_clients.len()
        )
    };
    let decision = select_one(
        &confirm_label,
        vec![
            SelectItem::new("cancel", "Cancel", "Make no changes", false),
            SelectItem::new(
                "remove",
                if dry_run {
                    "Preview"
                } else {
                    "Confirm removal"
                },
                selected_clients
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
                false,
            ),
        ],
        0,
    )?;

    if decision != "remove" {
        return Err(BeastError::Config("uninstall cancelled".into()));
    }

    uninstall_mcp_configs_for_clients(&selected_clients, dry_run, None, None)
}

/// Parses comma-separated 1-based client indices (empty returns all detected clients).
pub fn parse_client_selection(raw: &str, detected: &[InstallReport]) -> Result<Vec<McpClient>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        return Ok(detected.iter().map(|r| r.client).collect());
    }
    let mut out = Vec::new();
    for part in trimmed.split(',') {
        let num: usize = part.trim().parse().map_err(|_| {
            BeastError::Config(format!("invalid client selection `{}`", part.trim()))
        })?;
        let item = detected.get(num.saturating_sub(1)).ok_or_else(|| {
            BeastError::Config(format!(
                "selection `{num}` out of range 1..={}",
                detected.len()
            ))
        })?;
        if !out.contains(&item.client) {
            out.push(item.client);
        }
    }
    Ok(out)
}

/// Splits a REPL line into shell-like arguments, supporting single and double quotes.
pub fn split_shell_words(input: &str) -> Result<Vec<String>> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut in_token = false;

    for ch in input.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                in_token = true;
            }
            None if ch.is_whitespace() => {
                if in_token {
                    args.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            None => {
                current.push(ch);
                in_token = true;
            }
        }
    }

    if quote.is_some() {
        return Err(BeastError::Config("unterminated quote in command".into()));
    }
    if in_token {
        args.push(current);
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn splits_quoted_shell_words_cleanly() {
        let words = split_shell_words(r#"search "rust async tokio" --limit 5"#).unwrap();
        assert_eq!(words, vec!["search", "rust async tokio", "--limit", "5"]);
        assert!(split_shell_words(r#"search "unclosed"#).is_err());
    }

    #[test]
    fn parses_interactive_client_selection() {
        let detected = vec![
            InstallReport {
                client: McpClient::ClaudeDesktop,
                path: PathBuf::from("a"),
                written: false,
            },
            InstallReport {
                client: McpClient::Cursor,
                path: PathBuf::from("b"),
                written: false,
            },
        ];
        assert_eq!(
            parse_client_selection("", &detected).unwrap(),
            vec![McpClient::ClaudeDesktop, McpClient::Cursor]
        );
        assert_eq!(
            parse_client_selection("2", &detected).unwrap(),
            vec![McpClient::Cursor]
        );
        assert!(parse_client_selection("9", &detected).is_err());
    }
}

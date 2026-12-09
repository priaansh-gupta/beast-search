#![forbid(unsafe_code)]
//! Interactive terminal helpers: Beast Search ASCII banner, `bs>` REPL,
//! `install-mcp` wizard, and TTY-only `stderr` progress lines.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;

use bs_core::error::{BeastError, Result};
use clap::Parser;

use crate::cli::{Cli, McpModeArg, dispatch};
use crate::install_mcp::{InstallReport, McpClient, install_mcp_configs};

const BANNER: &str = r#"
  ____                 _     ____                      _
 | __ )  ___  __ _ ___| |_  / ___|  ___  __ _ _ __ ___| |__
 |  _ \ / _ \/ _` / __| __| \___ \ / _ \/ _` | '__/ __| '_ \
 | |_) |  __/ (_| \__ \ |_   ___) |  __/ (_| | | | (__| | | |
 |____/ \___|\__,_|___/\__| |____/ \___|\__,_|_|  \___|_| |_|
"#;

/// Prints the Beast Search ASCII art banner to `stderr` when running in a TTY.
pub fn print_banner() {
    if !io::stderr().is_terminal() {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    eprintln!(
        "\x1b[38;5;208m{BANNER}\x1b[0m  \x1b[36mv{version}\x1b[0m · Stealth Search · Fetch · Extract · Crawl · MCP\n"
    );
}

/// Prints a concise progress line to `stderr` only when `stderr` is a TTY and `quiet` is false.
pub fn status_line(quiet: bool, tag: &str, message: &str) {
    if quiet || !io::stderr().is_terminal() {
        return;
    }
    eprintln!("\x1b[36m[{tag}]\x1b[0m {message}");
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
        print!("\x1b[38;5;208mbs>\x1b[0m ");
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

/// Interactive `bs install-mcp` prompt when `--client` and `--yes` are omitted in a TTY.
pub fn run_install_mcp_interactive(
    exe: &Path,
    default_mode: McpModeArg,
) -> Result<Vec<InstallReport>> {
    print_banner();
    let detected = install_mcp_configs(None, exe, default_mode, true, None, None)?;
    if detected.is_empty() {
        return Ok(Vec::new());
    }

    println!("Detected MCP clients:");
    for (idx, item) in detected.iter().enumerate() {
        println!(
            "  [{}] {:<14} ({})",
            idx + 1,
            item.client,
            item.path.display()
        );
    }
    print!("Select clients (comma-separated, or Enter for all): ");
    io::stdout().flush()?;

    let mut choice = String::new();
    io::stdin().read_line(&mut choice)?;
    let selected = parse_client_selection(&choice, &detected)?;

    print!("Tool mode: [1] lean (930 chars)  [2] full (+extract, +fetch_batch) [default 1]: ");
    io::stdout().flush()?;
    let mut mode_line = String::new();
    io::stdin().read_line(&mut mode_line)?;
    let mode = match mode_line.trim() {
        "2" | "full" => McpModeArg::Full,
        _ => default_mode,
    };

    let mut out = Vec::with_capacity(selected.len());
    for client in selected {
        out.extend(install_mcp_configs(
            Some(client),
            exe,
            mode,
            false,
            None,
            None,
        )?);
    }
    Ok(out)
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

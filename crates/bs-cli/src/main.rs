#![forbid(unsafe_code)]
//! Unified CLI binary (`bs`) entrypoint with capped Tokio runtime.

use std::io::IsTerminal;
use std::process::ExitCode;

use clap::Parser;

use bs_cli::tui::{RESET, RUST_PRIMARY};
use bs_cli::{Cli, dispatch};

fn main() -> ExitCode {
    match std::thread::Builder::new()
        .name("bs-main".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(run_main)
    {
        Ok(handle) => handle.join().unwrap_or(ExitCode::FAILURE),
        Err(_) => run_main(),
    }
}

fn args_want_json<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut wants = false;
    for arg in args.into_iter().skip(1) {
        let s = arg.as_ref();
        if s == "--" {
            break;
        }
        if s == "--json" {
            wants = true;
        } else if let Some(val) = s.strip_prefix("--json=") {
            if val.eq_ignore_ascii_case("true") {
                wants = true;
            } else if val.eq_ignore_ascii_case("false") {
                wants = false;
            }
        }
    }
    wants
}

fn is_global_flag_with_value(flag: &str) -> bool {
    matches!(flag, "--max-chars" | "--budget-tokens")
}

fn is_url_target_command(cmd: &str) -> bool {
    matches!(
        cmd.to_ascii_lowercase().as_str(),
        "fetch" | "extract" | "crawl" | "map" | "audit" | "seo" | "design" | "site-check"
    )
}

fn looks_like_url_or_domain_arg(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() || t.chars().any(char::is_whitespace) || t.starts_with('-') {
        return false;
    }
    matches!(
        bs_cli::input_heal::detect_input(t),
        bs_cli::input_heal::DetectedInput::Url(_)
            | bs_cli::input_heal::DetectedInput::BareDomain(_)
    )
}

/// Deterministically reorders obvious misplaced CLI arguments before re-parsing with clap.
///
/// Handles:
/// - Flags placed before a subcommand: `bs --limit 5 search rust` -> `bs search rust --limit 5`
/// - URL/domain placed before a fetch-like subcommand: `bs https://example.com fetch` -> `bs fetch https://example.com`
///
/// Strictly refuses to reorder when:
/// - An explicit `--` separator appears before the subcommand.
/// - `--help`/`-h`/`--version`/`-V` appears before the subcommand.
/// - Any token before the subcommand contains whitespace (quoted literal query).
/// - Two or more tokens match `KNOWN_SUBCOMMANDS` (ambiguous multi-subcommand input).
fn reorder_misplaced_args(args: &[String]) -> Option<Vec<String>> {
    if args.len() < 3 {
        return None;
    }
    let rest = &args[1..];
    for tok in rest {
        if tok == "--" {
            return None;
        }
        if matches!(tok.as_str(), "-h" | "--help" | "-v" | "-V" | "--version") {
            return None;
        }
    }

    // Refuse ambiguous multi-subcommand invocations.
    let sub_positions: Vec<(usize, String)> = rest
        .iter()
        .enumerate()
        .filter_map(|(i, tok)| {
            if tok.starts_with('-') || tok.chars().any(char::is_whitespace) {
                return None;
            }
            let lower = tok.to_ascii_lowercase();
            bs_cli::input_heal::KNOWN_SUBCOMMANDS
                .contains(&lower.as_str())
                .then_some((i, lower))
        })
        .collect();
    if sub_positions.len() != 1 {
        return None;
    }
    let (sub_idx, sub_name) = &sub_positions[0];
    if *sub_idx == 0 {
        return None;
    }

    let leading = &rest[..*sub_idx];
    let trailing = &rest[*sub_idx + 1..];

    // Guard against quoted literal multi-word queries before the subcommand.
    if leading.iter().any(|t| t.chars().any(char::is_whitespace)) {
        return None;
    }

    // Pattern B: `bs https://example.com fetch [flags...]`
    if leading.len() == 1
        && is_url_target_command(sub_name)
        && looks_like_url_or_domain_arg(&leading[0])
    {
        let mut out = Vec::with_capacity(args.len());
        out.push(args[0].clone());
        out.push(rest[*sub_idx].clone());
        out.push(leading[0].clone());
        out.extend(trailing.iter().cloned());
        return Some(out);
    }

    // Pattern A: `bs --limit 5 search rust` or `bs --limit=5 search rust`
    let mut moved_flags: Vec<String> = Vec::new();
    let mut keep_global: Vec<String> = Vec::new();
    let mut i = 0;
    while i < leading.len() {
        let tok = &leading[i];
        if !tok.starts_with('-') {
            return None;
        }
        let flag_name = tok.split('=').next().unwrap_or(tok.as_str());
        if tok.contains('=') {
            if is_global_flag_with_value(flag_name) {
                keep_global.push(tok.clone());
            } else {
                moved_flags.push(tok.clone());
            }
            i += 1;
            continue;
        }
        if is_global_flag_with_value(flag_name) {
            keep_global.push(tok.clone());
            if i + 1 < leading.len() && !leading[i + 1].starts_with('-') {
                keep_global.push(leading[i + 1].clone());
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if matches!(
            flag_name,
            "--text-only" | "--quiet" | "--no-color" | "--wrap-untrusted"
        ) {
            keep_global.push(tok.clone());
            i += 1;
            continue;
        }
        moved_flags.push(tok.clone());
        if i + 1 < leading.len() && !leading[i + 1].starts_with('-') {
            moved_flags.push(leading[i + 1].clone());
            i += 2;
        } else {
            i += 1;
        }
    }

    if moved_flags.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(args.len());
    out.push(args[0].clone());
    out.extend(keep_global);
    out.push(rest[*sub_idx].clone());
    out.extend(trailing.iter().cloned());
    out.extend(moved_flags);
    Some(out)
}

fn run_main() -> ExitCode {
    let interactive_repl = bs_cli::interactive::should_launch_repl();
    let raw_args: Vec<String> = if interactive_repl {
        Vec::new()
    } else {
        std::env::args().collect()
    };
    let wants_json = !interactive_repl && args_want_json(&raw_args);
    let cli = if interactive_repl {
        None
    } else {
        match Cli::try_parse_from(&raw_args) {
            Ok(parsed) => Some(parsed),
            Err(err) => {
                if let Some(reordered) = reorder_misplaced_args(&raw_args)
                    && let Ok(parsed) = Cli::try_parse_from(&reordered)
                {
                    if !wants_json && std::io::stderr().is_terminal() {
                        eprintln!(
                            "note: auto-reordered arguments to '{}'",
                            reordered[1..].join(" ")
                        );
                    }
                    Some(parsed)
                } else {
                    if wants_json && err.exit_code() == 2 {
                        let env = bs_cli::input_heal::error_envelope_from_clap_error_for_args(
                            &err, &raw_args,
                        );
                        println!("{}", env.to_json_string());
                        return ExitCode::from(2);
                    }
                    err.exit();
                }
            }
        }
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .thread_stack_size(2 * 1024 * 1024)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("bs: failed to initialize tokio runtime: {err}");
            return ExitCode::FAILURE;
        }
    };

    let res = if let Some(cmd) = cli {
        runtime.block_on(dispatch(cmd))
    } else {
        runtime.block_on(bs_cli::interactive::run_repl())
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            if !wants_json {
                let rendered = bs_cli::cli::format_cli_error(&err, false);
                if std::io::stderr().is_terminal() {
                    eprintln!("{RUST_PRIMARY}bs:{RESET} {rendered}");
                } else {
                    eprintln!("bs: {rendered}");
                }
            }
            ExitCode::from(bs_cli::cli::error_exit_code(&err))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{args_want_json, reorder_misplaced_args};

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn json_preparse_handles_equals_and_double_dash() {
        assert!(args_want_json(["bs", "search", "rust", "--json"]));
        assert!(args_want_json(["bs", "search", "rust", "--json=true"]));
        assert!(args_want_json(["bs", "search", "rust", "--json=TRUE"]));
        assert!(!args_want_json(["bs", "search", "rust", "--json=false"]));
        assert!(!args_want_json([
            "bs",
            "search",
            "rust",
            "--json",
            "--json=false"
        ]));
        assert!(args_want_json([
            "bs",
            "search",
            "rust",
            "--json=false",
            "--json=true"
        ]));
        assert!(!args_want_json(["bs", "search", "--", "--json"]));
        assert!(!args_want_json(["bs", "search", "--", "--json=true"]));
        assert!(args_want_json([
            "bs",
            "search",
            "--json=true",
            "--",
            "--json=false"
        ]));
    }

    #[test]
    fn reorder_recovers_flags_and_url_without_mangling_guards() {
        assert_eq!(
            reorder_misplaced_args(&s(&["bs", "--limit", "5", "search", "rust"])),
            Some(s(&["bs", "search", "rust", "--limit", "5"]))
        );
        assert_eq!(
            reorder_misplaced_args(&s(&["bs", "https://example.com", "fetch"])),
            Some(s(&["bs", "fetch", "https://example.com"]))
        );
        assert_eq!(
            reorder_misplaced_args(&s(&["bs", "--", "--limit", "5", "search", "rust"])),
            None
        );
        assert_eq!(
            reorder_misplaced_args(&s(&["bs", "--limit", "5", "search", "fetch"])),
            None
        );
        assert_eq!(
            reorder_misplaced_args(&s(&["bs", "rust async", "search"])),
            None
        );
    }
}

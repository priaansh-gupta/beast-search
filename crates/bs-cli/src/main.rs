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

fn run_main() -> ExitCode {
    let interactive_repl = bs_cli::interactive::should_launch_repl();
    let cli = if interactive_repl {
        None
    } else {
        let raw_args: Vec<String> = std::env::args().collect();
        let wants_json = raw_args.iter().any(|a| a == "--json");
        match Cli::try_parse_from(&raw_args) {
            Ok(parsed) => Some(parsed),
            Err(err) => {
                if wants_json && err.exit_code() == 2 {
                    let payload = serde_json::json!({
                        "error": err.to_string().trim(),
                        "code": "INVALID_ARGS",
                        "exit_code": 2,
                    });
                    println!("{payload}");
                    return ExitCode::from(2);
                }
                err.exit();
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

    let wants_json = !interactive_repl && std::env::args().any(|a| a == "--json");
    let res = if let Some(cmd) = cli {
        runtime.block_on(dispatch(cmd))
    } else {
        runtime.block_on(bs_cli::interactive::run_repl())
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            if !wants_json {
                if std::io::stderr().is_terminal() {
                    eprintln!("{RUST_PRIMARY}bs:{RESET} {err}");
                } else {
                    eprintln!("bs: {err}");
                }
            }
            if matches!(
                err,
                bs_core::error::BeastError::Config(_) | bs_core::error::BeastError::InvalidUrl(_)
            ) {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

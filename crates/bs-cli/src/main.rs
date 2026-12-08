#![forbid(unsafe_code)]
//! Unified CLI binary (`bs`) entrypoint with capped Tokio runtime.

use std::process::ExitCode;

use clap::Parser;

use bs_cli::{Cli, dispatch};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .thread_stack_size(512 * 1024)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("bs: failed to initialize tokio runtime: {err}");
            return ExitCode::FAILURE;
        }
    };

    match runtime.block_on(dispatch(cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("bs: {err}");
            ExitCode::FAILURE
        }
    }
}

#![forbid(unsafe_code)]
//! Unified CLI library and command handlers for the `bs` binary.
//!
//! Exposes `search`, `fetch`, `extract`, `crawl`, `mcp`, `install-mcp`, and `bench`
//! subcommands over [`bs_core`], [`bs_extract`], [`bs_challenge`],
//! [`bs_search`], [`bs_crawl`], and [`bs_mcp`].

pub mod bench;
pub mod cli;
pub mod config;
pub mod install_mcp;
pub mod interactive;
pub mod resolve;
pub mod smoke;
pub mod tui;
pub mod update;
pub mod wire;
pub mod wire_domains;
pub mod wire_ext;
pub mod wire_v019;

pub use cli::{Cli, Commands, ConfigMcpModeArg, ExtractMethod, McpClientArg, McpModeArg, dispatch};
pub use config::{BsConfig, ConfigMcpMode};
pub use install_mcp::{InstallReport, McpClient, install_mcp_configs};

#![forbid(unsafe_code)]
//! Unified CLI library and command handlers for the `bs` binary.
//!
//! Exposes `search`, `fetch`, `extract`, `crawl`, `mcp`, `install-mcp`, and `bench`
//! subcommands over [`bs_core`], [`bs_extract`], [`bs_challenge`],
//! [`bs_search`], [`bs_crawl`], and [`bs_mcp`].

pub mod academia_cli;
pub mod analytics_cli;
pub mod auth_cli;
pub mod bench;
pub mod cli;
pub mod config;
pub mod custom_source;
pub mod hook;
pub mod input_heal;
pub mod install_mcp;
pub mod interactive;
pub mod normalize;
pub mod resolve;
pub mod runtime_fetch;
pub mod smoke;
pub mod sources_cli;
pub mod tui;
pub mod uninstall;
pub mod update;
pub mod wire;
pub mod wire_domains;
pub mod wire_e3;
pub mod wire_ext;
pub mod wire_v019;
pub mod wire_v21;

pub use cli::{Cli, Commands, ConfigMcpModeArg, ExtractMethod, McpClientArg, McpModeArg, dispatch};
pub use config::{BsConfig, ConfigMcpMode};
pub use install_mcp::{InstallReport, McpClient, install_mcp_configs, resolve_native_binary_path};
pub use uninstall::{
    InstalledClientInfo, InstalledState, UninstallReport, binary_uninstall_instructions,
    inspect_installed_beast_clients, uninstall_mcp_configs_for_clients,
};

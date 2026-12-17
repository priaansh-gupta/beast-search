#![forbid(unsafe_code)]
//! `clap` derive CLI definitions and command dispatch for `bs`.

use std::io::IsTerminal;
use std::path::PathBuf;

use bs_core::error::Result;
use clap::{Parser, Subcommand, ValueEnum};

use crate::bench::{BenchOptions, run_bench};
use crate::install_mcp::{McpClient, install_mcp_configs};
use crate::interactive::{run_install_mcp_interactive, run_repl, status_line};
use crate::update::run_update;
use crate::wire::{
    run_crawl, run_extract, run_fetch, run_map, run_mcp, run_search, run_search_batch,
};

/// Standalone zero-dependency Rust stealth web search, fetch, extract, crawl, and MCP server.
#[derive(Debug, Parser)]
#[command(name = "bs", version, about)]
pub struct Cli {
    /// Subcommand to execute.
    #[command(subcommand)]
    pub command: Commands,
}

/// Top-level `bs` subcommands.
#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Run a meta-search query across concurrent engines.
    Search {
        /// Search query string.
        query: String,
        /// Maximum number of results (1..=20).
        #[arg(long, default_value_t = 8)]
        limit: usize,
        /// Emit structured JSON instead of plain-text search output.
        #[arg(long)]
        json: bool,
    },
    /// Run up to 5 meta-search queries sequentially with per-query deduplicated results.
    SearchBatch {
        /// Search queries (1..=5).
        #[arg(required = true, num_args = 1..=5)]
        queries: Vec<String>,
        /// Maximum number of results per query (1..=20).
        #[arg(long, default_value_t = 8)]
        limit: usize,
        /// Emit structured JSON instead of plain-text output.
        #[arg(long)]
        json: bool,
    },
    /// Fetch a web page with stealth TLS impersonation and offline challenge solving.
    Fetch {
        /// Target `http://` or `https://` URL.
        url: String,
        /// Output format (`md`, `markdown`, `text`, `html`).
        #[arg(long, default_value = "md")]
        format: String,
        /// Optional CSS selector to extract matching elements.
        #[arg(short = 's', long)]
        css: Option<String>,
        /// Browser TLS impersonation (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`).
        #[arg(long, default_value = "safari")]
        impersonate: String,
        /// Disable link-preview fallback user agents when blocked.
        #[arg(long)]
        no_fallbacks: bool,
        /// Disable offline QuickJS bot-challenge solving.
        #[arg(long)]
        no_challenges: bool,
        /// Total fetch timeout in milliseconds.
        #[arg(long, default_value_t = 30_000)]
        timeout: u64,
        /// Disable Markdown negotiation and content pruning (raw extraction).
        #[arg(long)]
        raw: bool,
        /// Prepend an H1-H3 heading outline with character offsets.
        #[arg(long)]
        outline: bool,
        /// Strip hyperlink targets, keeping only anchor text.
        #[arg(long)]
        no_links: bool,
        /// Maximum character budget for fence-safe Markdown truncation.
        #[arg(long)]
        max_chars: Option<usize>,
        /// Emit structured JSON instead of formatted text.
        #[arg(long)]
        json: bool,
    },
    /// Perform an HTTP request and write extracted output to a file.
    Extract {
        /// HTTP method (`get`, `post`, `put`, `delete`).
        #[arg(value_enum)]
        method: ExtractMethod,
        /// Target `http://` or `https://` URL.
        url: String,
        /// Output file path (extension `.md`/`.txt`/`.html`/`.json` sets format).
        out: PathBuf,
        /// Optional CSS selector filter.
        #[arg(short = 's', long = "css-selector")]
        css_selector: Option<String>,
        /// Keep only dominant main/article content.
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        main_only: bool,
        /// Additional request header in `"Key: Value"` format (repeatable).
        #[arg(short = 'H', long = "header")]
        headers: Vec<String>,
        /// Request body data string for `post` / `put`.
        #[arg(short = 'd', long)]
        data: Option<String>,
        /// JSON request body string for `post` / `put`.
        #[arg(short = 'j', long)]
        json: Option<String>,
        /// Cookies string in `"name1=val1; name2=val2"` format.
        #[arg(long)]
        cookies: Option<String>,
        /// Browser TLS impersonation profile.
        #[arg(long, default_value = "safari")]
        impersonate: String,
        /// Timeout in seconds.
        #[arg(long, default_value_t = 30)]
        timeout: u64,
    },
    /// Crawl a site with bounded memory, AutoThrottle, and optional `redb` checkpointing.
    Crawl {
        /// Seed URL to start crawling from.
        url: String,
        /// Maximum link depth.
        #[arg(long, default_value_t = 2)]
        depth: usize,
        /// Maximum total pages to fetch.
        #[arg(long, default_value_t = 500)]
        max_pages: usize,
        /// Concurrent crawl workers.
        #[arg(long, default_value_t = 4)]
        concurrency: usize,
        /// Output file path (`.jsonl`, `.csv`, or `.md`).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Explicit output format (`jsonl`, `csv`, `md`).
        #[arg(long)]
        format: Option<String>,
        /// Checkpoint directory for `redb` pause/resume state.
        #[arg(long)]
        crawldir: Option<PathBuf>,
        /// Obey `robots.txt` directives.
        #[arg(long)]
        robots: bool,
        /// Restrict crawl to allowed domain(s) (repeatable).
        #[arg(long = "allowed-domain")]
        allowed_domains: Vec<String>,
        /// Optional CSS selector scoping page extraction.
        #[arg(short = 's', long = "css-selector")]
        css_selector: Option<String>,
        /// Emit crawl stats as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Discover site URLs from `/llms.txt`, `/robots.txt`, sitemaps, and 1-hop links.
    Map {
        /// Seed `http://` or `https://` URL.
        url: String,
        /// Maximum discovered URLs to return.
        #[arg(long, default_value_t = 200)]
        max_urls: usize,
        /// Skip 1-hop HTML link extraction on the seed page.
        #[arg(long)]
        no_links: bool,
        /// Emit structured JSON instead of plain-text output.
        #[arg(long)]
        json: bool,
    },
    /// Run the Beast Search MCP server (`stdio` by default or `--http`).
    Mcp {
        /// Serve over Streamable HTTP (`/mcp`) instead of `stdio`.
        #[arg(long)]
        http: bool,
        /// Bind host for `--http`.
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        /// Bind port for `--http`.
        #[arg(long, default_value_t = 8080)]
        port: u16,
        /// Shared Bearer token for `--http` (or set `BEAST_MCP_AUTH_TOKEN`).
        #[arg(long, env = "BEAST_MCP_AUTH_TOKEN")]
        auth_token: Option<String>,
        /// Allowed `Host` header values for DNS-rebinding protection (repeatable).
        #[arg(long = "allowed-host")]
        allowed_hosts: Vec<String>,
        /// Allow unauthenticated `--http` on non-loopback interfaces.
        #[arg(long)]
        no_auth: bool,
        /// Tool exposure profile (`lean` = 2 tools, `full` = 4 tools).
        #[arg(long, value_enum, default_value_t = McpModeArg::Lean)]
        mode: McpModeArg,
        /// Expose `format` and `css_selector` on `fetch` in lean mode.
        #[arg(long)]
        extended_params: bool,
        /// Disable link-preview fallback user agents when blocked.
        #[arg(long)]
        no_fallbacks: bool,
        /// Optional external Chromium WebSocket CDP endpoint (`ws://...`).
        #[arg(long)]
        cdp_url: Option<String>,
    },
    /// Register `bs mcp` in local MCP client configuration files.
    InstallMcp {
        /// Specific client to configure (auto-detects installed clients if omitted).
        #[arg(long, value_enum)]
        client: Option<McpClientArg>,
        /// Print intended config changes without writing files.
        #[arg(long)]
        dry_run: bool,
        /// Skip interactive prompts and configure all detected clients.
        #[arg(short = 'y', long)]
        yes: bool,
        /// MCP tool mode to register (`lean` or `full`).
        #[arg(long, value_enum, default_value_t = McpModeArg::Lean)]
        mode: McpModeArg,
    },
    /// Run live bot-detection and/or search quality benchmarks with Peak RSS reporting.
    Bench {
        /// Run the 64-site bot-detection benchmark (`fixtures/bots_sites.json`).
        #[arg(long)]
        bots: bool,
        /// Run the 30-query authoritative-domain search benchmark.
        #[arg(long)]
        search: bool,
        /// Custom path to `bots_sites.json`.
        #[arg(long)]
        bots_file: Option<PathBuf>,
        /// Cap number of sites/queries executed.
        #[arg(long)]
        limit: Option<usize>,
        /// Maximum concurrent benchmark tasks.
        #[arg(long, default_value_t = 6)]
        concurrency: usize,
        /// Emit benchmark results as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Self-update `bs` from the latest verified GitHub Release.
    #[command(alias = "upgrade")]
    Update {
        /// Check whether a newer version is available without installing it.
        #[arg(long)]
        check: bool,
        /// Install a specific release tag (e.g. `v0.1.2`).
        #[arg(long)]
        version: Option<String>,
    },
    /// Start interactive Beast Search shell (`bs>`).
    Shell,
}

/// HTTP methods supported by `bs extract`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ExtractMethod {
    /// HTTP GET.
    Get,
    /// HTTP POST.
    Post,
    /// HTTP PUT.
    Put,
    /// HTTP DELETE.
    Delete,
}

/// MCP tool mode CLI option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum McpModeArg {
    /// Minimal 2-tool mode (`search` and `fetch`).
    Lean,
    /// Full scraper mode (`search`, `fetch`, `extract`, `fetch_batch`).
    Full,
}

/// Supported MCP host clients for `bs install-mcp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum McpClientArg {
    /// Claude Code (`~/.claude.json`).
    Claude,
    /// Claude Desktop (`claude_desktop_config.json`).
    ClaudeDesktop,
    /// Cursor IDE.
    Cursor,
    /// OpenAI Codex CLI.
    Codex,
    /// Google Gemini / Antigravity CLI.
    Gemini,
    /// Visual Studio Code.
    Vscode,
}

impl From<McpClientArg> for McpClient {
    fn from(value: McpClientArg) -> Self {
        match value {
            McpClientArg::Claude => Self::Claude,
            McpClientArg::ClaudeDesktop => Self::ClaudeDesktop,
            McpClientArg::Cursor => Self::Cursor,
            McpClientArg::Codex => Self::Codex,
            McpClientArg::Gemini => Self::Gemini,
            McpClientArg::Vscode => Self::Vscode,
        }
    }
}

/// Dispatches a parsed [`Cli`] command.
pub async fn dispatch(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Search { query, limit, json } => run_search(&query, limit, json).await,
        Commands::SearchBatch {
            queries,
            limit,
            json,
        } => run_search_batch(&queries, limit, json).await,
        Commands::Fetch {
            url,
            format,
            css,
            impersonate,
            no_fallbacks,
            no_challenges,
            timeout,
            raw,
            outline,
            no_links,
            max_chars,
            json,
        } => {
            run_fetch(
                &url,
                &format,
                css,
                &impersonate,
                no_fallbacks,
                no_challenges,
                timeout,
                raw,
                outline,
                no_links,
                max_chars,
                json,
            )
            .await
        }
        Commands::Extract {
            method,
            url,
            out,
            css_selector,
            main_only,
            headers,
            data,
            json,
            cookies,
            impersonate,
            timeout,
        } => {
            run_extract(
                method,
                &url,
                &out,
                css_selector,
                main_only,
                &headers,
                data,
                json,
                cookies,
                &impersonate,
                timeout,
            )
            .await
        }
        Commands::Crawl {
            url,
            depth,
            max_pages,
            concurrency,
            out,
            format,
            crawldir,
            robots,
            allowed_domains,
            css_selector,
            json,
        } => {
            status_line(
                json,
                "crawl",
                &format!("crawling {url} (depth={depth}, max_pages={max_pages})..."),
            );
            run_crawl(
                &url,
                depth,
                max_pages,
                concurrency,
                out,
                format,
                crawldir,
                robots,
                allowed_domains,
                css_selector,
                json,
            )
            .await
        }
        Commands::Map {
            url,
            max_urls,
            no_links,
            json,
        } => run_map(&url, max_urls, no_links, json).await,
        Commands::Mcp {
            http,
            host,
            port,
            auth_token,
            allowed_hosts,
            no_auth,
            mode,
            extended_params,
            no_fallbacks,
            cdp_url,
        } => {
            run_mcp(
                http,
                host,
                port,
                auth_token,
                allowed_hosts,
                no_auth,
                mode,
                extended_params,
                no_fallbacks,
                cdp_url,
            )
            .await
        }
        Commands::InstallMcp {
            client,
            dry_run,
            yes,
            mode,
        } => {
            let exe = std::env::current_exe()?;
            let use_wizard = client.is_none()
                && !yes
                && !dry_run
                && std::io::stdin().is_terminal()
                && std::io::stdout().is_terminal();
            let reports = if use_wizard {
                run_install_mcp_interactive(&exe, mode)?
            } else {
                install_mcp_configs(client.map(Into::into), &exe, mode, dry_run, None, None)?
            };
            for report in reports {
                println!(
                    "[{}] {} -> {}",
                    if report.written {
                        "updated"
                    } else if dry_run {
                        "dry-run"
                    } else {
                        "skipped"
                    },
                    report.client,
                    report.path.display()
                );
            }
            Ok(())
        }
        Commands::Bench {
            bots,
            search,
            bots_file,
            limit,
            concurrency,
            json,
        } => {
            status_line(
                json,
                "bench",
                &format!(
                    "running live benchmarks (bots={}, search={})...",
                    bots || !search,
                    search || !bots
                ),
            );
            run_bench(BenchOptions {
                bots: bots || !search,
                search: search || !bots,
                bots_file,
                limit,
                concurrency: concurrency.max(1),
                json,
            })
            .await
        }
        Commands::Update { check, version } => run_update(check, version).await,
        Commands::Shell => run_repl().await,
    }
}

#![forbid(unsafe_code)]
//! `clap` derive CLI definitions and command dispatch for `bs`.

use std::io::IsTerminal;
use std::path::PathBuf;

use bs_core::error::Result;
use clap::builder::styling::{AnsiColor, Color, RgbColor, Style, Styles};
use clap::{Parser, Subcommand, ValueEnum};

use crate::bench::{BenchOptions, run_bench};
use crate::config::{ConfigMcpMode, run_config, validate_tools};
use crate::install_mcp::{McpClient, install_mcp_configs, install_mcp_configs_for_clients};
use crate::interactive::{run_install_mcp_interactive, run_repl, status_line};
use crate::update::run_update;
use crate::wire::{
    run_crawl, run_extract, run_fetch, run_map, run_mcp, run_search, run_search_batch,
};
use crate::wire_domains::{
    build_auth_fallback, run_audit, run_batch_cli, run_design, run_doomscroll_with_auth, run_git,
    run_intent, run_local, run_maps_with_auth, run_media, run_news_with_options, run_papers,
    run_patents, run_platform_with_auth, run_reddit_with_auth, run_startups, run_youtube,
};
use crate::wire_ext::{run_dataset, run_docs, run_jobs, run_osint, run_pkg, run_research};

fn rusty_clap_styles() -> Styles {
    let rust_primary = Color::Rgb(RgbColor(199, 77, 51));
    let rust_gold = Color::Rgb(RgbColor(199, 150, 77));
    let rust_sage = Color::Rgb(RgbColor(131, 151, 148));
    Styles::styled()
        .header(Style::new().bold().fg_color(Some(rust_gold)))
        .usage(Style::new().bold().fg_color(Some(rust_gold)))
        .literal(Style::new().bold().fg_color(Some(rust_primary)))
        .placeholder(Style::new().fg_color(Some(rust_sage)))
        .valid(Style::new().fg_color(Some(rust_gold)))
        .invalid(
            Style::new()
                .bold()
                .fg_color(Some(Color::Ansi(AnsiColor::Red))),
        )
}

/// Standalone zero-dependency Rust stealth web search, fetch, extract, crawl, and MCP server.
#[derive(Debug, Parser)]
#[command(name = "bs", version, about, styles = rusty_clap_styles())]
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
        #[arg(long, alias = "limit", default_value_t = 200)]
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
        /// Tool exposure profile (`lean` = 2 tools, `full` = all tools, `custom` = `--tools`).
        #[arg(long, value_enum, default_value_t = McpModeArg::Lean)]
        mode: McpModeArg,
        /// Comma-separated list of enabled MCP tools (for `--mode custom`).
        #[arg(long, value_delimiter = ',')]
        tools: Vec<String>,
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
        /// MCP tool mode to register (`lean`, `full`, or `custom`).
        #[arg(long, value_enum)]
        mode: Option<McpModeArg>,
        /// Comma-separated list of enabled MCP tools (implies `--mode custom`).
        #[arg(long, value_delimiter = ',')]
        tools: Vec<String>,
    },
    /// View or update persistent Beast Search configuration (`config.toml`).
    Config {
        /// Optional action alias (`show`, `set`).
        action: Option<String>,
        /// Configuration key for `bs config set <key> <value>` (`mode`, `tools`, `allow_local_roots`).
        key: Option<String>,
        /// Configuration value for `bs config set <key> <value>`.
        value: Option<String>,
        /// MCP tool exposure mode (`lean`, `full`, or `custom`).
        #[arg(long, value_enum)]
        mode: Option<ConfigMcpModeArg>,
        /// Comma-separated list of enabled MCP tools (for `custom` mode).
        #[arg(long, value_delimiter = ',')]
        tools: Option<Vec<String>>,
        /// Allowed local root path(s) (repeatable).
        #[arg(long = "allow-local-root")]
        allow_local_roots: Option<Vec<PathBuf>>,
        /// Print current configuration and file path.
        #[arg(long)]
        show: bool,
        /// Reset configuration to defaults.
        #[arg(long)]
        reset: bool,
    },
    /// Run live bot-detection and/or search quality benchmarks with Peak RSS reporting.
    Bench {
        /// Run the 64-site bot-detection benchmark (`fixtures/bots_sites.json`).
        #[arg(long)]
        bots: bool,
        /// Run the 30-query authoritative-domain search benchmark.
        #[arg(long)]
        search: bool,
        /// Run the live-trial CLI smoke matrix across commands (PASS / WARN / FAIL).
        #[arg(long)]
        smoke: bool,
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
    /// Search tech & global/local news across Google News RSS, HN, Lobsters, Product Hunt, Dev.to, and RSS.
    News {
        /// Topic or keywords.
        query: String,
        /// Filter sources (`hn`, `lobsters`, `producthunt`, `devto`, `hashnode`, `google`).
        #[arg(long = "source", value_delimiter = ',')]
        sources: Vec<String>,
        /// Additional RSS/Atom feed URLs.
        #[arg(long = "feed")]
        feed_urls: Vec<String>,
        /// Optional ISO-2 country code for Google News RSS (e.g. `US`, `IN`, `GB`, `DE`).
        #[arg(long)]
        country: Option<String>,
        /// Optional Google News topic (`world`, `nation`, `business`, `technology`, `entertainment`, `sports`, `science`, `health`).
        #[arg(long)]
        topic: Option<String>,
        /// Auto-detect country for local Google News RSS headlines.
        #[arg(long)]
        local: bool,
        /// Maximum items to return.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search Reddit or extract a Reddit thread and comment tree.
    Reddit {
        /// Search query or Reddit thread URL/permalink (with `--thread`).
        query: String,
        /// Optional subreddit filter (without `r/`).
        #[arg(short = 'r', long)]
        subreddit: Option<String>,
        /// Fetch full thread + nested comment tree instead of searching.
        #[arg(long)]
        thread: bool,
        /// Sort order (`relevance`, `hot`, `new`, `top`, `comments`).
        #[arg(long, default_value = "relevance")]
        sort: String,
        /// Time window (`hour`, `day`, `week`, `month`, `year`, `all`).
        #[arg(long, default_value = "all")]
        time: String,
        /// Maximum posts or comments.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Optional Reddit OAuth bearer token for `oauth.reddit.com`.
        #[arg(long)]
        oauth_token: Option<String>,
        /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
        #[arg(long)]
        cookie_file: Option<PathBuf>,
        /// Optional external Chromium WebSocket/HTTP CDP endpoint.
        #[arg(long)]
        cdp_url: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search YouTube, watch channel RSS, or extract video transcripts.
    Youtube {
        /// Search query, channel ID (with `--rss`), or video URL/ID (with `--transcript`).
        query: String,
        /// Extract video captions/transcript.
        #[arg(long)]
        transcript: bool,
        /// Watch a YouTube channel Atom RSS feed by channel ID.
        #[arg(long)]
        rss: bool,
        /// Preferred transcript language code (e.g. `en`).
        #[arg(long)]
        lang: Option<String>,
        /// Search for timestamped quotes inside the transcript.
        #[arg(long)]
        quote: Option<String>,
        /// Maximum results.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Multi-platform trend radar across Reddit, News, YouTube, GitHub, and X.
    Doomscroll {
        /// Topic or trend keyword.
        topic: String,
        /// Platforms (`reddit`, `news`, `youtube`, `github`, `x`).
        #[arg(long = "platform", value_delimiter = ',')]
        platforms: Vec<String>,
        /// Maximum ranked trend items.
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
        #[arg(long)]
        cookie_file: Option<PathBuf>,
        /// Optional external Chromium WebSocket/HTTP CDP endpoint.
        #[arg(long)]
        cdp_url: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Discover pain points, alternatives, and how-to intent across communities.
    Intent {
        /// Product, technology, or problem domain.
        topic: String,
        /// Intent kind (`alternative`, `pain`, `howto`, `comparison`).
        #[arg(long)]
        kind: Option<String>,
        /// Preferred recency window in days (default: `90`).
        #[arg(long, default_value_t = 90)]
        days: u64,
        /// Maximum results.
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search Openverse Creative Commons images, audio, and SFX.
    Media {
        /// Search keywords.
        query: String,
        /// Media kind (`both`, `image`, `audio`).
        #[arg(long, default_value = "both")]
        kind: String,
        /// Optional CC license filter (`cc0`, `by`, `by-sa`).
        #[arg(long)]
        license: Option<String>,
        /// Optional category (`photograph`, `sound_effect`, `music`).
        #[arg(long)]
        category: Option<String>,
        /// Maximum items.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search academic papers across arXiv, OpenAlex, Semantic Scholar, and Europe PMC.
    Papers {
        /// Research topic, title, or author query.
        query: String,
        /// Sources (`arxiv`, `openalex`, `semanticscholar`, `europepmc`).
        #[arg(long = "source", value_delimiter = ',')]
        sources: Vec<String>,
        /// Maximum results per source.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search zero-key Google Patents by keyword, assignee, or inventor.
    Patents {
        /// Patent search query.
        query: String,
        /// Maximum results.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search startup launch directories (YC, Show HN, Product Hunt).
    Startups {
        /// Startup name, sector, or keyword.
        query: String,
        /// Optional YC batch filter (e.g. `W24`).
        #[arg(long)]
        batch: Option<String>,
        /// Maximum results per directory.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search places via OpenStreetMap Nominatim/Overpass (`--osm` default) or Google Maps.
    Maps {
        /// Place name, address, or amenity keyword.
        query: String,
        /// Use OpenStreetMap Nominatim/Overpass (default).
        #[arg(long, default_value_t = true)]
        osm: bool,
        /// Use Google Maps fallback instead of OSM.
        #[arg(long)]
        google: bool,
        /// Optional raw Overpass QL query.
        #[arg(long)]
        overpass_ql: Option<String>,
        /// Maximum results.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
        #[arg(long)]
        cookie_file: Option<PathBuf>,
        /// Optional external Chromium WebSocket/HTTP CDP endpoint.
        #[arg(long)]
        cdp_url: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search public X / Twitter posts and profiles.
    X {
        /// Search query or public URL.
        query: String,
        /// Maximum results.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
        #[arg(long)]
        cookie_file: Option<PathBuf>,
        /// Optional external Chromium WebSocket/HTTP CDP endpoint.
        #[arg(long)]
        cdp_url: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search public LinkedIn profiles and posts.
    Linkedin {
        /// Search query or public URL.
        query: String,
        /// Maximum results.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
        #[arg(long)]
        cookie_file: Option<PathBuf>,
        /// Optional external Chromium WebSocket/HTTP CDP endpoint.
        #[arg(long)]
        cdp_url: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search public Instagram profiles and posts.
    Insta {
        /// Search query or public URL.
        query: String,
        /// Maximum results.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
        #[arg(long)]
        cookie_file: Option<PathBuf>,
        /// Optional external Chromium WebSocket/HTTP CDP endpoint.
        #[arg(long)]
        cdp_url: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search public TikTok videos and creators.
    Tiktok {
        /// Search query or public URL.
        query: String,
        /// Maximum results.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
        #[arg(long)]
        cookie_file: Option<PathBuf>,
        /// Optional external Chromium WebSocket/HTTP CDP endpoint.
        #[arg(long)]
        cdp_url: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search public Facebook pages and posts.
    Facebook {
        /// Search query or public URL.
        query: String,
        /// Maximum results.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
        #[arg(long)]
        cookie_file: Option<PathBuf>,
        /// Optional external Chromium WebSocket/HTTP CDP endpoint.
        #[arg(long)]
        cdp_url: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Ingest repositories, generate Mermaid diagrams/wikis, or search code ecosystems.
    Git {
        /// Repo slug (`owner/repo`), URL, local path, or action alias (`search`, `ingest`, `diagram`, `wiki`).
        target: String,
        /// Target argument when using an action alias (`bs git search <query>`).
        target_arg: Option<String>,
        /// Ingest repository into LLM-ready digest (default).
        #[arg(long)]
        ingest: bool,
        /// Compress digest by stripping comments/blank lines.
        #[arg(long)]
        compress: bool,
        /// Generate Mermaid module/import architecture diagram.
        #[arg(long)]
        diagram: bool,
        /// Generate module wiki and `llms.txt`.
        #[arg(long)]
        wiki: bool,
        /// Search package registry (`github`, `crates`, `npm`, `pypi`).
        #[arg(long)]
        search: Option<String>,
        /// Search curated `awesome-*` repositories.
        #[arg(long)]
        awesome: bool,
        /// Optional branch or git ref.
        #[arg(long)]
        branch: Option<String>,
        /// Optional subpath filter inside repo.
        #[arg(long)]
        subpath: Option<String>,
        /// Maximum search results.
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Extract a `DESIGN.md` token and style specification from a URL.
    Design {
        /// Target `http://` or `https://` URL.
        url: String,
        /// Optional Chrome DevTools Protocol HTTP endpoint.
        #[arg(long)]
        cdp_url: Option<String>,
        /// Viewport width in pixels.
        #[arg(long, default_value_t = 1920)]
        width: u32,
        /// Viewport height in pixels.
        #[arg(long, default_value_t = 1080)]
        height: u32,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Run unified SEO + GEO + AEO visibility audit on a URL.
    #[command(alias = "seo")]
    Audit {
        /// Target `http://` or `https://` URL.
        url: String,
        /// Print extracted AEO keywords only.
        #[arg(long)]
        keywords: bool,
        /// Maximum additional internal pages for link-graph PageRank.
        #[arg(long, default_value_t = 0)]
        max_graph_pages: usize,
        /// Optional `redb` database path for PageRank persistence.
        #[arg(long)]
        graph_db: Option<PathBuf>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search local files, watch directories, or search AI session logs.
    Local {
        /// Search query (required unless `--watch` or `--sessions` with empty query).
        query: Option<String>,
        /// Search local AI coding session logs (`claude`, `cursor`, `codex`, `antigravity`).
        #[arg(long)]
        sessions: bool,
        /// Allowed local root directory (repeatable; defaults to `config.toml`).
        #[arg(long = "allow-local-root", alias = "root", alias = "path")]
        allow_local_roots: Vec<PathBuf>,
        /// Watch allowed local roots for live filesystem events.
        #[arg(long)]
        watch: bool,
        /// Search mode (`fuzzy`, `bm25`, `hybrid`).
        #[arg(long, default_value = "hybrid")]
        mode: String,
        /// Maximum results.
        #[arg(long, default_value_t = 25)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Execute a heterogeneous multi-step DAG batch (`bs_mcp::batch`).
    Batch {
        /// JSON batch object (`{"steps":[...]}`) or `@file.json` path.
        spec: String,
        /// Enable compact output formatting.
        #[arg(long)]
        compact: bool,
        /// Disable link-preview fallback user agents.
        #[arg(long)]
        no_fallbacks: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search jobs across 10 ATS APIs, 7 free remote feeds, and 100+ regional job boards.
    Jobs(Box<JobsArgs>),
    /// Run zero-LLM multi-angle deep research with RRF diversity, BM25 compression, and `[1]..[N]` citations.
    Research(Box<ResearchArgs>),
    /// Look up live library documentation with `/llms.txt` indexing and ranked code-fence-safe chunks.
    Docs(Box<DocsArgs>),
    /// Search zero-key open datasets across Hugging Face, Zenodo, OpenML, World Bank, OWID, and Data.gov.
    Dataset(Box<DatasetArgs>),
    /// Look up package metadata across 12 registries or scan a manifest with OSV advisories.
    Pkg(Box<PkgArgs>),
    /// Hunter: check username handles across 480+ sites, RDAP, CT subdomains, and tech stack.
    #[command(name = "hunter", visible_alias = "osint")]
    Osint(Box<OsintArgs>),
}

/// Arguments for `bs jobs`.
#[derive(Debug, clap::Args)]
pub struct JobsArgs {
    /// Role or keyword query (optional when `--company` is set).
    pub query: Option<String>,
    /// Target a specific company name or careers URL (Tier 1 ATS lookup).
    #[arg(long)]
    pub company: Option<String>,
    /// Optional country code filter (e.g. `US`, `IN`, `UK`, `DE`).
    #[arg(long)]
    pub country: Option<String>,
    /// Optional region filter (`global`, `india`, `europe`, `apac`, `americas`, `mena`, `africa`).
    #[arg(long)]
    pub region: Option<String>,
    /// Filter to remote positions only.
    #[arg(long)]
    pub remote: bool,
    /// Query Tier 1 direct ATS APIs only.
    #[arg(long)]
    pub ats_only: bool,
    /// Query Tier 2 free remote feeds only.
    #[arg(long)]
    pub feeds_only: bool,
    /// Maximum job listings to return.
    #[arg(long, default_value_t = 15)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs research`.
#[derive(Debug, clap::Args)]
pub struct ResearchArgs {
    /// Research question or topic.
    pub query: String,
    /// Recursive expansion depth (`1..=3`).
    #[arg(long, default_value_t = 1)]
    pub depth: u8,
    /// Token budget for BM25 passage compression.
    #[arg(long, default_value_t = 8_000)]
    pub budget_tokens: usize,
    /// Maximum cited sources retained per domain.
    #[arg(long, default_value_t = 2)]
    pub per_domain: usize,
    /// Disable academic paper fan-out (arXiv, Europe PMC, OpenAlex).
    #[arg(long)]
    pub no_academic: bool,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs docs`.
#[derive(Debug, clap::Args)]
pub struct DocsArgs {
    /// Library name, RFC id, or direct documentation URL.
    pub target: String,
    /// Optional topic query used to rank documentation chunks.
    #[arg(long)]
    pub query: Option<String>,
    /// Optional package or documentation version pin.
    #[arg(long)]
    pub version: Option<String>,
    /// Explicit ecosystem (`docsrs`, `mdn`, `pypi`, `npm`, `go`, `rfc`).
    #[arg(long)]
    pub ecosystem: Option<String>,
    /// Maximum ranked chunks to return.
    #[arg(long, default_value_t = 8)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs dataset`.
#[derive(Debug, clap::Args)]
pub struct DatasetArgs {
    /// Dataset search query.
    pub query: String,
    /// Filter dataset sources (`huggingface`, `zenodo`, `openml`, `worldbank`, `owid`, `datagov`).
    #[arg(long = "source", value_delimiter = ',')]
    pub sources: Vec<String>,
    /// Maximum results per source.
    #[arg(long, default_value_t = 5)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs pkg`.
#[derive(Debug, clap::Args)]
pub struct PkgArgs {
    /// Package name (required unless `--manifest` is passed).
    pub name: Option<String>,
    /// Registry ecosystem (`crates`, `npm`, `pypi`, `go`, `maven`, `nuget`, `rubygems`, `packagist`, `hex`, `pub`, `cocoapods`, `homebrew`).
    #[arg(long, default_value = "crates")]
    pub ecosystem: String,
    /// Path to a dependency manifest or lockfile (`Cargo.toml`, `package.json`, etc.).
    #[arg(long)]
    pub manifest: Option<PathBuf>,
    /// Check OSV security advisories (enabled by default).
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    pub advisories: bool,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs osint`.
#[derive(Debug, clap::Args)]
pub struct OsintArgs {
    /// Username handle, domain name, or URL.
    pub target: String,
    /// Check username handle across 480 declarative site signatures.
    #[arg(long)]
    pub handle: bool,
    /// Run IANA RDAP domain registration lookup.
    #[arg(long)]
    pub rdap: bool,
    /// Enumerate passive certificate transparency subdomains via `crt.sh`.
    #[arg(long)]
    pub subdomains: bool,
    /// Fingerprint technology stack at `target` (no browser).
    #[arg(long)]
    pub tech: bool,
    /// Maximum sites to probe for `--handle`.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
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
    /// Full scraper mode (`search`, `fetch`, `extract`, `fetch_batch`, `map`, `search_batch`).
    Full,
    /// Custom subset of tools configured via `--tools` or `config.toml`.
    Custom,
}

/// Persistent `bs config --mode` CLI option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ConfigMcpModeArg {
    /// Minimal 2-tool mode (`search` and `fetch`).
    Lean,
    /// Full scraper mode (all 6 tools).
    Full,
    /// Custom tool subset.
    Custom,
}

impl From<ConfigMcpModeArg> for ConfigMcpMode {
    fn from(value: ConfigMcpModeArg) -> Self {
        match value {
            ConfigMcpModeArg::Lean => Self::Lean,
            ConfigMcpModeArg::Full => Self::Full,
            ConfigMcpModeArg::Custom => Self::Custom,
        }
    }
}

/// Supported MCP host clients for `bs install-mcp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum McpClientArg {
    /// Claude (`~/.claude.json`).
    Claude,
    /// Claude Code (`~/.claude/settings.json`).
    ClaudeCode,
    /// Claude Desktop (`claude_desktop_config.json`).
    ClaudeDesktop,
    /// Cursor IDE.
    Cursor,
    /// OpenAI Codex CLI.
    Codex,
    /// Google Gemini / Antigravity CLI.
    #[value(alias = "antigravity")]
    Gemini,
    /// Visual Studio Code.
    Vscode,
    /// Windsurf IDE.
    Windsurf,
    /// Cline VS Code extension.
    Cline,
    /// Zed Editor.
    Zed,
    /// OpenCode CLI.
    Opencode,
}

impl From<McpClientArg> for McpClient {
    fn from(value: McpClientArg) -> Self {
        match value {
            McpClientArg::Claude => Self::Claude,
            McpClientArg::ClaudeCode => Self::ClaudeCode,
            McpClientArg::ClaudeDesktop => Self::ClaudeDesktop,
            McpClientArg::Cursor => Self::Cursor,
            McpClientArg::Codex => Self::Codex,
            McpClientArg::Gemini => Self::Gemini,
            McpClientArg::Vscode => Self::Vscode,
            McpClientArg::Windsurf => Self::Windsurf,
            McpClientArg::Cline => Self::Cline,
            McpClientArg::Zed => Self::Zed,
            McpClientArg::Opencode => Self::Opencode,
        }
    }
}

/// Dispatches a parsed [`Cli`] command.
pub async fn dispatch(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Search { query, limit, json } => Box::pin(run_search(&query, limit, json)).await,
        Commands::SearchBatch {
            queries,
            limit,
            json,
        } => Box::pin(run_search_batch(&queries, limit, json)).await,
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
            Box::pin(run_fetch(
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
            ))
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
            Box::pin(run_extract(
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
            ))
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
            Box::pin(run_crawl(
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
            ))
            .await
        }
        Commands::Map {
            url,
            max_urls,
            no_links,
            json,
        } => Box::pin(run_map(&url, max_urls, no_links, json)).await,
        Commands::Mcp {
            http,
            host,
            port,
            auth_token,
            allowed_hosts,
            no_auth,
            mode,
            tools,
            extended_params,
            no_fallbacks,
            cdp_url,
        } => {
            Box::pin(run_mcp(
                http,
                host,
                port,
                auth_token,
                allowed_hosts,
                no_auth,
                mode,
                tools,
                extended_params,
                no_fallbacks,
                cdp_url,
            ))
            .await
        }
        Commands::InstallMcp {
            client,
            dry_run,
            yes,
            mode,
            tools,
        } => {
            let exe = std::env::current_exe()?;
            if !tools.is_empty() {
                validate_tools(&tools)?;
            }
            let use_wizard = client.is_none()
                && !yes
                && !dry_run
                && mode.is_none()
                && tools.is_empty()
                && std::io::stdin().is_terminal()
                && std::io::stdout().is_terminal();
            let reports = if use_wizard {
                run_install_mcp_interactive(&exe, McpModeArg::Lean)?
            } else {
                let effective_mode = match (mode, tools.is_empty()) {
                    (Some(m), _) => m,
                    (None, false) => McpModeArg::Custom,
                    (None, true) => McpModeArg::Lean,
                };
                if let Some(c) = client {
                    install_mcp_configs_for_clients(
                        &[c.into()],
                        &exe,
                        effective_mode,
                        &tools,
                        dry_run,
                        None,
                        None,
                    )?
                } else if !tools.is_empty() {
                    let detected =
                        install_mcp_configs(None, &exe, effective_mode, true, None, None)?;
                    let clients: Vec<McpClient> = detected.into_iter().map(|r| r.client).collect();
                    install_mcp_configs_for_clients(
                        &clients,
                        &exe,
                        effective_mode,
                        &tools,
                        dry_run,
                        None,
                        None,
                    )?
                } else {
                    install_mcp_configs(None, &exe, effective_mode, dry_run, None, None)?
                }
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
        Commands::Config {
            action,
            key,
            value,
            mode,
            tools,
            allow_local_roots,
            show,
            reset,
        } => {
            let mut eff_show = show;
            let mut eff_mode = mode.map(Into::into);
            let mut eff_tools = tools;
            let mut eff_roots = allow_local_roots;
            if let Some(act) = action.as_deref() {
                match act.trim().to_ascii_lowercase().as_str() {
                    "show" | "get" | "list" => eff_show = true,
                    "set" => {
                        let k = key.as_deref().ok_or_else(|| {
                            bs_core::error::BeastError::Config(
                                "usage: bs config set <mode|tools|allow_local_roots> <value>"
                                    .to_string(),
                            )
                        })?;
                        let v = value.as_deref().ok_or_else(|| {
                            bs_core::error::BeastError::Config(format!(
                                "missing value for config key '{k}'"
                            ))
                        })?;
                        match k.trim().to_ascii_lowercase().as_str() {
                            "mode" | "mcp_mode" => {
                                eff_mode = Some(match v.trim().to_ascii_lowercase().as_str() {
                                    "lean" => ConfigMcpMode::Lean,
                                    "full" => ConfigMcpMode::Full,
                                    "custom" => ConfigMcpMode::Custom,
                                    other => {
                                        return Err(bs_core::error::BeastError::Config(format!(
                                            "unknown mcp mode '{other}' (expected lean, full, custom)"
                                        )));
                                    }
                                });
                            }
                            "tools" | "enabled_tools" => {
                                eff_tools = Some(
                                    v.split(',')
                                        .map(|s| s.trim().to_string())
                                        .filter(|s| !s.is_empty())
                                        .collect(),
                                );
                            }
                            "allow_local_roots" | "allow-local-root" | "roots" => {
                                eff_roots = Some(
                                    v.split(',')
                                        .map(|s| PathBuf::from(s.trim()))
                                        .filter(|p| !p.as_os_str().is_empty())
                                        .collect(),
                                );
                            }
                            other => {
                                return Err(bs_core::error::BeastError::Config(format!(
                                    "unknown config key '{other}' (expected mode, tools, allow_local_roots)"
                                )));
                            }
                        }
                    }
                    other => {
                        return Err(bs_core::error::BeastError::Config(format!(
                            "unknown config action '{other}' (expected show or set)"
                        )));
                    }
                }
            }
            run_config(eff_mode, eff_tools, eff_roots, eff_show, reset)
        }
        Commands::Bench {
            bots,
            search,
            smoke,
            bots_file,
            limit,
            concurrency,
            json,
        } => {
            if smoke {
                return crate::bench::run_smoke(limit, json).await;
            }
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
        Commands::Shell => Box::pin(run_repl()).await,
        Commands::News {
            query,
            sources,
            feed_urls,
            country,
            topic,
            local,
            limit,
            json,
        } => {
            Box::pin(run_news_with_options(
                query, sources, feed_urls, country, topic, local, limit, json,
            ))
            .await
        }
        Commands::Reddit {
            query,
            subreddit,
            thread,
            sort,
            time,
            limit,
            oauth_token,
            cookie_file,
            cdp_url,
            json,
        } => {
            let auth = build_auth_fallback(cookie_file.as_deref(), cdp_url)?;
            Box::pin(run_reddit_with_auth(
                query,
                subreddit,
                thread,
                sort,
                time,
                limit,
                oauth_token,
                auth,
                json,
            ))
            .await
        }
        Commands::Youtube {
            query,
            transcript,
            rss,
            lang,
            quote,
            limit,
            json,
        } => {
            Box::pin(run_youtube(
                query, transcript, rss, lang, quote, limit, json,
            ))
            .await
        }
        Commands::Doomscroll {
            topic,
            platforms,
            limit,
            cookie_file,
            cdp_url,
            json,
        } => {
            let auth = build_auth_fallback(cookie_file.as_deref(), cdp_url)?;
            Box::pin(run_doomscroll_with_auth(
                topic, platforms, limit, auth, json,
            ))
            .await
        }
        Commands::Intent {
            topic,
            kind,
            days,
            limit,
            json,
        } => Box::pin(run_intent(topic, kind, Some(days), limit, json)).await,
        Commands::Media {
            query,
            kind,
            license,
            category,
            limit,
            json,
        } => Box::pin(run_media(query, kind, license, category, limit, json)).await,
        Commands::Papers {
            query,
            sources,
            limit,
            json,
        } => Box::pin(run_papers(query, sources, limit, json)).await,
        Commands::Patents { query, limit, json } => Box::pin(run_patents(query, limit, json)).await,
        Commands::Startups {
            query,
            batch,
            limit,
            json,
        } => Box::pin(run_startups(query, batch, limit, json)).await,
        Commands::Maps {
            query,
            osm,
            google,
            overpass_ql,
            limit,
            cookie_file,
            cdp_url,
            json,
        } => {
            let auth = build_auth_fallback(cookie_file.as_deref(), cdp_url)?;
            Box::pin(run_maps_with_auth(
                query,
                osm,
                google,
                overpass_ql,
                limit,
                auth,
                json,
            ))
            .await
        }
        Commands::X {
            query,
            limit,
            cookie_file,
            cdp_url,
            json,
        } => {
            let auth = build_auth_fallback(cookie_file.as_deref(), cdp_url)?;
            Box::pin(run_platform_with_auth(
                bs_social::PlatformKind::X,
                query,
                limit,
                auth,
                json,
            ))
            .await
        }
        Commands::Linkedin {
            query,
            limit,
            cookie_file,
            cdp_url,
            json,
        } => {
            let auth = build_auth_fallback(cookie_file.as_deref(), cdp_url)?;
            Box::pin(run_platform_with_auth(
                bs_social::PlatformKind::LinkedIn,
                query,
                limit,
                auth,
                json,
            ))
            .await
        }
        Commands::Insta {
            query,
            limit,
            cookie_file,
            cdp_url,
            json,
        } => {
            let auth = build_auth_fallback(cookie_file.as_deref(), cdp_url)?;
            Box::pin(run_platform_with_auth(
                bs_social::PlatformKind::Instagram,
                query,
                limit,
                auth,
                json,
            ))
            .await
        }
        Commands::Tiktok {
            query,
            limit,
            cookie_file,
            cdp_url,
            json,
        } => {
            let auth = build_auth_fallback(cookie_file.as_deref(), cdp_url)?;
            Box::pin(run_platform_with_auth(
                bs_social::PlatformKind::TikTok,
                query,
                limit,
                auth,
                json,
            ))
            .await
        }
        Commands::Facebook {
            query,
            limit,
            cookie_file,
            cdp_url,
            json,
        } => {
            let auth = build_auth_fallback(cookie_file.as_deref(), cdp_url)?;
            Box::pin(run_platform_with_auth(
                bs_social::PlatformKind::Facebook,
                query,
                limit,
                auth,
                json,
            ))
            .await
        }
        Commands::Git {
            target,
            target_arg,
            ingest,
            compress,
            diagram,
            wiki,
            search,
            awesome,
            branch,
            subpath,
            limit,
            json,
        } => {
            let (eff_target, eff_ingest, eff_diagram, eff_wiki, eff_search) =
                if let Some(arg) = target_arg {
                    match target.trim().to_ascii_lowercase().as_str() {
                        "search" => (arg, ingest, diagram, wiki, search.or(Some("github".into()))),
                        "ingest" => (arg, true, diagram, wiki, search),
                        "diagram" => (arg, ingest, true, wiki, search),
                        "wiki" => (arg, ingest, diagram, true, search),
                        _ => (target, ingest, diagram, wiki, search),
                    }
                } else {
                    (target, ingest, diagram, wiki, search)
                };
            Box::pin(run_git(
                eff_target,
                eff_ingest,
                compress,
                eff_diagram,
                eff_wiki,
                eff_search,
                awesome,
                branch,
                subpath,
                limit,
                json,
            ))
            .await
        }
        Commands::Design {
            url,
            cdp_url,
            width,
            height,
            json,
        } => Box::pin(run_design(url, cdp_url, width, height, json)).await,
        Commands::Audit {
            url,
            keywords,
            max_graph_pages,
            graph_db,
            json,
        } => Box::pin(run_audit(url, keywords, max_graph_pages, graph_db, json)).await,
        Commands::Local {
            query,
            sessions,
            allow_local_roots,
            watch,
            mode,
            limit,
            json,
        } => {
            Box::pin(run_local(
                query,
                sessions,
                allow_local_roots,
                watch,
                mode,
                limit,
                json,
            ))
            .await
        }
        Commands::Batch {
            spec,
            compact,
            no_fallbacks,
            json,
        } => Box::pin(run_batch_cli(spec, compact, no_fallbacks, json)).await,
        Commands::Jobs(args) => {
            Box::pin(run_jobs(
                args.query,
                args.company,
                args.country,
                args.region,
                args.remote,
                args.ats_only,
                args.feeds_only,
                args.limit,
                args.json,
            ))
            .await
        }
        Commands::Research(args) => {
            Box::pin(run_research(
                args.query,
                args.depth,
                args.budget_tokens,
                args.per_domain,
                args.no_academic,
                args.json,
            ))
            .await
        }
        Commands::Docs(args) => {
            Box::pin(run_docs(
                args.target,
                args.query,
                args.version,
                args.ecosystem,
                args.limit,
                args.json,
            ))
            .await
        }
        Commands::Dataset(args) => {
            Box::pin(run_dataset(args.query, args.sources, args.limit, args.json)).await
        }
        Commands::Pkg(args) => {
            Box::pin(run_pkg(
                args.name,
                args.ecosystem,
                args.manifest,
                args.advisories,
                args.json,
            ))
            .await
        }
        Commands::Osint(args) => {
            Box::pin(run_osint(
                args.target,
                args.handle,
                args.rdap,
                args.subdomains,
                args.tech,
                args.limit,
                args.json,
            ))
            .await
        }
    }
}

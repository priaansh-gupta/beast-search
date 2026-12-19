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
use crate::wire_v019::{run_apis, run_books, run_colors, run_fonts, run_free, run_ui};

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
    Extract(Box<ExtractArgs>),
    /// Crawl a site with bounded memory, AutoThrottle, and optional `redb` checkpointing.
    Crawl(Box<CrawlArgs>),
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
    Mcp(Box<McpArgs>),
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
    Config(Box<ConfigArgs>),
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
    News(Box<NewsArgs>),
    /// Search Reddit or extract a Reddit thread and comment tree.
    Reddit(Box<RedditArgs>),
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
    /// Search Creative Commons and open-source media across Openverse, Wikimedia Commons, Internet Archive, and Iconify.
    Media(Box<MediaArgs>),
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
    Maps(Box<MapsArgs>),
    /// Search public X / Twitter posts and profiles.
    X {
        /// Search query, `@handle`, or public URL.
        query: String,
        /// Trim redundant URL/mode fields from output to reduce token usage.
        #[arg(long)]
        text_only: bool,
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
    Git(Box<GitArgs>),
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
        /// Run CRO & behavioral psychology audit (or pass `checklist` as target).
        #[arg(long)]
        cro: bool,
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
    /// Hunter: check username handles across 480+ sites, RDAP, CT subdomains, tech stack, and Threat-Intel IOC feed.
    #[command(name = "hunter", visible_alias = "osint")]
    Osint(Box<OsintArgs>),
    /// Search legal open-access books (Open Library, Internet Archive, DOAB, OpenStax, Gutendex, Google Books).
    Books(Box<BooksArgs>),
    /// Search 150+ open-source UI libraries, 50 theme presets, and 23 CRO frameworks.
    Ui(Box<UiArgs>),
    /// Search 110+ open-source fonts and typography pairings.
    Fonts(Box<FontsArgs>),
    /// Color math: convert, WCAG contrast, Delta-E diff, harmony, mix, OKLCH shades, and palettes.
    Colors(Box<ColorsArgs>),
    /// Search 125+ curated free and public APIs.
    Apis(Box<ApisArgs>),
    /// Search 80+ curated free tiers and credit programs.
    Free(Box<FreeArgs>),
}

/// Arguments for `bs jobs`.
#[derive(Debug, clap::Args)]
pub struct ExtractArgs {
    /// HTTP method (`get`, `post`, `put`, `delete`).
    #[arg(value_enum)]
    pub method: ExtractMethod,
    /// Target `http://` or `https://` URL.
    pub url: String,
    /// Output file path (extension `.md`/`.txt`/`.html`/`.json` sets format).
    pub out: PathBuf,
    /// Optional CSS selector filter.
    #[arg(short = 's', long = "css-selector")]
    pub css_selector: Option<String>,
    /// Keep only dominant main/article content.
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    pub main_only: bool,
    /// Additional request header in `"Key: Value"` format (repeatable).
    #[arg(short = 'H', long = "header")]
    pub headers: Vec<String>,
    /// Request body data string for `post` / `put`.
    #[arg(short = 'd', long)]
    pub data: Option<String>,
    /// JSON request body string for `post` / `put`.
    #[arg(short = 'j', long)]
    pub json: Option<String>,
    /// Cookies string in `"name1=val1; name2=val2"` format.
    #[arg(long)]
    pub cookies: Option<String>,
    /// Browser TLS impersonation profile.
    #[arg(long, default_value = "safari")]
    pub impersonate: String,
    /// Timeout in seconds.
    #[arg(long, default_value_t = 30)]
    pub timeout: u64,
}

/// Arguments for `bs crawl`.
#[derive(Debug, clap::Args)]
pub struct CrawlArgs {
    /// Seed URL to start crawling from.
    pub url: String,
    /// Maximum link depth.
    #[arg(long, default_value_t = 2)]
    pub depth: usize,
    /// Maximum total pages to fetch.
    #[arg(long, default_value_t = 500)]
    pub max_pages: usize,
    /// Concurrent crawl workers.
    #[arg(long, default_value_t = 4)]
    pub concurrency: usize,
    /// Output file path (`.jsonl`, `.csv`, or `.md`).
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Explicit output format (`jsonl`, `csv`, `md`).
    #[arg(long)]
    pub format: Option<String>,
    /// Checkpoint directory for `redb` pause/resume state.
    #[arg(long)]
    pub crawldir: Option<PathBuf>,
    /// Obey `robots.txt` directives.
    #[arg(long)]
    pub robots: bool,
    /// Restrict crawl to allowed domain(s) (repeatable).
    #[arg(long = "allowed-domain")]
    pub allowed_domains: Vec<String>,
    /// Optional CSS selector scoping page extraction.
    #[arg(short = 's', long = "css-selector")]
    pub css_selector: Option<String>,
    /// Emit crawl stats as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs mcp`.
#[derive(Debug, clap::Args)]
pub struct McpArgs {
    /// Serve over Streamable HTTP (`/mcp`) instead of `stdio`.
    #[arg(long)]
    pub http: bool,
    /// Bind host for `--http`.
    #[arg(long, default_value = "127.0.0.1")]
    pub host: String,
    /// Bind port for `--http`.
    #[arg(long, default_value_t = 8080)]
    pub port: u16,
    /// Shared Bearer token for `--http` (or set `BEAST_MCP_AUTH_TOKEN`).
    #[arg(long, env = "BEAST_MCP_AUTH_TOKEN")]
    pub auth_token: Option<String>,
    /// Allowed `Host` header values for DNS-rebinding protection (repeatable).
    #[arg(long = "allowed-host")]
    pub allowed_hosts: Vec<String>,
    /// Allow unauthenticated `--http` on non-loopback interfaces.
    #[arg(long)]
    pub no_auth: bool,
    /// Tool exposure profile (`lean` = 2 tools, `full` = all tools, `custom` = `--tools`).
    #[arg(long, value_enum, default_value_t = McpModeArg::Lean)]
    pub mode: McpModeArg,
    /// Comma-separated list of enabled MCP tools (for `--mode custom`).
    #[arg(long, value_delimiter = ',')]
    pub tools: Vec<String>,
    /// Expose `format` and `css_selector` on `fetch` in lean mode.
    #[arg(long)]
    pub extended_params: bool,
    /// Disable link-preview fallback user agents when blocked.
    #[arg(long)]
    pub no_fallbacks: bool,
    /// Optional external Chromium WebSocket CDP endpoint (`ws://...`).
    #[arg(long)]
    pub cdp_url: Option<String>,
}

/// Arguments for `bs config`.
#[derive(Debug, clap::Args)]
pub struct ConfigArgs {
    /// Optional action alias (`show`, `set`).
    pub action: Option<String>,
    /// Configuration key for `bs config set <key> <value>` (`mode`, `tools`, `allow_local_roots`).
    pub key: Option<String>,
    /// Configuration value for `bs config set <key> <value>`.
    pub value: Option<String>,
    /// MCP tool exposure mode (`lean`, `full`, or `custom`).
    #[arg(long, value_enum)]
    pub mode: Option<ConfigMcpModeArg>,
    /// Comma-separated list of enabled MCP tools (for `custom` mode).
    #[arg(long, value_delimiter = ',')]
    pub tools: Option<Vec<String>>,
    /// Allowed local root path(s) (repeatable).
    #[arg(long = "allow-local-root")]
    pub allow_local_roots: Option<Vec<PathBuf>>,
    /// Print current configuration and file path.
    #[arg(long)]
    pub show: bool,
    /// Reset configuration to defaults.
    #[arg(long)]
    pub reset: bool,
}

/// Arguments for `bs news`.
#[derive(Debug, clap::Args)]
pub struct NewsArgs {
    /// Topic or keywords.
    pub query: String,
    /// Filter sources (`hn`, `lobsters`, `producthunt`, `devto`, `hashnode`, `google`, `forexfactory`).
    #[arg(long = "source", value_delimiter = ',')]
    pub sources: Vec<String>,
    /// Additional RSS/Atom feed URLs.
    #[arg(long = "feed")]
    pub feed_urls: Vec<String>,
    /// Optional ISO-2 country code for Google News RSS (e.g. `US`, `IN`, `GB`, `DE`).
    #[arg(long)]
    pub country: Option<String>,
    /// Optional Google News topic (`world`, `nation`, `business`, `technology`, `entertainment`, `sports`, `science`, `health`, `finance`).
    #[arg(long)]
    pub topic: Option<String>,
    /// Optional currency filter for Forex Factory economic calendar (e.g. `USD`, `EUR`).
    #[arg(long)]
    pub currency: Option<String>,
    /// Optional impact filter for Forex Factory economic calendar (`High`, `Medium`, `Low`, `Holiday`).
    #[arg(long)]
    pub impact: Option<String>,
    /// Auto-detect country for local Google News RSS headlines.
    #[arg(long)]
    pub local: bool,
    /// Maximum items to return.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs reddit`.
#[derive(Debug, clap::Args)]
pub struct RedditArgs {
    /// Search query or Reddit thread URL/permalink (with `--thread`).
    pub query: String,
    /// Optional subreddit filter (without `r/`).
    #[arg(short = 'r', long)]
    pub subreddit: Option<String>,
    /// Fetch full thread + nested comment tree instead of searching.
    #[arg(long)]
    pub thread: bool,
    /// Fetch a single Reddit post and top comments (auto-resolves keyword to top thread).
    #[arg(long)]
    pub post: bool,
    /// Fetch recent submissions by a Reddit username (via Arctic Shift).
    #[arg(long)]
    pub user_posts: bool,
    /// Fetch recent comments by a Reddit username (via Arctic Shift).
    #[arg(long)]
    pub user_comments: bool,
    /// Trim redundant URL/mode fields from output to reduce token usage.
    #[arg(long)]
    pub text_only: bool,
    /// Sort order (`relevance`, `hot`, `new`, `top`, `comments`).
    #[arg(long, default_value = "relevance")]
    pub sort: String,
    /// Time window (`hour`, `day`, `week`, `month`, `year`, `all`).
    #[arg(long, default_value = "all")]
    pub time: String,
    /// Maximum posts or comments.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Optional Reddit OAuth bearer token for `oauth.reddit.com`.
    #[arg(long)]
    pub oauth_token: Option<String>,
    /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
    #[arg(long)]
    pub cookie_file: Option<PathBuf>,
    /// Optional external Chromium WebSocket/HTTP CDP endpoint.
    #[arg(long)]
    pub cdp_url: Option<String>,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs media`.
#[derive(Debug, clap::Args)]
pub struct MediaArgs {
    /// Search keywords.
    pub query: String,
    /// Media kind (`all`, `both`, `image`, `audio`, `video`, `icon`).
    #[arg(long, default_value = "all")]
    pub kind: String,
    /// Filter sources (`openverse`, `wikimedia`, `archive`, `iconify`).
    #[arg(long = "source", value_delimiter = ',')]
    pub sources: Vec<String>,
    /// Optional CC license filter (`cc0`, `by`, `by-sa`).
    #[arg(long)]
    pub license: Option<String>,
    /// Optional category (`photograph`, `sound_effect`, `music`).
    #[arg(long)]
    pub category: Option<String>,
    /// Maximum items.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs maps`.
#[derive(Debug, clap::Args)]
pub struct MapsArgs {
    /// Place name, address, or amenity keyword.
    pub query: String,
    /// Use OpenStreetMap Nominatim/Overpass (default).
    #[arg(long, default_value_t = true)]
    pub osm: bool,
    /// Use Google Maps fallback instead of OSM.
    #[arg(long)]
    pub google: bool,
    /// Optional raw Overpass QL query.
    #[arg(long)]
    pub overpass_ql: Option<String>,
    /// Maximum results.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Optional cookie file path (Netscape `cookies.txt`, JSON, or `name=value; ...`).
    #[arg(long)]
    pub cookie_file: Option<PathBuf>,
    /// Optional external Chromium WebSocket/HTTP CDP endpoint.
    #[arg(long)]
    pub cdp_url: Option<String>,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs git`.
#[derive(Debug, clap::Args)]
pub struct GitArgs {
    /// Repo slug (`owner/repo`), URL, local path, or action alias (`search`, `ingest`, `diagram`, `wiki`).
    pub target: String,
    /// Target argument when using an action alias (`bs git search <query>`).
    pub target_arg: Option<String>,
    /// Ingest repository into LLM-ready digest (default).
    #[arg(long)]
    pub ingest: bool,
    /// Compress digest by stripping comments/blank lines.
    #[arg(long)]
    pub compress: bool,
    /// Generate Mermaid module/import architecture diagram.
    #[arg(long)]
    pub diagram: bool,
    /// Generate module wiki and `llms.txt`.
    #[arg(long)]
    pub wiki: bool,
    /// Search package registry (`github`, `crates`, `npm`, `pypi`).
    #[arg(long)]
    pub search: Option<String>,
    /// Search curated `awesome-*` repositories.
    #[arg(long)]
    pub awesome: bool,
    /// Optional branch or git ref.
    #[arg(long)]
    pub branch: Option<String>,
    /// Optional subpath filter inside repo.
    #[arg(long)]
    pub subpath: Option<String>,
    /// Maximum search results.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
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
    /// Query the zero-key TweetFeed Threat-Intel IOC feed.
    #[arg(long)]
    pub ioc: bool,
    /// Time window for `--ioc` (`today`, `week`, `month`, `year`).
    #[arg(long)]
    pub ioc_window: Option<String>,
    /// Optional IOC type filter (`url`, `domain`, `ip`, `sha256`, `md5`).
    #[arg(long)]
    pub ioc_type: Option<String>,
    /// Check a URL or domain against the IOC feed.
    #[arg(long)]
    pub check_url: Option<String>,
    /// Check an IP address against the IOC feed.
    #[arg(long)]
    pub check_ip: Option<String>,
    /// Check a file hash (MD5/SHA-1/SHA-256/SHA-512) against the IOC feed.
    #[arg(long)]
    pub check_hash: Option<String>,
    /// Maximum sites to probe for `--handle` or rows for `--ioc`.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs books`.
#[derive(Debug, clap::Args)]
pub struct BooksArgs {
    /// Book title, author, topic, or ISBN query.
    pub query: String,
    /// Filter sources (`openlibrary`, `archive`, `doab`, `openstax`, `gutendex`, `google`).
    #[arg(long = "source", value_delimiter = ',')]
    pub sources: Vec<String>,
    /// Include non-open-access records when supported.
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    pub open_access_only: bool,
    /// Maximum results.
    #[arg(long, default_value_t = 20)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs ui`.
#[derive(Debug, clap::Args)]
pub struct UiArgs {
    /// Search query (library, component, pattern, or style).
    pub query: Option<String>,
    /// Framework filter (`react`, `vue`, `svelte`, `css`, etc.).
    #[arg(long)]
    pub framework: Option<String>,
    /// Category filter.
    #[arg(long)]
    pub category: Option<String>,
    /// Style tag filter.
    #[arg(long)]
    pub style: Option<String>,
    /// Look up a named theme preset (or `list` to list all 50 presets).
    #[arg(long)]
    pub theme: Option<String>,
    /// Print CRO & behavioral psychology prompt pack.
    #[arg(long)]
    pub cro: bool,
    /// Maximum entries.
    #[arg(long, default_value_t = 25)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs fonts`.
#[derive(Debug, clap::Args)]
pub struct FontsArgs {
    /// Font name, designer, or style query.
    pub query: Option<String>,
    /// Category filter (`sans-serif`, `serif`, `display`, `mono`, `handwriting`).
    #[arg(long)]
    pub category: Option<String>,
    /// Source filter (`google-fonts`, `fontshare`, `bunny-fonts`, `open-foundry`).
    #[arg(long)]
    pub source: Option<String>,
    /// Suggest typography pairings for a style or font name.
    #[arg(long)]
    pub pairing: Option<String>,
    /// Maximum results.
    #[arg(long, default_value_t = 25)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs colors`.
#[derive(Debug, clap::Args)]
pub struct ColorsArgs {
    /// Action (`convert`, `contrast`, `diff`, `harmony`, `mix`, `lightness`, `palette`).
    pub action: String,
    /// First color or palette id/filter.
    pub a: Option<String>,
    /// Second color (for `contrast`, `diff`, `mix`).
    pub b: Option<String>,
    /// Harmony scheme (`complementary`, `analogous`, `triadic`, `split-complementary`, `tetradic`, `monochromatic`).
    #[arg(long)]
    pub scheme: Option<String>,
    /// Mix ratio `0.0..=1.0` (for `mix`).
    #[arg(long)]
    pub ratio: Option<f64>,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs apis`.
#[derive(Debug, clap::Args)]
pub struct ApisArgs {
    /// Free-text search query.
    pub query: Option<String>,
    /// Category filter.
    #[arg(long)]
    pub category: Option<String>,
    /// Filter to zero-auth APIs (`auth == "none"`).
    #[arg(long)]
    pub no_auth: bool,
    /// Filter to HTTPS-only APIs.
    #[arg(long)]
    pub https: bool,
    /// Filter by CORS support (`yes`, `no`, `unknown`).
    #[arg(long)]
    pub cors: Option<String>,
    /// Maximum results.
    #[arg(long, default_value_t = 25)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs free`.
#[derive(Debug, clap::Args)]
pub struct FreeArgs {
    /// Free-text search query.
    pub query: Option<String>,
    /// Category filter (`dev`, `students`, `startups`, `opensource`, `designers`).
    #[arg(long)]
    pub category: Option<String>,
    /// Optional subcategory filter.
    #[arg(long)]
    pub subcategory: Option<String>,
    /// Maximum results.
    #[arg(long, default_value_t = 25)]
    pub limit: usize,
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
        Commands::Extract(args) => {
            Box::pin(run_extract(
                args.method,
                &args.url,
                &args.out,
                args.css_selector,
                args.main_only,
                &args.headers,
                args.data,
                args.json,
                args.cookies,
                &args.impersonate,
                args.timeout,
            ))
            .await
        }
        Commands::Crawl(args) => {
            status_line(
                args.json,
                "crawl",
                &format!(
                    "crawling {} (depth={}, max_pages={})...",
                    args.url, args.depth, args.max_pages
                ),
            );
            Box::pin(run_crawl(
                &args.url,
                args.depth,
                args.max_pages,
                args.concurrency,
                args.out,
                args.format,
                args.crawldir,
                args.robots,
                args.allowed_domains,
                args.css_selector,
                args.json,
            ))
            .await
        }
        Commands::Map {
            url,
            max_urls,
            no_links,
            json,
        } => Box::pin(run_map(&url, max_urls, no_links, json)).await,
        Commands::Mcp(args) => {
            Box::pin(run_mcp(
                args.http,
                args.host,
                args.port,
                args.auth_token,
                args.allowed_hosts,
                args.no_auth,
                args.mode,
                args.tools,
                args.extended_params,
                args.no_fallbacks,
                args.cdp_url,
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
        Commands::Config(args) => {
            let ConfigArgs {
                action,
                key,
                value,
                mode,
                tools,
                allow_local_roots,
                show,
                reset,
            } = *args;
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
        Commands::News(args) => {
            Box::pin(run_news_with_options(
                args.query,
                args.sources,
                args.feed_urls,
                args.country,
                args.topic,
                args.currency,
                args.impact,
                args.local,
                args.limit,
                args.json,
            ))
            .await
        }
        Commands::Reddit(args) => {
            let auth = build_auth_fallback(args.cookie_file.as_deref(), args.cdp_url)?;
            Box::pin(run_reddit_with_auth(
                args.query,
                args.subreddit,
                args.thread,
                args.post,
                args.user_posts,
                args.user_comments,
                args.text_only,
                args.sort,
                args.time,
                args.limit,
                args.oauth_token,
                auth,
                args.json,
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
        Commands::Media(args) => {
            Box::pin(run_media(
                args.query,
                args.kind,
                args.sources,
                args.license,
                args.category,
                args.limit,
                args.json,
            ))
            .await
        }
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
        Commands::Maps(args) => {
            let auth = build_auth_fallback(args.cookie_file.as_deref(), args.cdp_url)?;
            Box::pin(run_maps_with_auth(
                args.query,
                args.osm,
                args.google,
                args.overpass_ql,
                args.limit,
                auth,
                args.json,
            ))
            .await
        }
        Commands::X {
            query,
            text_only,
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
                text_only,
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
                false,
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
                false,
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
                false,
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
                false,
                auth,
                json,
            ))
            .await
        }
        Commands::Git(args) => {
            let GitArgs {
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
            } = *args;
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
            cro,
            max_graph_pages,
            graph_db,
            json,
        } => {
            Box::pin(run_audit(
                url,
                keywords,
                cro,
                max_graph_pages,
                graph_db,
                json,
            ))
            .await
        }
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
                args.ioc,
                args.ioc_window,
                args.ioc_type,
                args.check_url,
                args.check_ip,
                args.check_hash,
                args.limit,
                args.json,
            ))
            .await
        }
        Commands::Books(args) => {
            Box::pin(run_books(
                args.query,
                args.sources,
                args.limit,
                args.open_access_only,
                args.json,
            ))
            .await
        }
        Commands::Ui(args) => run_ui(
            args.query,
            args.framework,
            args.category,
            args.style,
            args.theme,
            args.cro,
            args.limit,
            args.json,
        ),
        Commands::Fonts(args) => run_fonts(
            args.query,
            args.category,
            args.source,
            args.pairing,
            args.limit,
            args.json,
        ),
        Commands::Colors(args) => run_colors(
            args.action,
            args.a,
            args.b,
            args.scheme,
            args.ratio,
            args.json,
        ),
        Commands::Apis(args) => run_apis(
            args.query,
            args.category,
            args.no_auth,
            args.https,
            args.cors,
            args.limit,
            args.json,
        ),
        Commands::Free(args) => run_free(
            args.query,
            args.category,
            args.subcategory,
            args.limit,
            args.json,
        ),
    }
}

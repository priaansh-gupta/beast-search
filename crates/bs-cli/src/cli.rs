#![forbid(unsafe_code)]
//! `clap` derive CLI definitions and command dispatch for `bs`.

use std::io::IsTerminal;
use std::path::PathBuf;

use bs_core::compact::CompactOptions;
use bs_core::error::{BeastError, Result};
use clap::builder::styling::{AnsiColor, Color, RgbColor, Style, Styles};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};

use crate::academia_cli::{
    run_academia_exchanges, run_academia_scholarships, run_academia_tests, run_academia_uni,
    run_academia_visa,
};
use crate::bench::{BenchOptions, run_bench};
use crate::config::{
    ConfigMcpMode, config_get, config_list, config_reset, config_set_verified, run_config,
};
use crate::input_heal::{error_envelope_from_beast_error, format_envelope_human, suggest_closest};
use crate::install_mcp::{
    McpClient, install_mcp_configs, install_mcp_configs_for_clients, resolve_native_binary_path,
};
use crate::interactive::{
    run_install_mcp_interactive, run_repl, run_uninstall_interactive, status_line,
};
use crate::sources_cli::{
    run_sources_add, run_sources_catalog, run_sources_custom_list, run_sources_export_opml,
    run_sources_import, run_sources_import_json, run_sources_import_openapi,
    run_sources_import_opml, run_sources_init, run_sources_list, run_sources_remove,
    run_sources_sync, run_sources_test, run_sources_validate, run_sources_verify,
    unknown_sources_subcommand_envelope,
};
use crate::uninstall::{
    InstalledState, binary_uninstall_instructions, inspect_installed_beast_clients,
    uninstall_mcp_configs_for_clients,
};
use crate::update::run_update;
use crate::wire::{
    CLI_COMPACT, run_crawl, run_extract, run_fetch, run_map, run_mcp, run_search, run_search_batch,
    run_search_with_engines, run_status,
};
use crate::wire_domains::{
    build_auth_fallback, run_audit, run_batch_cli, run_design, run_doomscroll_with_auth, run_git,
    run_intent, run_local, run_maps_with_auth, run_media, run_news_with_recency,
    run_papers_with_opts, run_patents, run_platform_with_auth, run_reddit_with_auth,
    run_startups_with_opts, run_youtube,
};
use crate::wire_e3::{
    run_communities, run_deals, run_investors, run_music, run_shop, run_sponsors, run_visas,
};
use crate::wire_ext::{
    run_dataset, run_docs, run_jobs, run_osint, run_pkg, run_research, run_skill_search,
};
use crate::wire_v019::{run_apis, run_books, run_colors, run_fonts, run_free, run_ui};
use crate::wire_v21::{
    run_legal, run_markets, run_prospects, run_safety, run_watch_page, run_watch_price,
    run_watch_status,
};

#[optimize(size)]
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
#[command(
    name = "bs",
    version,
    disable_version_flag = true,
    about,
    styles = rusty_clap_styles()
)]
pub struct Cli {
    /// Print version information.
    #[arg(short = 'v', short_alias = 'V', long = "version", action = clap::ArgAction::Version)]
    pub version: Option<bool>,
    /// Strip Markdown formatting/redundant fields to save tokens on text output.
    #[arg(long, global = true)]
    pub text_only: bool,
    /// Maximum characters retained in text output (UTF-8 and fence-safe).
    #[arg(long, global = true)]
    pub max_chars: Option<usize>,
    /// Approximate token budget (`~4 chars/token`) for text output compaction.
    #[arg(long, global = true)]
    pub budget_tokens: Option<usize>,
    /// Suppress non-essential stderr notices and `[resolved]` banners.
    #[arg(long, global = true)]
    pub quiet: bool,
    /// Disable ANSI color output (also honors `NO_COLOR`).
    #[arg(long, global = true)]
    pub no_color: bool,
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
        /// Maximum number of results (0..=20; 0 returns empty immediately).
        #[arg(long, default_value_t = 8)]
        limit: usize,
        /// Optional comma-separated engine allowlist (e.g. `marginalia,stackexchange,wikidata,openlibrary`).
        #[arg(long)]
        engines: Option<String>,
        /// Wrap output in untrusted-content delimiter fences.
        #[arg(long)]
        wrap_untrusted: bool,
        /// Emit structured JSON instead of plain-text search output.
        #[arg(long)]
        json: bool,
    },
    /// Run up to 5 meta-search queries sequentially with per-query deduplicated results.
    SearchBatch {
        /// Search queries (1..=5).
        #[arg(required = true, num_args = 1..=5)]
        queries: Vec<String>,
        /// Maximum number of results per query (0..=20; 0 returns empty immediately).
        #[arg(long, default_value_t = 8)]
        limit: usize,
        /// Emit structured JSON instead of plain-text output.
        #[arg(long)]
        json: bool,
    },
    /// Fetch a web page with stealth TLS impersonation and offline challenge solving.
    Fetch(Box<FetchArgs>),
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
    /// Install the Beast Search plugin & MCP server into local IDEs/clients.
    #[command(name = "install", visible_alias = "install-mcp")]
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
        /// Deprecated legacy flag (hidden; ignored — `bs v0.5.0` registers unified `bs_run`).
        #[arg(long, value_enum, hide = true)]
        mode: Option<McpModeArg>,
        /// Deprecated legacy flag (hidden; ignored — `bs v0.5.0` registers unified `bs_run`).
        #[arg(long, value_delimiter = ',', hide = true)]
        tools: Vec<String>,
    },
    /// Surgically uninstall the Beast Search plugin & MCP entries from local IDEs/clients.
    #[command(name = "uninstall", visible_alias = "uninstall-mcp")]
    Uninstall {
        /// Specific client(s) to uninstall (repeatable, comma-separated, or `all`).
        #[arg(long = "client", value_delimiter = ',')]
        clients: Vec<String>,
        /// Uninstall from all clients where Beast Search is currently installed.
        #[arg(long)]
        all: bool,
        /// Show what would be removed without modifying any files.
        #[arg(long)]
        dry_run: bool,
        /// Skip interactive prompts and confirmation.
        #[arg(short = 'y', long)]
        yes: bool,
    },
    /// View or update persistent Beast Search configuration (`config.toml`).
    Config(Box<ConfigArgs>),
    /// Run live bot-detection and/or search quality benchmarks with Peak RSS reporting.
    Bench(Box<BenchArgs>),
    /// Self-update `bs` from the latest verified GitHub Release.
    #[command(alias = "upgrade")]
    Update {
        /// Check whether a newer version is available without installing it.
        #[arg(long)]
        check: bool,
        /// Install a specific release tag (e.g. `v0.1.2`).
        #[arg(long)]
        version: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Start interactive Beast Search shell (`bs>`).
    Shell,
    /// Show read-only local runtime asset status (zero disk writes).
    Status {
        /// Emit structured JSON matching `schema/runtime_assets_status_v050.json`.
        #[arg(long)]
        json: bool,
    },
    /// Query curated zero-key global market data sources (with mandatory disclaimer).
    Markets {
        /// Optional keyword filter matched against the curated source registry (not a live ticker quote lookup).
        query: Option<String>,
        /// Optional ISO country/jurisdiction code filter (e.g. `US`, `MY`, `GB`, `GLOBAL`).
        #[arg(long)]
        country: Option<String>,
        /// Optional category filter (`central-banks`, `equities`, `filings`, `crypto`, `defi`, `prediction`, `trade`, `commodities`, `sanctions`, `macro`).
        #[arg(long)]
        category: Option<String>,
        /// Maximum sources returned (`0` short-circuits with disclaimer; capped at `100`).
        #[arg(long, default_value_t = bs_social::markets::DEFAULT_MARKETS_LIMIT)]
        limit: usize,
        /// Force offline/stub routing mode without network requests.
        #[arg(long)]
        offline: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Native fail-open IDE hook handler (`session-start`, `pre-tool-use`, `post-tool-use`, `stop`).
    Hook {
        /// Hook event name.
        event: String,
        /// Target IDE adapter (`antigravity`, `claude-code`, `cursor`, `codex`, `gemini`, `opencode`, `auto`).
        #[arg(long, default_value = "auto")]
        ide: String,
    },
    /// Manage optional read-only burner-account credentials for login-gated social reads.
    Auth {
        #[command(subcommand)]
        command: AuthCommands,
    },
    /// Record, query, summarize, or prune local privacy-preserving analytics events.
    Analytics {
        #[command(subcommand)]
        command: AnalyticsCommands,
    },
    /// Verify local overlays/pack manifest integrity or sync Tier-B runtime data packs.
    #[command(visible_alias = "source")]
    Sources {
        #[command(subcommand)]
        command: Box<SourcesCommands>,
    },
    /// Search tech & global/local news across Google News RSS, HN, Lobsters, Product Hunt, Dev.to, and RSS.
    News(Box<NewsArgs>),
    /// Search Reddit or extract a Reddit thread and comment tree.
    Reddit(Box<RedditArgs>),
    /// Search YouTube, watch channel RSS, or extract video transcripts.
    Youtube(Box<YoutubeArgs>),
    /// Multi-platform trend radar across Reddit, News, YouTube, GitHub, and X.
    Doomscroll(Box<DoomscrollArgs>),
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
    Papers(Box<PapersArgs>),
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
    /// Search startup launch directories, live grants/funding, funded precedents, accelerators, and investors.
    Startups(Box<StartupsArgs>),
    /// Search places via OpenStreetMap Nominatim/Overpass (`--osm` default) or Google Maps.
    Maps(Box<MapsArgs>),
    /// Search public X / Twitter posts and profiles.
    X {
        /// Search query, `@handle`, or public URL.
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
    #[command(visible_alias = "instagram")]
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
    Design(Box<DesignArgs>),
    /// Run unified SEO + GEO + AEO visibility audit on a URL.
    #[command(alias = "seo")]
    Audit(Box<AuditArgs>),
    /// Search local files, watch directories, or search AI session logs.
    Local(Box<LocalArgs>),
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
    /// Search jobs across 10 ATS APIs, 8 free remote feeds, and 100+ regional job boards.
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
    /// Search public vulnerability advisories (CVE/GHSA/OSV) — aliases: `cve`, `sec`.
    #[command(name = "vuln", visible_aliases = ["cve", "sec"])]
    Vuln(Box<VulnArgs>),
    /// Passive zero-key Web Check: HTTP security headers (A-F grade), TLS info, DoH DNS records, and URLHaus reputation.
    #[command(name = "site-check", visible_alias = "site_check")]
    SiteCheck {
        /// Target http/https URL or domain.
        url: String,
        /// Optional subset of checks (comma-separated): headers, tls, dns, reputation.
        #[arg(long, value_delimiter = ',')]
        checks: Option<Vec<String>>,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
    },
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
    /// Discover, statically audit, and SHA-256 pin agent skills and MCP packages.
    #[command(name = "skill-search", visible_alias = "skill")]
    SkillSearch(Box<SkillSearchArgs>),
    /// Discover, statically audit, and SHA-256 pin MCP packages (routes to `skill-search --kind mcp`).
    #[command(name = "mcp-search")]
    McpSearch(Box<SkillSearchArgs>),
    /// Search universities, scholarships, standardized entrance exams, student visas, and exchanges.
    Academia(Box<AcademiaArgs>),
    /// Discover public communities across Discord, Threads, WhatsApp Channels, Reddit, forums, Lemmy, Matrix, and Slack.
    Communities {
        /// Topic, niche, or audience keyword query.
        query: String,
        /// Optional platform filter(s) (`discord`, `threads`, `whatsapp`, `reddit`, `facebook`, `x`, `forum`, `lemmy`, `matrix`, `slack`).
        #[arg(long = "platform", value_delimiter = ',')]
        platforms: Vec<String>,
        /// Optional persona lens (`founder`, `developer`, `student`, `marketer`, `designer`, `researcher`, `creator`).
        #[arg(long)]
        persona: Option<String>,
        /// Maximum results.
        #[arg(long, default_value_t = 25)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search zero-key CC0/open music & SFX (MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata, Openverse Audio, optional Freesound).
    Music(Box<MusicArgs>),
    /// Discover public sponsor signals (OpenCollective GraphQL v2, GitHub Sponsors HTML, Schema.org Event JSON-LD, ProPublica 990).
    Sponsors {
        /// Project, event, organization, or topic query.
        query: String,
        /// Optional GitHub Sponsors or OpenCollective handle/slug.
        #[arg(long)]
        handle: Option<String>,
        /// Optional public event/podcast URL to inspect for JSON-LD sponsor metadata.
        #[arg(long)]
        url: Option<String>,
        /// Maximum results.
        #[arg(long, default_value_t = 25)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Discover public investor signals (SEC EDGAR Form D/C, IARD Form ADV, open VC directories).
    Investors {
        /// Fund, sector, thesis, or keyword query.
        query: String,
        /// Optional stage filter (e.g. `pre-seed`, `seed`, `series-a`).
        #[arg(long)]
        stage: Option<String>,
        /// Optional sector filter (e.g. `ai`, `climate`, `fintech`).
        #[arg(long)]
        sector: Option<String>,
        /// Optional geography filter (e.g. `US`, `EU`, `IN`).
        #[arg(long)]
        geo: Option<String>,
        /// Maximum results.
        #[arg(long, default_value_t = 25)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Look up official government visa portals across 15 jurisdictions (optional live GOV.UK JSON summary).
    Visas {
        /// ISO-2 country code or name (e.g. `US`, `GB`, `DE`, `CA`, `JP`).
        #[arg(long)]
        country: String,
        /// Optional visa type (`tourist`, `business`, `digital-nomad`, `startup`, `investor`, `work`, `student`, `transit`).
        #[arg(long = "type")]
        visa_type: Option<String>,
        /// Fetch live official portal JSON summaries when supported (e.g. GOV.UK Content API).
        #[arg(long)]
        live: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Zero-key open product/barcode lookup, crowdsourced prices, FX conversion, and travel deep links.
    Shop(Box<ShopArgs>),
    /// Zero-key deal discovery with strict SEO coupon-farm blocking and provenance disclaimers.
    Deals(Box<DealsArgs>),
    /// Ethical public-signal prospect discovery (`b2b`/`b2c`, zero personal email or LinkedIn scraping).
    Prospects {
        /// Keyword, category, industry, or product topic.
        query: String,
        /// Target mode (`b2b` or `b2c`).
        #[arg(long, default_value = "b2b")]
        mode: String,
        /// Optional signal source filter(s).
        #[arg(long = "source", value_delimiter = ',')]
        sources: Vec<String>,
        /// Optional public ATS board slug(s) (e.g. `stripe`).
        #[arg(long = "ats", value_delimiter = ',')]
        ats_slugs: Vec<String>,
        /// Optional Apple App Store numeric app ID for B2C review signals.
        #[arg(long)]
        app_id: Option<String>,
        /// Country code for Apple App Store public reviews (default: `us`).
        #[arg(long)]
        country: Option<String>,
        /// Maximum deduplicated signals returned (0..=100; 0 returns empty immediately).
        #[arg(long, default_value_t = 25)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Zero-key official legal, regulatory, legislation, and case-law search across US/GB/EU/DE/CA/AU/JP.
    Legal {
        /// Search query (required unless `--list-sources` is passed).
        query: Option<String>,
        /// Optional jurisdiction (`us`, `gb`, `eu`, `de`, `ca`, `au`, `jp`).
        #[arg(long)]
        country: Option<String>,
        /// Optional document kind (`legislation`, `regulation`, `case-law`, `official-journal`).
        #[arg(long)]
        kind: Option<String>,
        /// Maximum documents returned (0..=50; 0 returns empty immediately).
        #[arg(long, default_value_t = 15)]
        limit: usize,
        /// List configured zero-key official legal sources and exit.
        #[arg(long)]
        list_sources: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Zero-key global consumer safety, recalls, drug labels, pricing, complaints, and Open Food Facts 0-100 scores.
    Safety {
        /// Product, drug, company, vehicle (`make model`), or barcode. Optional with `--list-sources`.
        query: Option<String>,
        /// Category (`auto`, `all`, `food-recall`, `drug-recall`, `device-recall`, `drug-label`, `rxnorm`, `product-recall`, `vehicle-recall`, `financial-complaint`, `drug-pricing`, `food-score`).
        #[arg(long, default_value = "auto")]
        category: String,
        /// Optional country filter (e.g. `US`, `CA`, `GB`, `UK`, `AU`, `IN`, `SG`, `JP`, `HK`, `ZA`, `EU`).
        #[arg(long)]
        country: Option<String>,
        /// Optional world region filter (`global`, `americas`, `europe`, `asia`, `oceania`, `africa`).
        #[arg(long)]
        region: Option<String>,
        /// Optional vehicle model year for `vehicle-recall`.
        #[arg(long = "year")]
        model_year: Option<u16>,
        /// Maximum records returned (0..=50; 0 returns empty immediately).
        #[arg(long, default_value_t = 15)]
        limit: usize,
        /// List configured zero-key global consumer safety sources and exit.
        #[arg(long)]
        list_sources: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Local atomic price/restock/page-diff watch state tracker.
    Watch {
        /// Watch action.
        #[command(subcommand)]
        action: WatchAction,
    },
}

/// Subcommands for `bs watch`.
#[derive(Debug, Subcommand)]
pub enum WatchAction {
    /// Record a price and stock snapshot, emitting ATL or restock alerts.
    Price {
        /// Logical item key (e.g. `sku-123` or product URL).
        key: String,
        /// Observed price in integer minor units (e.g. cents).
        #[arg(long)]
        price_cents: u64,
        /// ISO-4217 currency code.
        #[arg(long, default_value = "USD")]
        currency: String,
        /// Availability (`in_stock`, `out_of_stock`, `unknown`).
        #[arg(long, default_value = "unknown")]
        stock: String,
        /// Optional source URL.
        #[arg(long)]
        url: Option<String>,
        /// Optional path to `watch_state.json`.
        #[arg(long)]
        state_file: Option<PathBuf>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Record a page snapshot (fetched via `--url` or inline `--body`) and emit diff alerts.
    Page {
        /// Logical page key.
        key: String,
        /// URL to fetch snapshot content from.
        #[arg(long)]
        url: Option<String>,
        /// Inline snapshot text body (skips network fetch).
        #[arg(long)]
        body: Option<String>,
        /// Optional path to `watch_state.json`.
        #[arg(long)]
        state_file: Option<PathBuf>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Print persisted watched items from `watch_state.json`.
    Status {
        /// Optional path to `watch_state.json`.
        #[arg(long)]
        state_file: Option<PathBuf>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
}

/// Arguments for `bs shop`.
#[derive(Debug, clap::Args)]
pub struct ShopArgs {
    /// Search query, GTIN/EAN/UPC barcode, travel route (e.g. `SFO to LHR`), or marketplace URL.
    pub query: String,
    /// Lookup kind (`product`, `barcode`, `flights`, `trains`).
    #[arg(long, default_value = "product")]
    pub kind: String,
    /// Optional ISO-3166 country code hint (e.g. `US`, `GB`, `IN`).
    #[arg(long)]
    pub country: Option<String>,
    /// Optional ISO-4217 target currency code for FX conversion (e.g. `USD`, `EUR`).
    #[arg(long)]
    pub currency: Option<String>,
    /// Maximum items returned per section (0..=50; 0 returns empty immediately).
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Wrap external output in explicit untrusted-data boundary tags.
    #[arg(long)]
    pub wrap_untrusted: bool,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs deals`.
#[derive(Debug, clap::Args)]
pub struct DealsArgs {
    /// Optional search query (omit to list latest deals in the category).
    pub query: Option<String>,
    /// Deal category (`general`, `tech`, `games`, `groceries`, `travel`, `student`, `tickets`).
    #[arg(long, default_value = "general")]
    pub category: String,
    /// Optional region code (e.g. `AU`, `US`, `GB`, `IN`).
    #[arg(long)]
    pub region: Option<String>,
    /// Maximum deal items returned (0..=50; 0 returns empty immediately).
    #[arg(long, default_value_t = 15)]
    pub limit: usize,
    /// Wrap external output in explicit untrusted-data boundary tags.
    #[arg(long)]
    pub wrap_untrusted: bool,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Subcommand)]
pub enum AuthCommands {
    /// Show configured auth status (never prints secrets).
    Status {
        /// Optional platform filter (`x`, `instagram`, `linkedin`, `facebook`, `tiktok`, or `source:<id>`).
        platform: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Store an optional burner-account credential via `--stdin` or `--from-env`.
    Set {
        /// Platform name (`x`, `instagram`, `linkedin`, `facebook`, `tiktok`, or `source:<id>`).
        platform: String,
        /// Acknowledge burner-account and Terms of Service risks.
        #[arg(long)]
        accept_tos: bool,
        /// Allow restricted-permission plaintext storage when OS keyring is unavailable.
        #[arg(long)]
        allow_plaintext_auth_file: bool,
        /// Read credential from stdin.
        #[arg(long)]
        stdin: bool,
        /// Read credential from the named environment variable.
        #[arg(long)]
        from_env: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Wipe and remove stored credentials for a platform.
    Remove {
        /// Platform name.
        platform: String,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Verify stored credential integrity for a platform.
    Verify {
        /// Platform name.
        platform: String,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands for `bs analytics`.
#[derive(Debug, Subcommand)]
pub enum AnalyticsCommands {
    /// Append a local event to the analytics NDJSON spool.
    Record {
        /// Event/action name (e.g. `search`, `fetch`, `mcp_call`).
        event: String,
        /// Optional domain or category tag.
        #[arg(long)]
        domain: Option<String>,
        /// Optional detail payload (stored only as daily CSPRNG-salted HMAC-SHA256 hash).
        #[arg(long)]
        detail: Option<String>,
        /// Optional custom NDJSON spool path.
        #[arg(long)]
        spool: Option<PathBuf>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Query recorded analytics events (read-only; creates zero files if absent).
    Query {
        /// Optional exact event/action filter.
        #[arg(long)]
        event: Option<String>,
        /// Optional exact domain/category filter.
        #[arg(long)]
        domain: Option<String>,
        /// Optional minimum Unix epoch timestamp (inclusive).
        #[arg(long)]
        since: Option<u64>,
        /// Maximum number of most-recent matching events to return.
        #[arg(long, default_value_t = 100)]
        limit: usize,
        /// Optional custom NDJSON spool path.
        #[arg(long)]
        spool: Option<PathBuf>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Summarize recorded analytics events (read-only; creates zero files if absent).
    Summary {
        /// Optional minimum Unix epoch timestamp (inclusive).
        #[arg(long)]
        since: Option<u64>,
        /// Optional custom NDJSON spool path.
        #[arg(long)]
        spool: Option<PathBuf>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Prune analytics events older than the retention window (creates zero files if absent).
    Prune {
        /// Retention age in seconds (default: 90 days).
        #[arg(
            long,
            default_value_t = crate::analytics_cli::DEFAULT_PRUNE_MAX_AGE_SECS
        )]
        older_than_secs: u64,
        /// Optional custom NDJSON spool path.
        #[arg(long)]
        spool: Option<PathBuf>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands for `bs sources`.
#[derive(Debug, Subcommand)]
pub enum SourcesCommands {
    /// Verify local overlays, `pack_manifest.toml` pins/SPDX, and Tier-A pack integrity.
    Verify {
        /// Optional path to the sources directory (defaults to `./sources` or OS sources dir).
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Optional explicit path to `pack_manifest.toml`.
        #[arg(long)]
        manifest: Option<PathBuf>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Synchronize Tier-B runtime data packs into the local cache.
    Sync {
        /// Optional path to the sources directory (defaults to `./sources` or OS sources dir).
        #[arg(long)]
        dir: Option<PathBuf>,
        /// Optional explicit path to `pack_manifest.toml`.
        #[arg(long)]
        manifest: Option<PathBuf>,
        /// Optional cache directory for downloaded Tier-B packs.
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        /// Guarantee zero network calls (also enabled when `BS_OFFLINE=1`).
        #[arg(long)]
        offline: bool,
        /// Show planned Tier-B packs without writing files or making network calls.
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Register a BYO custom source in `custom.toml`.
    Add(Box<SourcesAddArgs>),
    /// List configured BYO custom sources.
    List {
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Test a configured BYO custom source live.
    Test {
        /// Source identifier to test.
        id: String,
        /// Optional query string for `{query}` template substitution.
        #[arg(long)]
        query: Option<String>,
        /// Maximum items to display.
        #[arg(long, default_value_t = 5)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Remove a configured BYO custom source by ID.
    Remove {
        /// Source identifier to remove.
        id: String,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Browse or search the API-key BYO presets catalog (`catalog/byo_presets.json`) or zero-key public APIs (`--catalog public-apis`).
    Catalog {
        /// Optional substring query matching id, name, category, or notes.
        query: Option<String>,
        /// Optional category filter (e.g. `search-scraping`, `finance-markets`, `Weather`).
        #[arg(long)]
        category: Option<String>,
        /// Catalog to browse (`byo` or `public-apis`).
        #[arg(long)]
        catalog: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Import an API-key preset from `catalog/byo_presets.json` into `custom.toml`.
    Import {
        /// Preset identifier from `bs source catalog`.
        preset_id: String,
        /// Optional override for the saved custom source ID.
        #[arg(long = "id")]
        id_override: Option<String>,
        /// Replace an existing custom source with the same ID.
        #[arg(long)]
        replace: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Import a single JSON custom source spec from a file path or `-` (stdin).
    ImportJson {
        /// Local JSON file path or `-` for stdin.
        input: String,
        /// Optional override for the saved custom source ID.
        #[arg(long = "id")]
        id_override: Option<String>,
        /// Replace an existing custom source with the same ID.
        #[arg(long)]
        replace: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Import an OpenAPI 3.x operation into `custom.toml` (SSRF-guarded, 2 MiB cap).
    ImportOpenapi {
        /// Local OpenAPI 3.x JSON file path.
        input: String,
        /// Exact `operationId` to import.
        #[arg(long)]
        operation: String,
        /// Optional override for the saved custom source ID.
        #[arg(long = "id")]
        id_override: Option<String>,
        /// Replace an existing custom source with the same ID.
        #[arg(long)]
        replace: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Catch-all for unknown `bs sources <subcommand>` with fuzzy hints.
    #[command(external_subcommand)]
    Other(Vec<String>),
}

/// Arguments for `bs sources add`.
#[derive(Debug, clap::Args)]
pub struct SourcesAddArgs {
    /// Unique source identifier (`[a-z0-9][a-z0-9_-]{0,63}`).
    pub id: String,
    /// Optional human-readable display name.
    #[arg(long)]
    pub name: Option<String>,
    /// Logical domain tag (`news`, `jobs`, `papers`, `datasets`, `markets`, `custom`).
    #[arg(long)]
    pub domain: Option<String>,
    /// Static endpoint URL.
    #[arg(long)]
    pub url: Option<String>,
    /// Query URL template supporting `{query}` and `{limit}`.
    #[arg(long)]
    pub query_url: Option<String>,
    /// HTTP method (`get` or read-only `post`).
    #[arg(long, default_value = "get")]
    pub method: String,
    /// Optional JSON body template for read-only POST requests.
    #[arg(long)]
    pub body_template: Option<String>,
    /// Optional Content-Type header for read-only POST requests (default: `application/json`).
    #[arg(long)]
    pub content_type: Option<String>,
    /// Auth mode (`none`, `bearer`, `header`, `basic`, `query_param`, `cookie`, `api_key_body`, `api_key_path`).
    #[arg(long, default_value = "none")]
    pub auth: String,
    /// Custom header name when `--auth header`.
    #[arg(long)]
    pub header_name: Option<String>,
    /// Query parameter name when `--auth query_param`.
    #[arg(long)]
    pub param_name: Option<String>,
    /// Credential ID stored in `bs auth` (e.g. `source:my-api`).
    #[arg(long)]
    pub auth_ref: Option<String>,
    /// Environment variable supplying the credential (never a raw secret).
    #[arg(long)]
    pub api_key_env: Option<String>,
    /// Response format (`auto`, `json`, `rss`, `atom`, `html`, `text`).
    #[arg(long, default_value = "auto")]
    pub format: String,
    /// Optional sandboxed `jaq` filter for JSON responses.
    #[arg(long)]
    pub jq: Option<String>,
    /// Optional CSS selector for HTML responses.
    #[arg(long)]
    pub css_selector: Option<String>,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs fetch`.
#[derive(Debug, clap::Args)]
pub struct FetchArgs {
    /// Target `http://` or `https://` URL.
    pub url: String,
    /// Output format (`md`, `markdown`, `text`, `html`).
    #[arg(long, default_value = "md")]
    pub format: String,
    /// Optional CSS selector to extract matching elements.
    #[arg(short = 's', long)]
    pub css: Option<String>,
    /// Zero-LLM extraction preset (`json_ld`, `pricing`, `tables`, `forms`, `og`, `links`, `headings`, `article`).
    #[arg(long)]
    pub preset: Option<String>,
    /// Browser TLS impersonation (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`).
    #[arg(long, default_value = "safari")]
    pub impersonate: String,
    /// Disable link-preview fallback user agents when blocked.
    #[arg(long)]
    pub no_fallbacks: bool,
    /// Disable offline QuickJS bot-challenge solving.
    #[arg(long)]
    pub no_challenges: bool,
    /// Total fetch timeout in milliseconds.
    #[arg(long, default_value_t = 30_000)]
    pub timeout: u64,
    /// Disable Markdown negotiation and content pruning (raw extraction).
    #[arg(long)]
    pub raw: bool,
    /// Prepend an H1-H3 heading outline with character offsets.
    #[arg(long)]
    pub outline: bool,
    /// Strip hyperlink targets, keeping only anchor text.
    #[arg(long)]
    pub no_links: bool,
    /// Wrap output in untrusted-content delimiter fences.
    #[arg(long)]
    pub wrap_untrusted: bool,
    /// Emit structured JSON instead of formatted text.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs bench`.
#[derive(Debug, clap::Args)]
pub struct BenchArgs {
    /// Run the 64-site bot-detection benchmark (`fixtures/bots_sites.json`).
    #[arg(long)]
    pub bots: bool,
    /// Run the 30-query authoritative-domain search benchmark.
    #[arg(long)]
    pub search: bool,
    /// Run the live-trial CLI smoke matrix across commands (PASS / WARN / FAIL).
    #[arg(long)]
    pub smoke: bool,
    /// Custom path to `bots_sites.json`.
    #[arg(long)]
    pub bots_file: Option<PathBuf>,
    /// Cap number of sites/queries executed.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Maximum concurrent benchmark tasks.
    #[arg(long, default_value_t = 6)]
    pub concurrency: usize,
    /// Polite delay in milliseconds between live search queries.
    #[arg(long, default_value_t = crate::bench::DEFAULT_DELAY_MS)]
    pub delay_ms: u64,
    /// Honor persisted circuit-breaker cooldowns when running search benchmarks.
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    pub cooldown_aware: bool,
    /// Optional explicit cap on search queries executed.
    #[arg(long)]
    pub max_queries: Option<usize>,
    /// Optional comma-separated list of engines to evaluate.
    #[arg(long)]
    pub engines: Option<String>,
    /// Directory to save live search responses once (and reuse if present).
    #[arg(long)]
    pub record_dir: Option<PathBuf>,
    /// Directory to replay saved search responses offline (zero network requests).
    #[arg(long)]
    pub replay_dir: Option<PathBuf>,
    /// Emit benchmark results as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs youtube`.
#[derive(Debug, clap::Args)]
pub struct YoutubeArgs {
    /// Search query, channel ID (with `--rss`), or video URL/ID (with `--transcript`).
    pub query: String,
    /// Extract video captions/transcript.
    #[arg(long)]
    pub transcript: bool,
    /// Watch a YouTube channel Atom RSS feed by channel ID.
    #[arg(long)]
    pub rss: bool,
    /// List available public caption/subtitle tracks (zero downloads).
    #[arg(long)]
    pub list_tracks: bool,
    /// Opt-in metadata note for optional local `compact_stt` sidecar (zero bundled weights).
    #[arg(long)]
    pub stt_sidecar: bool,
    /// Opt-in metadata note for an optional external media sidecar (not bundled).
    #[arg(long)]
    pub media_sidecar: bool,
    /// Preferred transcript language code (e.g. `en`).
    #[arg(long)]
    pub lang: Option<String>,
    /// Search for timestamped quotes inside the transcript.
    #[arg(long)]
    pub quote: Option<String>,
    /// Maximum results.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs doomscroll`.
#[derive(Debug, clap::Args)]
pub struct DoomscrollArgs {
    /// Topic or trend keyword.
    pub topic: String,
    /// Platforms (`reddit`, `news`, `youtube`, `github`, `x`).
    #[arg(long = "platform", value_delimiter = ',')]
    pub platforms: Vec<String>,
    /// Maximum ranked trend items.
    #[arg(long, default_value_t = 20)]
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

/// Arguments for `bs papers`.
#[derive(Debug, clap::Args)]
pub struct PapersArgs {
    /// Research topic, title, or author query.
    pub query: String,
    /// Sources (`arxiv`, `openalex`, `semanticscholar`, `europepmc`).
    #[arg(long = "source", value_delimiter = ',')]
    pub sources: Vec<String>,
    /// Download & extract the first legal open-access PDF/EPUB to Markdown.
    #[arg(long)]
    pub extract: bool,
    /// Download the first legal open-access PDF/EPUB into this directory.
    #[arg(long)]
    pub download: Option<PathBuf>,
    /// Maximum results per source.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs startups`.
#[derive(Debug, clap::Args)]
pub struct StartupsArgs {
    /// Startup name, sector, or keyword.
    pub query: String,
    /// Search mode: `launches` (default), `funding`, `funded`, `launch`, `sponsors`, or `investors`.
    #[arg(long, default_value = "launches")]
    pub mode: String,
    /// Optional YC batch filter (e.g. `W24`).
    #[arg(long)]
    pub batch: Option<String>,
    /// Optional country filter (ISO-2 or name) for funding/accelerators.
    #[arg(long)]
    pub country: Option<String>,
    /// Optional program type or category filter (e.g. `grant`, `accelerator`).
    #[arg(long = "type")]
    pub program_type: Option<String>,
    /// Show only currently open funding opportunities.
    #[arg(long)]
    pub open_only: bool,
    /// Show only equity-free funding opportunities or accelerators.
    #[arg(long)]
    pub equity_free: bool,
    /// Optional RFC 5545 `.ics` calendar export path for funding deadlines.
    #[arg(long)]
    pub ics: Option<PathBuf>,
    /// Maximum results per directory.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs design`.
#[derive(Debug, clap::Args)]
pub struct DesignArgs {
    /// Target `http://` or `https://` URL (optional when `--lint`, `--patterns`, or `--breakpoints` is used).
    pub url: Option<String>,
    /// Optional Chrome DevTools Protocol HTTP endpoint.
    #[arg(long)]
    pub cdp_url: Option<String>,
    /// Viewport width in pixels.
    #[arg(long, default_value_t = 1920)]
    pub width: u32,
    /// Viewport height in pixels.
    #[arg(long, default_value_t = 1080)]
    pub height: u32,
    /// Lint a local `DESIGN.md` file.
    #[arg(long, num_args = 0..=1, default_missing_value = "DESIGN.md")]
    pub lint: Option<PathBuf>,
    /// Export extracted tokens (`dtcg`, `css`, or `tailwind`).
    #[arg(long)]
    pub export: Option<String>,
    /// Look up UX flow and interaction patterns by keyword.
    #[arg(long, num_args = 0..=1, default_missing_value = "")]
    pub patterns: Option<String>,
    /// Print mobile-first responsive breakpoint reference table.
    #[arg(long)]
    pub breakpoints: bool,
    /// Grade the extracted design system (colors, typography, dark-mode parity).
    #[arg(long)]
    pub grade: bool,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs audit`.
#[derive(Debug, clap::Args)]
pub struct AuditArgs {
    /// Target `http://` or `https://` URL.
    pub url: String,
    /// Print extracted AEO keywords or run zero-key keyword discovery for a seed phrase.
    #[arg(long)]
    pub keywords: bool,
    /// Run static HTML accessibility checks (no headless browser required).
    #[arg(long)]
    pub a11y: bool,
    /// Run CRO & behavioral psychology audit (or pass `checklist` as target).
    #[arg(long)]
    pub cro: bool,
    /// Output format (`json` or `sarif`).
    #[arg(long, default_value = "json")]
    pub format: String,
    /// Maximum additional internal pages for link-graph PageRank.
    #[arg(long, default_value_t = 0)]
    pub max_graph_pages: usize,
    /// Optional `redb` database path for PageRank persistence.
    #[arg(long)]
    pub graph_db: Option<PathBuf>,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs local`.
#[derive(Debug, clap::Args)]
pub struct LocalArgs {
    /// Search query (required unless `--watch` or `--sessions` with empty query).
    pub query: Option<String>,
    /// Search local AI coding session logs (`claude`, `cursor`, `codex`, `antigravity`).
    #[arg(long)]
    pub sessions: bool,
    /// Allowed local root directory (repeatable; defaults to `config.toml`).
    #[arg(long = "allow-local-root", alias = "root", alias = "path")]
    pub allow_local_roots: Vec<PathBuf>,
    /// Watch allowed local roots for live filesystem events.
    #[arg(long)]
    pub watch: bool,
    /// Inspect read-only file properties, SHA-256, magic MIME, and spoof checks.
    #[arg(long)]
    pub props: Option<PathBuf>,
    /// Filter results by file extension(s) (comma-separated, e.g. `rs,toml`).
    #[arg(long, value_delimiter = ',')]
    pub ext: Vec<String>,
    /// Minimum file size in bytes.
    #[arg(long)]
    pub min_size: Option<u64>,
    /// Maximum file size in bytes.
    #[arg(long)]
    pub max_size: Option<u64>,
    /// Filter results by MIME type.
    #[arg(long)]
    pub mime: Option<String>,
    /// Write a directory index snapshot to this path.
    #[arg(long)]
    pub snapshot: Option<PathBuf>,
    /// Search against a previously saved directory index snapshot.
    #[arg(long)]
    pub from_snapshot: Option<PathBuf>,
    /// List mounted drives/volumes (read-only).
    #[arg(long)]
    pub all_drives: bool,
    /// List entries inside a `.zip`, `.tar`, or `.tar.gz` archive (read-only, zero extraction).
    #[arg(long)]
    pub list_archive: Option<PathBuf>,
    /// Find exact duplicate files across allowed local roots (read-only, size-bucketed SHA-256).
    #[arg(long)]
    pub duplicates: bool,
    /// Run read-only heuristic/signature threat scan on a file.
    #[arg(long)]
    pub scan: Option<PathBuf>,
    /// Check which system AV scanners are present on disk (read-only, never executed).
    #[arg(long)]
    pub check_scanners: bool,
    /// Show read-only git status badge for a file or directory.
    #[arg(long)]
    pub git_status: Option<PathBuf>,
    /// Search mode (`fuzzy`, `bm25`, `hybrid`).
    #[arg(long, default_value = "hybrid")]
    pub mode: String,
    /// Maximum results.
    #[arg(long, default_value_t = 25)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs music`.
#[derive(Debug, clap::Args)]
pub struct MusicArgs {
    /// Track, album, artist, lyrics, radio, cover, sfx, or release MBID query.
    pub query: String,
    /// Kind (`track`, `album`, `artist`, `lyrics`, `radio`, `cover`, `sfx`).
    #[arg(long, default_value = "track")]
    pub kind: String,
    /// Optional explicit provider override (`freesound`, `bbc_sfx`, `openverse`, `itunes` opt-in; `deezer`/`fma` excluded).
    #[arg(long)]
    pub source: Option<String>,
    /// Optional artist hint for exact lyrics lookup.
    #[arg(long)]
    pub artist: Option<String>,
    /// Optional Openverse license_type filter (e.g. `commercial`, `modification`).
    #[arg(long)]
    pub license_type: Option<String>,
    /// Optional Openverse audio source filter (`freesound`, `jamendo`, `wikimedia_audio`).
    #[arg(long)]
    pub audio_source: Option<String>,
    /// Maximum results.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs academia`.
#[derive(Debug, clap::Args)]
pub struct AcademiaArgs {
    /// Higher-education subcommand (`uni`, `scholarships`, `tests`).
    #[command(subcommand)]
    pub action: AcademiaAction,
}

/// Subcommands for `bs academia`.
#[derive(Debug, Subcommand)]
pub enum AcademiaAction {
    /// Search or compare universities across OpenAlex, ROR v2, IPEDS, and Hipolabs.
    Uni {
        /// University name/keyword (or comma-separated names with `--compare`).
        query: String,
        /// Optional ISO-2 country code filter (e.g. `US`, `DE`, `IN`).
        #[arg(long)]
        country: Option<String>,
        /// Compare multiple comma-separated universities side by side.
        #[arg(long)]
        compare: bool,
        /// Maximum results.
        #[arg(long, default_value_t = 15)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search official scholarships with local 0–100 eligibility scoring.
    Scholarships {
        /// Optional keyword filter.
        query: Option<String>,
        /// Optional legacy country code filter (applied to both host and origin).
        #[arg(long)]
        country: Option<String>,
        /// Optional host country code filter (e.g. `DE`, `US`, `GB`).
        #[arg(long)]
        host_country: Option<String>,
        /// Optional applicant origin country code filter (e.g. `IN`, `BR`).
        #[arg(long)]
        origin_country: Option<String>,
        /// Optional target degree level (`ug`, `masters`, `phd`, `postdoc`).
        #[arg(long)]
        level: Option<String>,
        /// Optional field of study filter (e.g. `cs`, `engineering`, `humanities`).
        #[arg(long)]
        field: Option<String>,
        /// Optional RFC 5545 `.ics` calendar export path.
        #[arg(long)]
        ics: Option<PathBuf>,
        /// Maximum results.
        #[arg(long, default_value_t = 12)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search 22 timeless entrance test specs with optional live official-page checks.
    Tests {
        /// Optional exam keyword or abbreviation (e.g. `GRE`, `IELTS`, `GATE`).
        query: Option<String>,
        /// Optional country code filter.
        #[arg(long)]
        country: Option<String>,
        /// Fetch official exam pages for live date notices (clean CAPTCHA/WAF stop).
        #[arg(long)]
        live_dates: bool,
        /// Maximum results.
        #[arg(long, default_value_t = 22)]
        limit: usize,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Look up official government student visa portals (zero hardcoded fees/caps).
    Visa {
        /// Optional ISO-2 country code filter (e.g. `US`, `GB`, `DE`, `CA`).
        #[arg(long)]
        country: Option<String>,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search international exchange programs or list regional university registries.
    Exchanges {
        /// Optional keyword filter.
        query: Option<String>,
        /// Optional region filter (e.g. `EU`, `US`, `Global`, `Africa`).
        #[arg(long)]
        region: Option<String>,
        /// Optional degree level filter (`ug`, `masters`, `phd`, `postdoc`).
        #[arg(long)]
        level: Option<String>,
        /// Display regional university registries instead of exchange programs.
        #[arg(long)]
        registries: bool,
        /// Emit structured JSON.
        #[arg(long)]
        json: bool,
    },
}

/// Arguments for `bs jobs`.
#[derive(Debug, clap::Args)]
pub struct ExtractArgs {
    /// HTTP method (`get`, `post`, `put`, `delete`).
    #[arg(value_enum)]
    pub method: ExtractMethod,
    /// Target `http://` or `https://` URL.
    pub url: String,
    /// Output file path (extension `.md`/`.txt`/`.html`/`.json` sets format), or `-` for stdout.
    #[arg(required_unless_present = "json")]
    pub out: Option<PathBuf>,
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
    #[arg(short = 'j', long = "json-body")]
    pub json_body: Option<String>,
    /// Emit structured JSON output.
    #[arg(long)]
    pub json: bool,
    /// Cookies string in `"name1=val1; name2=val2"` format.
    #[arg(long)]
    pub cookies: Option<String>,
    /// Browser TLS impersonation profile.
    #[arg(long, default_value = "safari")]
    pub impersonate: String,
    /// Timeout in seconds.
    #[arg(long, default_value_t = 30)]
    pub timeout: u64,
    /// Extraction mode (`auto`, `structured`, `markdown`, `json_ld`, `tables`).
    #[arg(long)]
    pub mode: Option<String>,
    /// Content sampling strategy (`prefix`, `head-middle-tail`).
    #[arg(long)]
    pub sampling: Option<String>,
    /// Optional jq projection expression applied to structured extraction output.
    #[arg(long)]
    pub jq: Option<String>,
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
    /// Deprecated: ignored; MCP now serves the unified `bs_run` tool unconditionally.
    #[arg(long, value_enum, hide = true)]
    pub mode: Option<McpModeArg>,
    /// Strip verbose prose and annotations from `tools/list` and lazy discovery schemas.
    #[arg(long)]
    pub compact_schemas: bool,
    /// Deprecated: ignored; MCP now serves the unified `bs_run` tool unconditionally.
    #[arg(long, value_delimiter = ',', hide = true)]
    pub tools: Vec<String>,
    /// Expose `format` and `css_selector` on `fetch` in lean mode.
    #[arg(long)]
    pub extended_params: bool,
    /// Wrap external untrusted tool responses in explicit prompt-injection boundary tags.
    #[arg(long)]
    pub wrap_untrusted: bool,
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
    /// Optional action alias (`show`, `get`, `set`, `list`, `reset`, `sources`).
    pub action: Option<String>,
    /// Configuration key for `bs config set <key> <value>`, or sub-action for `bs config sources`.
    pub key: Option<String>,
    /// Configuration value for `bs config set <key> <value>`, or name/file for `bs config sources`.
    pub value: Option<String>,
    /// Deprecated MCP tool exposure mode (`lean`, `full`, or `custom`).
    #[arg(long, value_enum, hide = true)]
    pub mode: Option<ConfigMcpModeArg>,
    /// Deprecated comma-separated list of enabled MCP tools (for `custom` mode).
    #[arg(long, value_delimiter = ',', hide = true)]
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
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs news`.
#[derive(Debug, clap::Args)]
pub struct NewsArgs {
    /// Topic or keywords (optional for `--source forexfactory`, `--topic`, `--feed`, or `--local`).
    pub query: Option<String>,
    /// Filter sources (`hn`, `lobsters`, `producthunt`, `devto`, `hashnode`, `google`, `forexfactory`).
    #[arg(long = "source", value_delimiter = ',')]
    pub sources: Vec<String>,
    /// Additional RSS/Atom feed URLs.
    #[arg(long = "feed")]
    pub feed_urls: Vec<String>,
    /// Optional ISO-2 country code for Google News RSS (e.g. `US`, `IN`, `GB`, `DE`).
    /// For non-English regional editions, pair with `--source google` (edition language defaults automatically).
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
    /// Optional relative recency window (e.g. `24h`, `7d`, `week`, `month`, `year`, `all`).
    #[arg(long)]
    pub window: Option<String>,
    /// Keep only items published within the last `N` days.
    #[arg(long)]
    pub days: Option<u64>,
    /// Inclusive start date (`YYYY-MM-DD`) for post-hoc filtering.
    #[arg(long)]
    pub since: Option<String>,
    /// Inclusive end date (`YYYY-MM-DD`) for post-hoc filtering.
    #[arg(long)]
    pub until: Option<String>,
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
    /// Media kind (`all`, `both`, `image`, `audio`, `video`, `icon`, `gif`, `3d`).
    #[arg(long, default_value = "all")]
    pub kind: String,
    /// Filter sources (`openverse`, `wikimedia`, `archive`, `iconify`, `nasa`, `met`, `artinstitute`, `polyhaven`).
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
    /// Place name, address, or amenity keyword (optional when `--preset` and `--city` or `--lat`/`--lon` are set).
    #[arg(default_value = "")]
    pub query: String,
    /// Optional city context for bare amenity keywords or presets.
    #[arg(long)]
    pub city: Option<String>,
    /// Optional latitude for coordinate-scoped POI search.
    #[arg(long, allow_hyphen_values = true)]
    pub lat: Option<f64>,
    /// Optional longitude for coordinate-scoped POI search.
    #[arg(long, allow_hyphen_values = true)]
    pub lon: Option<f64>,
    /// Use OpenStreetMap Nominatim/Overpass (default).
    #[arg(long, default_value_t = true)]
    pub osm: bool,
    /// Use Google Maps fallback instead of OSM.
    #[arg(long)]
    pub google: bool,
    /// Filter results to places missing a listed website.
    #[arg(long)]
    pub missing_website: bool,
    /// Optional Overpass preset (`events-venues`, `events-vendors`, `transit`).
    #[arg(long)]
    pub preset: Option<String>,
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
    /// Build a token-budgeted Personalized PageRank symbol/architecture map.
    #[arg(long)]
    pub arch: bool,
    /// Generate a pure-Rust system design ADR and Mermaid `flowchart LR` from a short description.
    #[arg(long)]
    pub advise: bool,
    /// Emit a structural anatomy summary of the repository (v0.4.0 wiring).
    #[arg(long)]
    pub anatomy: bool,
    /// Generate a ready-to-paste rebuild prompt summarizing the repository.
    #[arg(long)]
    pub reverse: bool,
    /// Show commit history timeline for a single file path inside the repository.
    #[arg(long)]
    pub history: Option<String>,
    /// Disable default secret redaction on ingested repository contents.
    #[arg(long)]
    pub no_redact: bool,
    /// Search package registry (`github`, `crates`, `npm`, `pypi`).
    #[arg(long)]
    pub search: Option<String>,
    /// Search curated `awesome-*` repositories.
    #[arg(long)]
    pub awesome: bool,
    /// Optional branch or git ref.
    #[arg(long)]
    pub branch: Option<String>,
    /// Optional subpath filter inside repo (alias: `--path`).
    #[arg(long, alias = "path")]
    pub subpath: Option<String>,
    /// Filter git history starting from this ref or date expression.
    #[arg(long)]
    pub since: Option<String>,
    /// Filter git history by author name or email.
    #[arg(long)]
    pub author: Option<String>,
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
    /// Analyze matched job listings for skills, salary bands, and seniority signals (v0.4.0 wiring).
    #[arg(long)]
    pub analyze: bool,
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
    /// Maximum cited sources retained per domain.
    #[arg(long, default_value_t = 2)]
    pub per_domain: usize,
    /// Disable academic paper fan-out (arXiv, Europe PMC, OpenAlex).
    #[arg(long)]
    pub no_academic: bool,
    /// Explicit research category or alias (e.g., `dev`, `academic`, `legal`, `safety`, `startup`, `commerce`, `travel`, `career`, `design`, `community`, `general`).
    #[arg(long)]
    pub category: Option<String>,
    /// Optional country name or ISO code for regional routing (e.g., `US`, `uk`, `india`, `germany`).
    #[arg(long)]
    pub country: Option<String>,
    /// Optional relative time window (e.g. `24h`, `7d`, `2w`, `month`, `1y`, `all`).
    #[arg(long)]
    pub window: Option<String>,
    /// Inclusive start date (`YYYY-MM-DD`).
    #[arg(long)]
    pub from: Option<String>,
    /// Inclusive end date (`YYYY-MM-DD`).
    #[arg(long)]
    pub to: Option<String>,
    /// Historical slice end offset before today (requires `--span`, e.g. `2y`).
    #[arg(long)]
    pub ago: Option<String>,
    /// Historical slice duration (requires `--ago`, e.g. `3m`).
    #[arg(long)]
    pub span: Option<String>,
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
    /// Fetch `/llms-full.txt` or `/llms.txt` index directly.
    #[arg(long)]
    pub llms: bool,
    /// Diff two versions of a package's documentation (`<pkg>@<v1>..<v2>`).
    #[arg(long)]
    pub diff: Option<String>,
    /// Search Stack Overflow accepted answers via Stack Exchange API v2.3.
    #[arg(long)]
    pub stackoverflow: Option<String>,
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
    /// Preview dataset schema and sample rows (v0.4.0 wiring).
    #[arg(long)]
    pub preview: bool,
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
    /// Look up the latest live versions for one or more package names.
    #[arg(long, num_args = 1..)]
    pub latest: Vec<String>,
    /// Check a manifest file against live registries for available updates.
    #[arg(long)]
    pub check_manifest: Option<PathBuf>,
    /// Generate an upgrade plan with semver classification and advisories for a manifest.
    #[arg(long)]
    pub upgrade_plan: Option<PathBuf>,
    /// Check OSV security advisories (enabled by default).
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    pub advisories: bool,
    /// Emit an SBOM JSON document (`cyclonedx` or `spdx`).
    #[arg(long)]
    pub sbom: Option<String>,
    /// Evaluate SPDX license policy against the package or manifest.
    #[arg(long)]
    pub policy: bool,
    /// Allow strong copyleft licenses (GPL/AGPL/SSPL) when `--policy` is set.
    #[arg(long)]
    pub allow_copyleft: bool,
    /// Run static security lint checks on a GitHub Actions workflow YAML file.
    #[arg(long)]
    pub lint_actions: Option<PathBuf>,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs osint` / `bs hunter`.
#[derive(Debug, clap::Args)]
pub struct OsintArgs {
    /// Username handle, domain name, or URL (optional for `--ioc` and `--check-*`).
    pub target: Option<String>,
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
    /// Discover public contact metadata (`security.txt`, `humans.txt`, HTML, RDAP contacts).
    #[arg(long)]
    pub contact: bool,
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
    /// Run a passive domain security / site check (v0.4.0 wiring).
    #[arg(long)]
    pub site: Option<String>,
    /// Maximum sites to probe for `--handle` or rows for `--ioc`.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Emit the full un-truncated JSON payload (disables the 16 KiB compact cap).
    #[arg(long, visible_alias = "raw")]
    pub full: bool,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs vuln` / `bs cve` / `bs sec`.
#[derive(Debug, clap::Args)]
pub struct VulnArgs {
    /// Vulnerability query, CVE ID, product, or package name.
    #[arg(required_unless_present = "sbom_file")]
    pub query: Option<String>,
    /// Optional SBOM JSON file (`CycloneDX` or `SPDX`) to scan for vulnerabilities.
    #[arg(long)]
    pub sbom_file: Option<PathBuf>,
    /// Output format (`json` or `sarif`).
    #[arg(long, default_value = "json")]
    pub format: String,
    /// Maximum advisories to return.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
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
    /// Download & extract the first legal open-access book to Markdown.
    #[arg(long)]
    pub extract: bool,
    /// Download the first legal open-access book into this directory.
    #[arg(long)]
    pub download: Option<PathBuf>,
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
    /// Build a zero-key Iconify icon search URL for `<query>`.
    #[arg(long)]
    pub icons: bool,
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
    /// Search the extended zero-key Fontsource catalog.
    #[arg(long)]
    pub fontsource: bool,
    /// Generate a fluid modular typography scale (`px`/`rem`/`clamp()`).
    #[arg(long)]
    pub scale: bool,
    /// Run a quick typography hygiene audit.
    #[arg(long)]
    pub hygiene: bool,
    /// Grade typography scale, hierarchy, and hygiene on a 0-100 (`A`-`F`) scorecard.
    #[arg(long)]
    pub grade: bool,
    /// Emit heuristic font psychology and pairing compatibility guidance.
    #[arg(long)]
    pub psychology: bool,
    /// Base font size in pixels for `--scale`.
    #[arg(long = "base-px")]
    pub base_px: Option<f64>,
    /// Modular scale ratio name or multiplier (e.g. `major-third`, `1.25`) for `--scale`.
    #[arg(long)]
    pub ratio: Option<String>,
    /// Minimum viewport width in pixels for `--scale`.
    #[arg(long = "min-vp")]
    pub min_vp: Option<f64>,
    /// Maximum viewport width in pixels for `--scale`.
    #[arg(long = "max-vp")]
    pub max_vp: Option<f64>,
    /// Body font size in pixels for `--hygiene`.
    #[arg(long = "font-size")]
    pub font_size: Option<f64>,
    /// Body line-height multiplier for `--hygiene`.
    #[arg(long = "line-height")]
    pub line_height: Option<f64>,
    /// Line measure in characters for `--hygiene`.
    #[arg(long)]
    pub measure: Option<usize>,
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
    /// Action (`convert`, `contrast`, `diff`, `harmony`, `mix`, `lightness`, `palette`, `grade`, `psychology`).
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
    /// Extract a palette from a local PNG image file.
    #[arg(long)]
    pub from_image: Option<PathBuf>,
    /// Emit a `shadcn/ui`-compatible CSS theme (`:root` + `.dark`) for the given primary color.
    #[arg(long)]
    pub shadcn: bool,
    /// Generate accessible WCAG + APCA palette combinations for the given base color.
    #[arg(long)]
    pub combos: bool,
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
    /// Run live HTTP/TLS/latency probes against matched API endpoints.
    #[arg(long)]
    pub check: bool,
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
    /// Recommend a zero-cost starter stack for a use case (e.g. `saas`, `ai`, `static`).
    #[arg(long)]
    pub stack: bool,
    /// Compare free tiers side-by-side (comma- or space-separated names in `<query>`).
    #[arg(long)]
    pub compare: bool,
    /// Maximum results.
    #[arg(long, default_value_t = 25)]
    pub limit: usize,
    /// Emit structured JSON.
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `bs skill-search`.
#[derive(Debug, clap::Args)]
pub struct SkillSearchArgs {
    /// Keywords, `owner/repo`, URL, local directory, `.zip`, or `mcp.json`.
    pub target: String,
    /// Candidate kind filter (`skill`, `mcp`, `plugin`, `all`).
    #[arg(long)]
    pub kind: Option<String>,
    /// Save a deterministic SHA-256 rug-pull pin snapshot to this file.
    #[arg(long)]
    pub pin: Option<PathBuf>,
    /// Verify a local skill/MCP target against a previously saved pin snapshot.
    #[arg(long)]
    pub verify_pin: Option<PathBuf>,
    /// Maximum ranked discovery candidates.
    #[arg(long, default_value_t = 10)]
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

/// Deprecated MCP tool mode CLI option (MCP serves `bs_run` unconditionally).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum McpModeArg {
    /// Deprecated alias; server exposes unified `bs_run`.
    Lean,
    /// Deprecated alias; server exposes unified `bs_run`.
    Discover,
    /// Deprecated alias; server exposes unified `bs_run`.
    Full,
    /// Deprecated alias; server exposes unified `bs_run`.
    Custom,
}

/// Deprecated persistent `bs config --mode` CLI option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ConfigMcpModeArg {
    /// Minimal 2-tool legacy profile (`search` and `fetch`).
    Lean,
    /// Full legacy profile (all tools).
    Full,
    /// Custom legacy tool subset.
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

/// Supported MCP/plugin host clients for `bs install`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum McpClientArg {
    /// Antigravity full plugin (`~/.gemini/config/plugins/beast-search/`).
    Antigravity,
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
    /// Google Gemini CLI.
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
            McpClientArg::Antigravity => Self::Antigravity,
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
    let compact_opts = CompactOptions {
        text_only: cli.text_only,
        max_chars: cli.max_chars,
        budget_tokens: cli.budget_tokens,
        keep_urls: true,
    };
    let as_json = command_uses_json(&cli.command);
    crate::resolve::set_suppress_resolved_banners(as_json || cli.quiet);
    crate::tui::set_no_color(cli.no_color);
    let text_only = cli.text_only;
    let max_chars = cli.max_chars;
    let budget_tokens = cli.budget_tokens;
    let res = CLI_COMPACT
        .scope(compact_opts, async move {
            dispatch_inner(cli.command, text_only, max_chars, budget_tokens).await
        })
        .await;
    if let Err(ref err) = res
        && as_json
    {
        println!("{}", format_cli_error(err, true));
    }
    res
}

fn command_uses_json(command: &Commands) -> bool {
    match command {
        Commands::Search { json, .. }
        | Commands::SearchBatch { json, .. }
        | Commands::Map { json, .. }
        | Commands::Intent { json, .. }
        | Commands::Patents { json, .. }
        | Commands::X { json, .. }
        | Commands::Linkedin { json, .. }
        | Commands::Insta { json, .. }
        | Commands::Tiktok { json, .. }
        | Commands::Facebook { json, .. }
        | Commands::Batch { json, .. }
        | Commands::Communities { json, .. }
        | Commands::Sponsors { json, .. }
        | Commands::Investors { json, .. }
        | Commands::Visas { json, .. }
        | Commands::Prospects { json, .. }
        | Commands::Legal { json, .. }
        | Commands::SiteCheck { json, .. }
        | Commands::Safety { json, .. }
        | Commands::Status { json }
        | Commands::Markets { json, .. } => *json,
        Commands::Hook { .. } => true,
        Commands::Auth { command } => match command {
            AuthCommands::Status { json, .. }
            | AuthCommands::Set { json, .. }
            | AuthCommands::Remove { json, .. }
            | AuthCommands::Verify { json, .. } => *json,
        },
        Commands::Analytics { command } => match command {
            AnalyticsCommands::Record { json, .. }
            | AnalyticsCommands::Query { json, .. }
            | AnalyticsCommands::Summary { json, .. }
            | AnalyticsCommands::Prune { json, .. } => *json,
        },
        Commands::Sources { command } => match command.as_ref() {
            SourcesCommands::Verify { json, .. }
            | SourcesCommands::Sync { json, .. }
            | SourcesCommands::List { json }
            | SourcesCommands::Test { json, .. }
            | SourcesCommands::Remove { json, .. }
            | SourcesCommands::Catalog { json, .. }
            | SourcesCommands::Import { json, .. }
            | SourcesCommands::ImportJson { json, .. }
            | SourcesCommands::ImportOpenapi { json, .. } => *json,
            SourcesCommands::Add(args) => args.json,
            SourcesCommands::Other(args) => args.iter().any(|a| a == "--json"),
        },
        Commands::Fetch(a) => a.json,
        Commands::Crawl(a) => a.json,
        Commands::Bench(a) => a.json,
        Commands::News(a) => a.json,
        Commands::Reddit(a) => a.json,
        Commands::Youtube(a) => a.json,
        Commands::Doomscroll(a) => a.json,
        Commands::Media(a) => a.json,
        Commands::Papers(a) => a.json,
        Commands::Startups(a) => a.json,
        Commands::Maps(a) => a.json,
        Commands::Git(a) => a.json,
        Commands::Design(a) => a.json,
        Commands::Audit(a) => a.json || a.format.eq_ignore_ascii_case("sarif"),
        Commands::Local(a) => a.json,
        Commands::Jobs(a) => a.json,
        Commands::Research(a) => a.json,
        Commands::Docs(a) => a.json,
        Commands::Dataset(a) => a.json,
        Commands::Pkg(a) => a.json,
        Commands::Osint(a) => a.json,
        Commands::Vuln(a) => a.json || a.format.eq_ignore_ascii_case("sarif"),
        Commands::Books(a) => a.json,
        Commands::Music(a) => a.json,
        Commands::Shop(a) => a.json,
        Commands::Deals(a) => a.json,
        Commands::Ui(a) => a.json,
        Commands::Fonts(a) => a.json,
        Commands::Colors(a) => a.json,
        Commands::Apis(a) => a.json,
        Commands::Free(a) => a.json,
        Commands::SkillSearch(a) | Commands::McpSearch(a) => a.json,
        Commands::Academia(a) => match &a.action {
            AcademiaAction::Uni { json, .. }
            | AcademiaAction::Scholarships { json, .. }
            | AcademiaAction::Tests { json, .. }
            | AcademiaAction::Visa { json, .. }
            | AcademiaAction::Exchanges { json, .. } => *json,
        },
        Commands::Watch { action } => match action {
            WatchAction::Price { json, .. }
            | WatchAction::Page { json, .. }
            | WatchAction::Status { json, .. } => *json,
        },
        Commands::Extract(a) => a.json,
        Commands::Config(a) => a.json,
        Commands::Update { json, .. } => *json,
        Commands::Mcp(_)
        | Commands::InstallMcp { .. }
        | Commands::Uninstall { .. }
        | Commands::Shell => false,
    }
}

async fn dispatch_inner(
    command: Commands,
    global_text_only: bool,
    global_max_chars: Option<usize>,
    global_budget_tokens: Option<usize>,
) -> Result<()> {
    match command {
        Commands::Search {
            query,
            limit,
            engines,
            wrap_untrusted,
            json,
        } => {
            let norm = crate::normalize::normalize_query(&query);
            if let Some(ref eng) = engines {
                let parsed = crate::bench::parse_engines_csv(eng);
                if parsed.is_empty() {
                    let hint = format!(
                        "Valid engines: {}.",
                        bs_search::engines::KNOWN_ENGINE_NAMES.join(", ")
                    );
                    let env = bs_core::error_envelope::ErrorEnvelope::new(
                        "INVALID_ENGINE",
                        format!("Empty --engines value '{eng}'"),
                        false,
                        hint,
                    )
                    .with_field("engines")
                    .with_retry_example(
                        "bs search \"rust\" --engines duckduckgo,wikipedia,stackexchange --json",
                    )
                    .with_exit_code(2);
                    return Err(BeastError::Config(env.to_json_string()));
                }
                Box::pin(run_search_with_engines(
                    &norm.normalized,
                    limit,
                    &parsed,
                    json,
                    wrap_untrusted,
                ))
                .await
            } else {
                Box::pin(run_search(&norm.normalized, limit, json, wrap_untrusted)).await
            }
        }
        Commands::SearchBatch {
            queries,
            limit,
            json,
        } => Box::pin(run_search_batch(&queries, limit, json)).await,
        Commands::Fetch(args) => {
            let FetchArgs {
                url,
                format,
                css,
                preset,
                impersonate,
                no_fallbacks,
                no_challenges,
                timeout,
                raw,
                outline,
                no_links,
                wrap_untrusted,
                json,
            } = *args;
            Box::pin(run_fetch(
                &url,
                &format,
                css,
                preset,
                &impersonate,
                no_fallbacks,
                no_challenges,
                timeout,
                raw,
                outline,
                no_links,
                global_max_chars,
                json,
                wrap_untrusted,
            ))
            .await
        }
        Commands::Extract(args) => {
            Box::pin(run_extract(
                args.method,
                &args.url,
                args.out.as_deref(),
                args.css_selector,
                args.main_only,
                &args.headers,
                args.data,
                args.json_body,
                args.cookies,
                &args.impersonate,
                args.timeout,
                args.mode,
                args.sampling,
                args.jq,
                args.json,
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
                args.compact_schemas,
                args.wrap_untrusted,
                global_text_only,
                global_max_chars,
                global_budget_tokens,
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
            let exe = resolve_native_binary_path()?;
            if mode.is_some() || !tools.is_empty() {
                eprintln!(
                    "warn [install] --mode and --tools are deprecated and ignored (bs v0.5.0 registers unified bs_run)."
                );
            }
            let use_wizard = client.is_none()
                && !yes
                && !dry_run
                && std::io::stdin().is_terminal()
                && std::io::stdout().is_terminal();
            let reports = if use_wizard {
                run_install_mcp_interactive(&exe, McpModeArg::Lean)?
            } else if let Some(c) = client {
                install_mcp_configs_for_clients(
                    &[c.into()],
                    &exe,
                    McpModeArg::Lean,
                    &[],
                    dry_run,
                    None,
                    None,
                )?
            } else {
                install_mcp_configs(None, &exe, McpModeArg::Lean, dry_run, None, None)?
            };
            if reports.is_empty() {
                println!(
                    "No supported IDEs/clients auto-detected. Pass --client <name> to configure explicitly."
                );
            } else {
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
                if !dry_run {
                    println!(
                        "\nDone! Restart your IDE if needed to load the plugin.\nRun `bs --help` for all commands."
                    );
                }
            }
            Ok(())
        }
        Commands::Uninstall {
            clients,
            all,
            dry_run,
            yes,
        } => {
            let use_wizard = clients.is_empty()
                && !all
                && !yes
                && !dry_run
                && std::io::stdin().is_terminal()
                && std::io::stdout().is_terminal();
            let reports = if use_wizard {
                run_uninstall_interactive(dry_run)?
            } else {
                let targets = if !clients.is_empty() {
                    parse_uninstall_client_args(&clients)?
                } else {
                    inspect_installed_beast_clients(None, None)?
                        .into_iter()
                        .filter(|info| info.state != InstalledState::NotInstalled)
                        .map(|info| info.client)
                        .collect()
                };
                if targets.is_empty() {
                    Vec::new()
                } else {
                    uninstall_mcp_configs_for_clients(&targets, dry_run, None, None)?
                }
            };
            if reports.is_empty() {
                println!("Beast Search is not currently installed in any detected IDE/client.");
            } else {
                for report in &reports {
                    let tag = if report.modified {
                        "removed"
                    } else if report.removed && dry_run {
                        "dry-run"
                    } else {
                        "skipped"
                    };
                    println!(
                        "[{tag}] {} -> {} ({})",
                        report.client,
                        report.path.display(),
                        report.detail
                    );
                }
            }
            if !dry_run {
                println!("\n{}", binary_uninstall_instructions());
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
                json,
            } = *args;
            let mut eff_show = show;
            let eff_mode = mode.map(Into::into);
            let eff_tools = tools;
            let eff_roots = allow_local_roots;
            if let Some(act) = action.as_deref() {
                match act.trim().to_ascii_lowercase().as_str() {
                    "show" => eff_show = true,
                    "get" => {
                        let k = key.as_deref().ok_or_else(|| {
                            bs_core::error::BeastError::Config(
                                "usage: bs config get <key>".to_string(),
                            )
                        })?;
                        println!("{}", config_get(k)?);
                        return Ok(());
                    }
                    "list" => {
                        let pairs = config_list()?;
                        println!("{}", crate::config::format_config_list(&pairs, json));
                        return Ok(());
                    }
                    "reset" => {
                        let (p, _) = config_reset()?;
                        println!("reset {}", p.display());
                        return Ok(());
                    }
                    "set" => {
                        let k = key.as_deref().ok_or_else(|| {
                            bs_core::error::BeastError::Config(
                                "usage: bs config set <key> <value>".to_string(),
                            )
                        })?;
                        let v = value.as_deref().ok_or_else(|| {
                            bs_core::error::BeastError::Config(format!(
                                "missing value for config key '{k}'"
                            ))
                        })?;
                        let p = config_set_verified(k, v).await?;
                        println!("updated {k} in {}", p.display());
                        return Ok(());
                    }
                    "sources" => {
                        let sub = key.as_deref().unwrap_or("list").trim().to_ascii_lowercase();
                        match sub.as_str() {
                            "list" => return run_sources_list(),
                            "init" => {
                                let name = value.as_deref().ok_or_else(|| {
                                    bs_core::error::BeastError::Config(
                                        "usage: bs config sources init <name>".to_string(),
                                    )
                                })?;
                                let _ = run_sources_init(name)?;
                                return Ok(());
                            }
                            "validate" => return run_sources_validate(value.as_deref()),
                            "import-opml" | "import_opml" => {
                                let f = value.as_deref().ok_or_else(|| {
                                    bs_core::error::BeastError::Config(
                                        "usage: bs config sources import-opml <file>".to_string(),
                                    )
                                })?;
                                return run_sources_import_opml(std::path::Path::new(f));
                            }
                            "export-opml" | "export_opml" => {
                                let f = value.as_deref().ok_or_else(|| {
                                    bs_core::error::BeastError::Config(
                                        "usage: bs config sources export-opml <file>".to_string(),
                                    )
                                })?;
                                return run_sources_export_opml(std::path::Path::new(f));
                            }
                            other => {
                                let hint = crate::input_heal::format_invalid_value_hint(
                                    "sources action",
                                    other,
                                    &["list", "init", "validate", "import-opml", "export-opml"],
                                    &[],
                                    "bs config sources",
                                    "bs config sources list",
                                );
                                return Err(bs_core::error::BeastError::Config(hint));
                            }
                        }
                    }
                    other => {
                        let hint = suggest_closest(
                            other,
                            &["show", "get", "set", "list", "reset", "sources"],
                            2,
                        )
                        .map(|s| format!("; did you mean '{s}'?"))
                        .unwrap_or_default();
                        return Err(bs_core::error::BeastError::Config(format!(
                            "unknown config action '{other}' (expected show, get, set, list, reset, or sources){hint}"
                        )));
                    }
                }
            }
            run_config(eff_mode, eff_tools, eff_roots, eff_show, reset, json)
        }
        Commands::Sources { command } => match *command {
            SourcesCommands::Verify {
                dir,
                manifest,
                json,
            } => run_sources_verify(dir.as_deref(), manifest.as_deref(), json),
            SourcesCommands::Sync {
                dir,
                manifest,
                cache_dir,
                offline,
                dry_run,
                json,
            } => {
                run_sources_sync(
                    dir.as_deref(),
                    manifest.as_deref(),
                    cache_dir.as_deref(),
                    offline,
                    dry_run,
                    json,
                )
                .await
            }
            SourcesCommands::Add(args) => {
                let SourcesAddArgs {
                    id,
                    name,
                    domain,
                    url,
                    query_url,
                    method,
                    body_template,
                    content_type,
                    auth,
                    header_name,
                    param_name,
                    auth_ref,
                    api_key_env,
                    format,
                    jq,
                    css_selector,
                    json,
                } = *args;
                let parsed_method = match method.trim().to_ascii_lowercase().as_str() {
                    "get" => bs_core::overlay::CustomSourceMethod::Get,
                    "post" => bs_core::overlay::CustomSourceMethod::Post,
                    other => {
                        return Err(BeastError::Config(
                            crate::input_heal::format_invalid_value_hint(
                                "--method",
                                other,
                                &["get", "post"],
                                &[],
                                "bs sources add",
                                "bs sources add my-api --url https://example.com/feed.xml --method get",
                            ),
                        ));
                    }
                };
                let parsed_auth = match auth.trim().to_ascii_lowercase().as_str() {
                    "none" => bs_core::overlay::CustomSourceAuthMode::None,
                    "bearer" => bs_core::overlay::CustomSourceAuthMode::Bearer,
                    "header" => bs_core::overlay::CustomSourceAuthMode::Header,
                    "basic" => bs_core::overlay::CustomSourceAuthMode::Basic,
                    "query_param" | "query-param" | "query" => {
                        bs_core::overlay::CustomSourceAuthMode::QueryParam
                    }
                    "cookie" => bs_core::overlay::CustomSourceAuthMode::Cookie,
                    "api_key_body" => bs_core::overlay::CustomSourceAuthMode::ApiKeyBody,
                    "api_key_path" => bs_core::overlay::CustomSourceAuthMode::ApiKeyPath,
                    other => {
                        return Err(BeastError::Config(
                            crate::input_heal::format_invalid_value_hint(
                                "--auth",
                                other,
                                &[
                                    "none",
                                    "bearer",
                                    "header",
                                    "basic",
                                    "query_param",
                                    "cookie",
                                    "api_key_body",
                                    "api_key_path",
                                ],
                                &[],
                                "bs sources add",
                                "bs sources add my-api --url https://example.com/api --auth bearer --api-key-env MY_API_KEY",
                            ),
                        ));
                    }
                };
                let parsed_format = match format.trim().to_ascii_lowercase().as_str() {
                    "auto" => bs_core::overlay::CustomSourceFormat::Auto,
                    "json" => bs_core::overlay::CustomSourceFormat::Json,
                    "rss" => bs_core::overlay::CustomSourceFormat::Rss,
                    "atom" => bs_core::overlay::CustomSourceFormat::Atom,
                    "html" => bs_core::overlay::CustomSourceFormat::Html,
                    "text" | "txt" => bs_core::overlay::CustomSourceFormat::Text,
                    other => {
                        return Err(BeastError::Config(
                            crate::input_heal::format_invalid_value_hint(
                                "--format",
                                other,
                                &["auto", "json", "rss", "atom", "html", "text"],
                                &[],
                                "bs sources add",
                                "bs sources add my-api --url https://example.com/feed.xml --format auto",
                            ),
                        ));
                    }
                };
                let spec = bs_core::overlay::CustomSourceSpec {
                    id,
                    name,
                    domain,
                    url,
                    query_url,
                    method: parsed_method,
                    body_template,
                    content_type,
                    headers: std::collections::HashMap::new(),
                    auth: parsed_auth,
                    header_name,
                    param_name,
                    auth_ref,
                    api_key_env,
                    format: parsed_format,
                    jq,
                    css_selector,
                    enabled: Some(true),
                };
                run_sources_add(spec, json)
            }
            SourcesCommands::List { json } => run_sources_custom_list(json),
            SourcesCommands::Test {
                id,
                query,
                limit,
                json,
            } => run_sources_test(&id, query.as_deref(), limit, json).await,
            SourcesCommands::Remove { id, json } => run_sources_remove(&id, json),
            SourcesCommands::Catalog {
                query,
                category,
                catalog,
                json,
            } => {
                run_sources_catalog(
                    query.as_deref(),
                    category.as_deref(),
                    catalog.as_deref(),
                    json,
                )
                .await
            }
            SourcesCommands::Import {
                preset_id,
                id_override,
                replace,
                json,
            } => run_sources_import(&preset_id, id_override.as_deref(), replace, json).await,
            SourcesCommands::ImportJson {
                input,
                id_override,
                replace,
                json,
            } => run_sources_import_json(&input, id_override.as_deref(), replace, json),
            SourcesCommands::ImportOpenapi {
                input,
                operation,
                id_override,
                replace,
                json,
            } => run_sources_import_openapi(
                &input,
                &operation,
                id_override.as_deref(),
                replace,
                json,
            ),
            SourcesCommands::Other(args) => {
                let bad = args.first().map(String::as_str).unwrap_or("");
                let env = unknown_sources_subcommand_envelope(bad);
                Err(BeastError::Config(env.to_json_string()))
            }
        },
        Commands::Bench(args) => {
            let BenchArgs {
                bots,
                search,
                smoke,
                bots_file,
                limit,
                concurrency,
                delay_ms,
                cooldown_aware,
                max_queries,
                engines,
                record_dir,
                replay_dir,
                json,
            } = *args;
            if smoke {
                return crate::bench::run_smoke(limit, json).await;
            }
            let engine_filter = engines
                .as_deref()
                .map(crate::bench::parse_engines_csv)
                .filter(|v| !v.is_empty());
            status_line(
                json,
                "bench",
                &format!(
                    "running benchmarks (bots={}, search={}, delay_ms={delay_ms}, cooldown_aware={cooldown_aware}, replay={})...",
                    bots || !search,
                    search || !bots,
                    replay_dir.is_some()
                ),
            );
            run_bench(BenchOptions {
                bots: bots || !search,
                search: search || !bots,
                bots_file,
                limit,
                concurrency: concurrency.max(1),
                json,
                delay_ms,
                cooldown_aware,
                max_queries,
                engines: engine_filter,
                record_dir,
                replay_dir,
            })
            .await
        }
        Commands::Update {
            check,
            version,
            json,
        } => run_update(check, version, json).await,
        Commands::Shell => Box::pin(run_repl()).await,
        Commands::Status { json } => run_status(json),
        Commands::Markets {
            query,
            country,
            category,
            limit,
            offline,
            json,
        } => run_markets(query, country, category, limit, offline, json),
        Commands::Hook { event, ide } => {
            let _ = crate::hook::run_hook_stdio(&event, &ide);
            Ok(())
        }
        Commands::Auth { command } => match command {
            AuthCommands::Status { platform, json } => {
                crate::auth_cli::run_auth_status(platform, json)
            }
            AuthCommands::Set {
                platform,
                accept_tos,
                allow_plaintext_auth_file,
                stdin,
                from_env,
                json,
            } => crate::auth_cli::run_auth_set(
                platform,
                accept_tos,
                allow_plaintext_auth_file,
                stdin,
                from_env,
                json,
            ),
            AuthCommands::Remove { platform, json } => {
                crate::auth_cli::run_auth_remove(platform, json)
            }
            AuthCommands::Verify { platform, json } => {
                crate::auth_cli::run_auth_verify(platform, json)
            }
        },
        Commands::Analytics { command } => {
            let (spool, action, as_json) = match command {
                AnalyticsCommands::Record {
                    event,
                    domain,
                    detail,
                    spool,
                    json,
                } => (
                    spool,
                    crate::analytics_cli::AnalyticsAction::Record {
                        event,
                        domain,
                        detail,
                    },
                    json,
                ),
                AnalyticsCommands::Query {
                    event,
                    domain,
                    since,
                    limit,
                    spool,
                    json,
                } => (
                    spool,
                    crate::analytics_cli::AnalyticsAction::Query {
                        event,
                        domain,
                        since_epoch_s: since,
                        limit,
                    },
                    json,
                ),
                AnalyticsCommands::Summary { since, spool, json } => (
                    spool,
                    crate::analytics_cli::AnalyticsAction::Summary {
                        since_epoch_s: since,
                    },
                    json,
                ),
                AnalyticsCommands::Prune {
                    older_than_secs,
                    spool,
                    json,
                } => (
                    spool,
                    crate::analytics_cli::AnalyticsAction::Prune { older_than_secs },
                    json,
                ),
            };
            let spool_path =
                spool.unwrap_or_else(crate::analytics_cli::default_analytics_spool_path);
            let payload = crate::analytics_cli::run_analytics_action(&spool_path, action)?;
            let summary = serde_json::to_string_pretty(&payload).unwrap_or_default();
            crate::wire::print_json_or_pretty(&payload, as_json, &summary);
            Ok(())
        }
        Commands::News(args) => {
            Box::pin(run_news_with_recency(
                args.query,
                args.sources,
                args.feed_urls,
                args.country,
                args.topic,
                args.currency,
                args.impact,
                args.local,
                args.window,
                args.days,
                args.since,
                args.until,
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
                global_text_only,
                args.sort,
                args.time,
                args.limit,
                args.oauth_token,
                auth,
                args.json,
            ))
            .await
        }
        Commands::Youtube(args) => {
            let YoutubeArgs {
                query,
                transcript,
                rss,
                list_tracks,
                stt_sidecar,
                media_sidecar,
                lang,
                quote,
                limit,
                json,
            } = *args;
            if media_sidecar {
                let version = std::process::Command::new("media-sidecar")
                    .arg("--version")
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
                let available = version.is_some();
                if let Some(ref ver) = version {
                    let payload = serde_json::json!({
                        "media_sidecar": "available",
                        "version": ver,
                        "query": query,
                        "bundled": false,
                    });
                    if json {
                        println!("{payload}");
                    } else {
                        println!("media sidecar available (v{ver}) for target: {query}");
                    }
                    return Ok(());
                }
                // Fall back to native zero-key bs-social YouTube pipeline when media sidecar is absent.
                eprintln!(
                    "note: external media sidecar binary not found on PATH; falling back to native bs-social YouTube"
                );
                let _ = available;
            }
            Box::pin(run_youtube(
                query,
                transcript,
                rss,
                list_tracks,
                stt_sidecar,
                lang,
                quote,
                limit,
                json,
            ))
            .await
        }
        Commands::Doomscroll(args) => {
            let DoomscrollArgs {
                topic,
                platforms,
                limit,
                cookie_file,
                cdp_url,
                json,
            } = *args;
            let auth = build_auth_fallback(cookie_file.as_deref(), cdp_url)?;
            Box::pin(run_doomscroll_with_auth(
                topic,
                platforms,
                limit,
                auth,
                global_text_only,
                json,
            ))
            .await
        }
        Commands::Intent {
            topic,
            kind,
            days,
            limit,
            json,
        } => {
            Box::pin(run_intent(
                topic,
                kind,
                Some(days),
                limit,
                global_text_only,
                json,
            ))
            .await
        }
        Commands::Media(args) => {
            Box::pin(run_media(
                args.query,
                args.kind,
                args.sources,
                args.license,
                args.category,
                args.limit,
                global_text_only,
                args.json,
            ))
            .await
        }
        Commands::Papers(args) => {
            let PapersArgs {
                query,
                sources,
                extract,
                download,
                limit,
                json,
            } = *args;
            let norm = crate::normalize::normalize_query(&query);
            let mut eff_sources = sources;
            if eff_sources.is_empty()
                && let Some(h) = norm.hints.as_ref()
            {
                for s in &h.source_hints {
                    if matches!(
                        s.as_str(),
                        "arxiv" | "openalex" | "semanticscholar" | "europepmc"
                    ) {
                        eff_sources.push(s.clone());
                    }
                }
            }
            Box::pin(run_papers_with_opts(
                norm.normalized,
                eff_sources,
                limit,
                extract,
                download,
                json,
            ))
            .await
        }
        Commands::Patents { query, limit, json } => Box::pin(run_patents(query, limit, json)).await,
        Commands::Startups(args) => {
            let StartupsArgs {
                query,
                mode,
                batch,
                country,
                program_type,
                open_only,
                equity_free,
                ics,
                limit,
                json,
            } = *args;
            Box::pin(run_startups_with_opts(
                query,
                mode,
                batch,
                country,
                program_type,
                open_only,
                equity_free,
                ics,
                limit,
                json,
            ))
            .await
        }
        Commands::Maps(args) => {
            let auth = build_auth_fallback(args.cookie_file.as_deref(), args.cdp_url)?;
            let overpass_ql = if args.overpass_ql.is_some() {
                args.overpass_ql
            } else if let Some(ref p) = args.preset {
                let preset = bs_social::MapPreset::parse(p).ok_or_else(|| {
                    bs_core::error::BeastError::Config(format!(
                        "invalid --preset '{p}' for bs maps (expected events-venues, events-vendors, or transit)"
                    ))
                })?;
                Some(format!("preset:{}", preset.as_str()))
            } else {
                None
            };
            Box::pin(run_maps_with_auth(
                args.query,
                args.osm,
                args.google,
                overpass_ql,
                args.limit,
                args.city,
                args.lat,
                args.lon,
                args.missing_website,
                auth,
                args.json,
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
                global_text_only,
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
                global_text_only,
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
                global_text_only,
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
                global_text_only,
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
                global_text_only,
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
                arch,
                advise,
                anatomy,
                reverse,
                history,
                no_redact,
                search,
                awesome,
                branch,
                subpath,
                since,
                author,
                limit,
                json,
            } = *args;
            if target.eq_ignore_ascii_case("help") && target_arg.is_none() {
                let mut cmd = Cli::command();
                if let Some(sub) = cmd.find_subcommand_mut("git") {
                    let _ = sub.print_help();
                    println!();
                }
                return Ok(());
            }
            if anatomy {
                let path = std::path::Path::new(&target);
                let digest = if path.exists() {
                    let mut req = bs_dev::git::RepoIngestRequest::new(&target);
                    req.no_redact = no_redact;
                    bs_dev::git::ingest_local_dir(&req).map_err(|e| {
                        bs_core::BeastError::ExtractionFailed(format!(
                            "git --anatomy ingest failed: {e}"
                        ))
                    })?
                } else {
                    let svc = crate::wire::build_services(false)?;
                    let dev = bs_dev::DevService::new(svc.fetcher);
                    let mut req = bs_dev::git::RepoIngestRequest::new(&target);
                    req.no_redact = no_redact;
                    dev.ingest_repo(&req).await.map_err(|e| {
                        bs_core::BeastError::ExtractionFailed(format!(
                            "git --anatomy ingest failed: {e}"
                        ))
                    })?
                };
                let report = bs_dev::git::build_repo_anatomy(&digest, 4_000);
                if json {
                    crate::wire::print_json_or_pretty(&report, true, "");
                } else {
                    println!(
                        "Anatomy for {}: {} files, {} edges (est. {} tokens saved)",
                        target,
                        report.files.len(),
                        report.dependency_edges.len(),
                        report.savings.estimated_tokens_saved
                    );
                }
                return Ok(());
            }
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
                arch,
                global_budget_tokens,
                advise,
                no_redact,
                eff_search,
                awesome,
                branch,
                subpath,
                since,
                author,
                limit,
                json,
                reverse,
                history,
            ))
            .await
        }
        Commands::Design(args) => {
            let DesignArgs {
                url,
                cdp_url,
                width,
                height,
                lint,
                export,
                patterns,
                breakpoints,
                grade,
                json,
            } = *args;
            Box::pin(run_design(
                url,
                cdp_url,
                width,
                height,
                lint,
                export,
                patterns,
                breakpoints,
                grade,
                json,
            ))
            .await
        }
        Commands::Audit(args) => {
            let AuditArgs {
                url,
                keywords,
                a11y,
                cro,
                format,
                max_graph_pages,
                graph_db,
                json,
            } = *args;
            Box::pin(run_audit(
                url,
                keywords,
                a11y,
                cro,
                format,
                max_graph_pages,
                graph_db,
                json,
            ))
            .await
        }
        Commands::Local(args) => {
            let LocalArgs {
                query,
                sessions,
                allow_local_roots,
                watch,
                props,
                all_drives,
                list_archive,
                duplicates,
                scan,
                check_scanners,
                git_status,
                ext,
                min_size,
                max_size,
                mime,
                snapshot,
                from_snapshot,
                mode,
                limit,
                json,
            } = *args;
            Box::pin(run_local(
                query,
                sessions,
                allow_local_roots,
                watch,
                mode,
                limit,
                props,
                all_drives,
                list_archive,
                duplicates,
                scan,
                check_scanners,
                git_status,
                ext,
                min_size,
                max_size,
                mime,
                snapshot,
                from_snapshot,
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
            if args.analyze {
                crate::wire_ext::validate_jobs_filters(
                    args.country.as_deref(),
                    args.region.as_deref(),
                )?;
                if args.limit == 0 {
                    let analytics = bs_jobs::analyze_jobs(&[]);
                    if args.json {
                        crate::wire::print_json_or_pretty(&analytics, true, "");
                    } else {
                        println!("Jobs analysis: 0 jobs analyzed, 0 top skills");
                    }
                    return Ok(());
                }
                let svc = crate::wire::build_services(false)?;
                let jobs = bs_jobs::JobService::with_search_provider(svc.fetcher, svc.search);
                let q_text = args.query.clone().unwrap_or_default();
                let mut jq = bs_jobs::JobQuery::new(q_text);
                if let Some(c) = args.company.clone() {
                    jq.companies = vec![c];
                    jq.tiers = bs_jobs::TierMask::ats_only();
                } else if args.ats_only {
                    jq.tiers = bs_jobs::TierMask::ats_only();
                } else if args.feeds_only {
                    jq.tiers = bs_jobs::TierMask {
                        ats: false,
                        feeds: true,
                        dorks: false,
                    };
                }
                if let Some(c) = args.country.clone() {
                    jq.country = Some(c);
                }
                if let Some(r) = args.region.clone() {
                    jq.region = Some(r);
                }
                jq.remote_only = args.remote;
                jq.limit = args.limit.clamp(1, 100);
                let resp = jobs.search(jq).await.map_err(|e| {
                    bs_core::BeastError::ExtractionFailed(format!("jobs --analyze failed: {e}"))
                })?;
                let analytics = bs_jobs::analyze_jobs(&resp.jobs);
                if args.json {
                    crate::wire::print_json_or_pretty(&analytics, true, "");
                } else {
                    println!(
                        "Jobs analysis: {} jobs analyzed, {} top skills",
                        analytics.total_jobs,
                        analytics.top_skills.len()
                    );
                    for (skill, count) in analytics.top_skills.iter().take(10) {
                        println!("  - {skill}: {count}");
                    }
                }
                return Ok(());
            }
            let norm_query = args
                .query
                .map(|q| crate::normalize::normalize_query(&q).normalized);
            Box::pin(run_jobs(
                norm_query,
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
            let norm = crate::normalize::normalize_query(&args.query);
            Box::pin(run_research(
                norm.normalized,
                args.depth,
                global_budget_tokens.unwrap_or(8_000),
                args.per_domain,
                args.no_academic,
                args.category,
                args.country,
                args.window,
                args.from,
                args.to,
                args.ago,
                args.span,
                args.json,
            ))
            .await
        }
        Commands::Docs(args) => {
            let norm_query = args
                .query
                .map(|q| crate::normalize::normalize_query(&q).normalized);
            Box::pin(run_docs(
                args.target,
                norm_query,
                args.version,
                args.ecosystem,
                args.llms,
                args.diff,
                args.stackoverflow,
                args.limit,
                args.json,
            ))
            .await
        }
        Commands::Dataset(args) => {
            if args.preview {
                let parsed_sources = crate::wire_ext::parse_dataset_sources_checked(&args.sources)?;
                if args.limit == 0 {
                    let payload = serde_json::json!({
                        "mode": "preview",
                        "query": args.query,
                        "count": 0,
                        "previews": [],
                    });
                    if args.json {
                        crate::wire::print_json_or_pretty(&payload, true, "");
                    } else {
                        println!("Dataset preview (0 entries for '{}'):", args.query);
                    }
                    return Ok(());
                }
                let svc = crate::wire::build_services(false)?;
                let mut req = bs_dev::dataset::DatasetSearchRequest::new(&args.query);
                if !parsed_sources.is_empty() {
                    req.sources = parsed_sources;
                }
                req.limit_per_source = args.limit.clamp(1, 25);
                let res = bs_dev::dataset::search_datasets(svc.fetcher.as_ref(), &req).await?;
                let qcfg = bs_dev::dataset::quality::QualityConfig::default();
                let previews: Vec<serde_json::Value> = res
                    .entries
                    .iter()
                    .take(args.limit.min(10))
                    .map(|e| {
                        let sample = if e.description.trim().is_empty() {
                            e.title.as_str()
                        } else {
                            e.description.as_str()
                        };
                        let quality = bs_dev::dataset::quality::score_text(sample, &qcfg);
                        serde_json::json!({
                            "source": e.source,
                            "title": e.title,
                            "url": e.url,
                            "quality_score": quality.score,
                            "quality_passed": quality.passed,
                            "line_count": quality.line_count,
                        })
                    })
                    .collect();
                let payload = serde_json::json!({
                    "mode": "preview",
                    "query": args.query,
                    "count": previews.len(),
                    "previews": previews,
                });
                if args.json {
                    crate::wire::print_json_or_pretty(&payload, true, "");
                } else {
                    println!(
                        "Dataset preview ({} entries for '{}'):",
                        previews.len(),
                        args.query
                    );
                    for (i, p) in previews.iter().enumerate() {
                        println!(
                            "  {}. {} (quality={:.2})",
                            i + 1,
                            p["title"].as_str().unwrap_or(""),
                            p["quality_score"].as_f64().unwrap_or(0.0)
                        );
                    }
                }
                return Ok(());
            }
            Box::pin(run_dataset(args.query, args.sources, args.limit, args.json)).await
        }
        Commands::Pkg(args) => {
            Box::pin(run_pkg(
                args.name,
                args.ecosystem,
                args.manifest,
                args.latest,
                args.check_manifest,
                args.upgrade_plan,
                args.advisories,
                args.sbom,
                args.policy,
                args.allow_copyleft,
                args.lint_actions,
                args.json,
            ))
            .await
        }
        Commands::SiteCheck { url, checks, json } => {
            use bs_core::Fetcher as _;
            use bs_core::traits::HttpMethod;
            use bs_osint::sec::site_check::{
                DnsPosture, SiteCheckReport, build_doh_url, build_site_check_advisories,
                evaluate_security_headers, parse_doh_response, parse_urlhaus_response,
                urlhaus_lookup_url,
            };
            use std::collections::BTreeMap;

            let (checked_url, parsed_url) = normalize_and_validate_public_site_url(&url, "url")?;
            let domain = parsed_url.host.to_ascii_lowercase();

            let checks: Vec<String> = checks
                .map(|arr| {
                    arr.into_iter()
                        .map(|s| s.trim().to_ascii_lowercase())
                        .collect()
                })
                .unwrap_or_else(|| {
                    vec![
                        "headers".to_string(),
                        "dns".to_string(),
                        "reputation".to_string(),
                    ]
                });

            const ALLOWED_CHECKS: &[&str] = &["headers", "tls", "dns", "reputation"];
            for c in &checks {
                if !ALLOWED_CHECKS.contains(&c.as_str()) {
                    return Err(bs_core::BeastError::Config(format!(
                        "invalid --checks value '{c}' (allowed: headers, tls, dns, reputation)"
                    )));
                }
            }

            let want_headers = checks.iter().any(|c| c == "headers");
            let want_tls = checks.iter().any(|c| c == "tls");
            let want_dns = checks.iter().any(|c| c == "dns");
            let want_rep = checks.iter().any(|c| c == "reputation");

            let svc = crate::wire::build_services(false)?;
            let mut warnings: Vec<String> = Vec::new();
            if want_tls {
                warnings.push(
                    "tls: check is not implemented in CLI site-check (returns null)".to_string(),
                );
            }

            let (hdr_res, dns_res, rep_res) = tokio::join!(
                async {
                    if !want_headers {
                        return None;
                    }
                    let mut req = bs_core::FetchRequest::get(&checked_url);
                    req.allow_fallbacks = false;
                    req.solve_challenges = false;
                    req.timeout_ms = 12_000;
                    Some(svc.fetcher.fetch(req).await)
                },
                async {
                    if !want_dns {
                        return None;
                    }
                    let mx_url = build_doh_url(&domain, "MX");
                    let txt_url = build_doh_url(&domain, "TXT");
                    let dmarc_name = format!("_dmarc.{domain}");
                    let dmarc_url = build_doh_url(&dmarc_name, "TXT");
                    let make_req = |u: String| {
                        let mut r = bs_core::FetchRequest::get(u);
                        r.impersonate = bs_core::traits::ImpersonateProfile::None;
                        r.stealthy_headers = false;
                        r.allow_fallbacks = false;
                        r.solve_challenges = false;
                        r.timeout_ms = 8_000;
                        r.headers
                            .push(("Accept".to_string(), "application/dns-json".to_string()));
                        r
                    };
                    let (mx_r, txt_r, dmarc_r) = tokio::join!(
                        svc.fetcher.fetch(make_req(mx_url)),
                        svc.fetcher.fetch(make_req(txt_url)),
                        svc.fetcher.fetch(make_req(dmarc_url)),
                    );
                    Some((mx_r, txt_r, dmarc_r))
                },
                async {
                    if !want_rep {
                        return None;
                    }
                    let auth_key = std::env::var("BS_URLHAUS_AUTH_KEY")
                        .ok()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    let mut headers = Vec::new();
                    if let Some(key) = auth_key {
                        headers.push(("Auth-Key".to_string(), key));
                    }
                    let req = bs_core::FetchRequest {
                        url: urlhaus_lookup_url(),
                        method: HttpMethod::Post,
                        headers,
                        body: Some(format!("host={domain}").into_bytes()),
                        content_type: Some("application/x-www-form-urlencoded".to_string()),
                        allow_fallbacks: false,
                        solve_challenges: false,
                        timeout_ms: 8_000,
                        ..Default::default()
                    };
                    Some(svc.fetcher.fetch(req).await)
                }
            );

            let headers_map = match hdr_res {
                Some(Ok(resp)) => {
                    let mut m = BTreeMap::new();
                    for (k, v) in &resp.headers {
                        m.insert(k.to_ascii_lowercase(), v.clone());
                    }
                    m
                }
                Some(Err(e)) => {
                    warnings.push(format!("headers: {e}"));
                    BTreeMap::new()
                }
                None => BTreeMap::new(),
            };
            let headers_report = evaluate_security_headers(&headers_map);

            let dns_posture = dns_res.map(|(mx_r, txt_r, dmarc_r)| {
                let mut dnssec = false;
                let mut mx_records = Vec::new();
                let mut txt_records = Vec::new();
                let mut dmarc_records = Vec::new();
                if let Ok(r) = mx_r {
                    if let Ok(parsed) = parse_doh_response(&String::from_utf8_lossy(&r.body)) {
                        dnssec = dnssec || parsed.ad;
                        mx_records = parsed.answer.into_iter().map(|a| a.data).collect();
                    }
                } else if let Err(e) = mx_r {
                    warnings.push(format!("dns.mx: {e}"));
                }
                if let Ok(r) = txt_r {
                    if let Ok(parsed) = parse_doh_response(&String::from_utf8_lossy(&r.body)) {
                        dnssec = dnssec || parsed.ad;
                        txt_records = parsed.answer.into_iter().map(|a| a.data).collect();
                    }
                } else if let Err(e) = txt_r {
                    warnings.push(format!("dns.txt: {e}"));
                }
                if let Ok(r) = dmarc_r {
                    if let Ok(parsed) = parse_doh_response(&String::from_utf8_lossy(&r.body)) {
                        dmarc_records = parsed.answer.into_iter().map(|a| a.data).collect();
                    }
                } else if let Err(e) = dmarc_r {
                    warnings.push(format!("dns.dmarc: {e}"));
                }
                DnsPosture::from_doh_records(dnssec, mx_records, txt_records, dmarc_records)
            });

            let mut blocklists = Vec::new();
            let has_urlhaus_key = std::env::var("BS_URLHAUS_AUTH_KEY")
                .ok()
                .is_some_and(|s| !s.trim().is_empty());
            match rep_res {
                Some(Ok(resp)) if resp.status == 401 => {
                    if has_urlhaus_key {
                        warnings.push(
                            "reputation.urlhaus: HTTP 401 (check BS_URLHAUS_AUTH_KEY)".to_string(),
                        );
                    } else {
                        warnings.push(
                            "reputation.urlhaus: skipped (HTTP 401; set BS_URLHAUS_AUTH_KEY to enable)"
                                .to_string(),
                        );
                    }
                }
                Some(Ok(resp)) => {
                    let body = String::from_utf8_lossy(&resp.body);
                    blocklists.push(parse_urlhaus_response(&domain, &body));
                }
                Some(Err(e)) => {
                    let msg = e.to_string();
                    if msg.contains("401") && !has_urlhaus_key {
                        warnings.push(
                            "reputation.urlhaus: skipped (HTTP 401; set BS_URLHAUS_AUTH_KEY to enable)"
                                .to_string(),
                        );
                    } else {
                        warnings.push(format!("reputation.urlhaus: {msg}"));
                    }
                }
                None => {}
            }

            let advisories = build_site_check_advisories(
                &headers_report,
                None,
                dns_posture.as_ref(),
                &blocklists,
            );
            let report = SiteCheckReport {
                domain,
                checked_url,
                headers: headers_report,
                tls: None,
                dns: dns_posture,
                blocklists,
                advisories,
            };

            let payload = serde_json::json!({
                "tool": "site_check",
                "checks": checks,
                "report": report,
                "warnings": warnings,
            });
            if json {
                crate::wire::print_json_or_pretty(&payload, true, "");
            } else {
                println!(
                    "site-check {}: headers_grade={:?}, headers_score={}, dns={}, blocklists={}",
                    report.checked_url,
                    report.headers.grade,
                    report.headers.score,
                    if report.dns.is_some() {
                        "ok"
                    } else {
                        "skipped"
                    },
                    report.blocklists.len(),
                );
                for w in &warnings {
                    println!("  warning: {w}");
                }
            }
            Ok(())
        }
        Commands::Osint(args) => {
            if let Some(site) = args.site {
                let (url, _parsed) = normalize_and_validate_public_site_url(&site, "--site")?;
                let svc = crate::wire::build_services(false)?;
                use bs_core::Fetcher as _;
                let resp = svc.fetcher.fetch(bs_core::FetchRequest::get(&url)).await?;
                let mut hdrs = std::collections::BTreeMap::new();
                for (k, v) in &resp.headers {
                    hdrs.insert(k.to_ascii_lowercase(), v.clone());
                }
                let report = bs_osint::sec::site_check::evaluate_security_headers(&hdrs);
                let payload = serde_json::json!({
                    "mode": "site",
                    "site": site,
                    "url": url,
                    "status_code": resp.status,
                    "headers_report": report,
                });
                if args.json {
                    crate::wire::print_json_or_pretty(&payload, true, "");
                } else {
                    println!(
                        "hunter --site {} (HTTP {}): grade={:?}, score={}",
                        site, resp.status, report.grade, report.score
                    );
                }
                return Ok(());
            }
            let effective_limit = if args.ioc && args.limit.is_none() {
                Some(50)
            } else {
                args.limit
            };
            Box::pin(run_osint(
                args.target,
                args.handle,
                args.rdap,
                args.subdomains,
                args.tech,
                args.contact,
                args.ioc,
                args.ioc_window,
                args.ioc_type,
                args.check_url,
                args.check_ip,
                args.check_hash,
                effective_limit,
                args.full,
                args.json,
            ))
            .await
        }
        Commands::Vuln(args) => {
            let fmt = args.format.trim().to_ascii_lowercase();
            if !matches!(fmt.as_str(), "json" | "sarif") {
                return Err(bs_core::error::BeastError::Config(format!(
                    "invalid --format '{}' for bs vuln (expected json or sarif)",
                    args.format
                )));
            }
            let as_json = args.json || fmt == "sarif";
            if let Some(ref sbom_path) = args.sbom_file {
                if as_json {
                    let env = bs_core::error_envelope::ErrorEnvelope::new(
                        "UNSUPPORTED",
                        format!(
                            "bs vuln --sbom-file ({}) is not yet supported; query by CVE, GHSA, or OSV ID instead",
                            sbom_path.display()
                        ),
                        false,
                        "Use `bs vuln CVE-2024-3094 --json` or `bs pkg --manifest Cargo.toml` for dependency audits.",
                    )
                    .with_retry_example("bs vuln CVE-2024-3094 --json")
                    .with_exit_code(2);
                    return Err(bs_core::error::BeastError::Config(env.to_json_string()));
                }
                return Err(bs_core::error::BeastError::Config(format!(
                    "unsupported: --sbom-file '{}' is not yet supported; use `bs vuln <CVE|GHSA|OSV>` or `bs pkg --manifest <file>`",
                    sbom_path.display()
                )));
            }
            let raw_query = args
                .query
                .clone()
                .ok_or(bs_core::error::BeastError::SearchEmptyQuery)?;
            let q = raw_query.trim();
            if q.is_empty() {
                return Err(bs_core::error::BeastError::SearchEmptyQuery);
            }
            if fmt == "sarif" {
                let env = bs_core::error_envelope::ErrorEnvelope::new(
                    "UNSUPPORTED",
                    "SARIF output for `bs vuln` is not supported; use `--format json`",
                    false,
                    format!("Re-run with `bs vuln {q} --format json`."),
                )
                .with_retry_example(format!("bs vuln {q} --format json"))
                .with_exit_code(2);
                return Err(bs_core::error::BeastError::Config(env.to_json_string()));
            }
            if args.limit == 0 {
                let payload = serde_json::json!({
                    "mode": "vuln",
                    "query": raw_query,
                    "count": 0,
                    "reports": [],
                    "warnings": [],
                });
                if as_json {
                    crate::wire::print_json_or_pretty(&payload, true, "");
                } else {
                    crate::wire::print_cli_text(&format!(
                        "Vulnerability results for '{raw_query}' (0):",
                    ));
                }
                return Ok(());
            }
            let svc = crate::wire::build_services(false)?;
            let upper = q.to_ascii_uppercase();
            let mut warnings: Vec<String> = Vec::new();
            let mut reports = if upper.starts_with("CVE-") {
                let cves = [upper.as_str()];
                let (nvd_res, kev_res, epss_res) = tokio::join!(
                    bs_osint::sec::vuln::fetch_nvd_cve(svc.fetcher.as_ref(), &upper),
                    bs_osint::sec::vuln::fetch_cisa_kev(svc.fetcher.as_ref()),
                    bs_osint::sec::vuln::fetch_epss_scores(svc.fetcher.as_ref(), &cves)
                );
                let mut out = match nvd_res {
                    Ok(r) => r,
                    Err(e) => {
                        warnings.push(format!("nvd: {e}"));
                        Vec::new()
                    }
                };
                if let Ok(kev_catalog) = kev_res {
                    if let Some(kev_hit) =
                        bs_osint::sec::vuln::lookup_cisa_kev(&kev_catalog, &upper)
                    {
                        if let Some(first) = out.first_mut() {
                            first.kev = kev_hit.kev.clone();
                        } else {
                            out.push(kev_hit.clone());
                        }
                    }
                } else if let Err(e) = kev_res {
                    warnings.push(format!("cisa_kev: {e}"));
                }
                if let Ok(epss_map) = epss_res {
                    if let Some(score) = epss_map.get(&upper) {
                        if let Some(first) = out.first_mut() {
                            first.epss = Some(score.clone());
                        } else {
                            let mut r = bs_osint::sec::VulnReport::new(
                                &upper,
                                bs_osint::sec::VulnSource::Epss,
                            );
                            r.epss = Some(score.clone());
                            out.push(r);
                        }
                    }
                } else if let Err(e) = epss_res {
                    warnings.push(format!("first_epss: {e}"));
                }
                out
            } else if upper.starts_with("GHSA-") {
                vec![
                    bs_osint::sec::vuln::fetch_ghsa_advisory(svc.fetcher.as_ref(), &upper)
                        .await
                        .map_err(|e| {
                            bs_core::BeastError::ExtractionFailed(format!(
                                "vuln lookup failed: {e}"
                            ))
                        })?,
                ]
            } else if q.contains('-') && !q.contains(' ') {
                match bs_osint::sec::vuln::fetch_osv_vuln(svc.fetcher.as_ref(), q).await {
                    Ok(report) => vec![report],
                    Err(e) => {
                        warnings.push(format!("osv: {e}"));
                        Vec::new()
                    }
                }
            } else {
                warnings.push(format!(
                    "'{q}' is not a CVE-/GHSA-/OSV advisory ID; searching CISA KEV catalog by keyword (use a CVE-YYYY-NNNN or GHSA-... ID for exact lookup)"
                ));
                let needle = q.to_ascii_lowercase();
                match bs_osint::sec::vuln::fetch_cisa_kev(svc.fetcher.as_ref()).await {
                    Ok(catalog) => catalog
                        .into_iter()
                        .filter(|r| {
                            r.id.to_ascii_lowercase().contains(&needle)
                                || r.title
                                    .as_deref()
                                    .is_some_and(|s| s.to_ascii_lowercase().contains(&needle))
                                || r.summary
                                    .as_deref()
                                    .is_some_and(|s| s.to_ascii_lowercase().contains(&needle))
                                || r.kev.as_ref().is_some_and(|k| {
                                    k.vendor_project
                                        .as_deref()
                                        .is_some_and(|s| s.to_ascii_lowercase().contains(&needle))
                                        || k.product.as_deref().is_some_and(|s| {
                                            s.to_ascii_lowercase().contains(&needle)
                                        })
                                })
                        })
                        .collect(),
                    Err(e) => {
                        warnings.push(format!("cisa_kev: {e}"));
                        Vec::new()
                    }
                }
            };
            reports.truncate(args.limit);
            let payload = serde_json::json!({
                "mode": "vuln",
                "query": raw_query,
                "count": reports.len(),
                "reports": reports,
                "warnings": warnings,
            });
            if as_json {
                crate::wire::print_json_or_pretty(&payload, true, "");
            } else {
                let mut lines = vec![format!(
                    "Vulnerability results for '{raw_query}' ({}):",
                    reports.len()
                )];
                for r in &reports {
                    let mut tags = Vec::new();
                    if r.kev.is_some() {
                        tags.push("KEV".to_string());
                    }
                    if let Some(epss) = &r.epss {
                        tags.push(format!("EPSS={:.1}%", epss.score * 100.0));
                    }
                    let extra = if tags.is_empty() {
                        String::new()
                    } else {
                        format!(" [{}]", tags.join(", "))
                    };
                    lines.push(format!(
                        "  - {} [{:?}]{} {}",
                        r.id,
                        r.severity,
                        extra,
                        r.summary.as_deref().unwrap_or("")
                    ));
                }
                for w in &warnings {
                    eprintln!("warn [vuln] {w}");
                }
                crate::wire::print_cli_text(&lines.join("\n"));
            }
            Ok(())
        }
        Commands::Books(args) => {
            Box::pin(run_books(
                args.query,
                args.sources,
                args.limit,
                args.open_access_only,
                args.extract,
                args.download,
                args.json,
            ))
            .await
        }
        Commands::Academia(args) => match args.action {
            AcademiaAction::Uni {
                query,
                country,
                compare,
                limit,
                json,
            } => Box::pin(run_academia_uni(query, country, compare, limit, json)).await,
            AcademiaAction::Scholarships {
                query,
                country,
                host_country,
                origin_country,
                level,
                field,
                ics,
                limit,
                json,
            } => run_academia_scholarships(
                query,
                country,
                host_country,
                origin_country,
                level,
                field,
                ics,
                limit,
                json,
            ),
            AcademiaAction::Tests {
                query,
                country,
                live_dates,
                limit,
                json,
            } => Box::pin(run_academia_tests(query, country, live_dates, limit, json)).await,
            AcademiaAction::Visa { country, json } => run_academia_visa(country, json),
            AcademiaAction::Exchanges {
                query,
                region,
                level,
                registries,
                json,
            } => run_academia_exchanges(query, region, level, registries, json),
        },
        Commands::Communities {
            query,
            platforms,
            persona,
            limit,
            json,
        } => Box::pin(run_communities(query, platforms, persona, limit, json)).await,
        Commands::Music(args) => {
            let MusicArgs {
                query,
                kind,
                source,
                artist,
                license_type,
                audio_source,
                limit,
                json,
            } = *args;
            Box::pin(run_music(
                query,
                kind,
                source,
                artist,
                license_type,
                audio_source,
                limit,
                json,
            ))
            .await
        }
        Commands::Sponsors {
            query,
            handle,
            url,
            limit,
            json,
        } => Box::pin(run_sponsors(query, handle, url, limit, json)).await,
        Commands::Investors {
            query,
            stage,
            sector,
            geo,
            limit,
            json,
        } => Box::pin(run_investors(query, stage, sector, geo, limit, json)).await,
        Commands::Visas {
            country,
            visa_type,
            live,
            json,
        } => Box::pin(run_visas(country, visa_type, live, json)).await,
        Commands::Shop(args) => {
            Box::pin(run_shop(
                args.query,
                args.kind,
                args.country,
                args.currency,
                args.limit,
                args.wrap_untrusted,
                args.json,
            ))
            .await
        }
        Commands::Deals(args) => {
            Box::pin(run_deals(
                args.query,
                args.category,
                args.region,
                args.limit,
                args.wrap_untrusted,
                args.json,
            ))
            .await
        }
        Commands::Prospects {
            query,
            mode,
            sources,
            ats_slugs,
            app_id,
            country,
            limit,
            json,
        } => {
            Box::pin(run_prospects(
                query, mode, sources, ats_slugs, app_id, country, limit, json,
            ))
            .await
        }
        Commands::Legal {
            query,
            country,
            kind,
            limit,
            list_sources,
            json,
        } => Box::pin(run_legal(query, country, kind, limit, list_sources, json)).await,
        Commands::Safety {
            query,
            category,
            country,
            region,
            model_year,
            limit,
            list_sources,
            json,
        } => {
            Box::pin(run_safety(
                query,
                category,
                country,
                region,
                model_year,
                limit,
                list_sources,
                global_text_only,
                json,
            ))
            .await
        }
        Commands::Watch { action } => match action {
            WatchAction::Price {
                key,
                price_cents,
                currency,
                stock,
                url,
                state_file,
                json,
            } => run_watch_price(key, price_cents, currency, stock, url, state_file, json),
            WatchAction::Page {
                key,
                url,
                body,
                state_file,
                json,
            } => Box::pin(run_watch_page(key, url, body, state_file, json)).await,
            WatchAction::Status { state_file, json } => run_watch_status(state_file, json),
        },
        Commands::Ui(args) => run_ui(
            args.query,
            args.framework,
            args.category,
            args.style,
            args.theme,
            args.cro,
            args.icons,
            args.limit,
            args.json,
        ),
        Commands::Fonts(args) => {
            Box::pin(run_fonts(
                args.query,
                args.category,
                args.source,
                args.pairing,
                args.fontsource,
                args.scale,
                args.hygiene,
                args.grade,
                args.psychology,
                args.base_px,
                args.ratio,
                args.min_vp,
                args.max_vp,
                args.font_size,
                args.line_height,
                args.measure,
                args.limit,
                args.json,
            ))
            .await
        }
        Commands::Colors(args) => {
            if args.action.eq_ignore_ascii_case("help") {
                let mut cmd = Cli::command();
                if let Some(sub) = cmd.find_subcommand_mut("colors") {
                    let _ = sub.print_help();
                    println!();
                }
                return Ok(());
            }
            run_colors(
                args.action,
                args.a,
                args.b,
                args.scheme,
                args.ratio,
                args.from_image,
                args.shadcn,
                args.combos,
                args.json,
            )
        }
        Commands::Apis(args) => {
            Box::pin(run_apis(
                args.query,
                args.category,
                args.no_auth,
                args.https,
                args.cors,
                args.check,
                args.limit,
                args.json,
            ))
            .await
        }
        Commands::Free(args) => run_free(
            args.query,
            args.category,
            args.subcategory,
            args.stack,
            args.compare,
            args.limit,
            args.json,
        ),
        Commands::SkillSearch(args) => {
            Box::pin(run_skill_search(
                args.target,
                args.kind,
                args.pin,
                args.verify_pin,
                args.limit,
                args.json,
            ))
            .await
        }
        Commands::McpSearch(args) => {
            Box::pin(run_skill_search(
                args.target,
                args.kind.or_else(|| Some("mcp".to_string())),
                args.pin,
                args.verify_pin,
                args.limit,
                args.json,
            ))
            .await
        }
    }
}

fn parse_uninstall_client_args(raw_clients: &[String]) -> Result<Vec<McpClient>> {
    let mut out = Vec::new();
    for raw in raw_clients {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("all") {
            return Ok(McpClient::ALL.to_vec());
        }
        let parsed = <McpClientArg as ValueEnum>::from_str(trimmed, true).map_err(|_| {
            let hint = suggest_closest(
                trimmed,
                &[
                    "antigravity",
                    "claude",
                    "claude-code",
                    "claude-desktop",
                    "cursor",
                    "codex",
                    "gemini",
                    "vscode",
                    "windsurf",
                    "cline",
                    "zed",
                    "opencode",
                    "all",
                ],
                3,
            )
            .map(|s| format!("; did you mean '{s}'?"))
            .unwrap_or_default();
            BeastError::Config(format!(
                "unknown client '{trimmed}' (expected antigravity, claude, claude-code, claude-desktop, cursor, codex, gemini, vscode, windsurf, cline, zed, opencode, or all){hint}"
            ))
        })?;
        let client: McpClient = parsed.into();
        if !out.contains(&client) {
            out.push(client);
        }
    }
    Ok(out)
}

fn normalize_and_validate_public_site_url(
    raw: &str,
    flag_label: &str,
) -> bs_core::Result<(String, bs_core::ssrf::ValidatedUrl)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(bs_core::BeastError::Config(format!(
            "invalid {flag_label} '': expected a public http/https URL or domain"
        )));
    }
    let lower = trimmed.to_ascii_lowercase();
    let candidate = if lower.starts_with("http://") || lower.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.contains("://") {
        return Err(bs_core::BeastError::Config(format!(
            "invalid {flag_label} '{trimmed}': only http:// and https:// schemes are allowed"
        )));
    } else {
        let host = trimmed.split(['/', '?', '#']).next().unwrap_or(trimmed);
        let is_ipv6_literal = host.starts_with('[');
        if host.is_empty()
            || host.chars().any(char::is_whitespace)
            || (!host.contains('.') && !is_ipv6_literal)
        {
            return Err(bs_core::BeastError::Config(format!(
                "invalid {flag_label} '{trimmed}': expected a public domain or URL (e.g. 'example.com' or 'https://example.com')"
            )));
        }
        format!("https://{trimmed}")
    };
    let parsed = bs_core::ssrf::validate_public_http_url(&candidate).map_err(|e| {
        bs_core::BeastError::Config(format!("invalid {flag_label} '{trimmed}': {e}"))
    })?;
    if !parsed.host.contains('.') && parsed.literal_ip.is_none() {
        return Err(bs_core::BeastError::Config(format!(
            "invalid {flag_label} '{trimmed}': expected a public domain or URL (e.g. 'example.com' or 'https://example.com')"
        )));
    }
    Ok((parsed.as_str().to_string(), parsed))
}

fn error_code_and_exit(err: &BeastError) -> (&'static str, i32) {
    match err {
        BeastError::SearchEmptyQuery => ("empty_query", 2),
        BeastError::InvalidUrl(_) => ("invalid_url", 2),
        BeastError::NonPublicAddress(_) => ("ssrf_blocked", 1),
        BeastError::Config(_) => ("invalid_config", 2),
        _ => ("runtime_error", 1),
    }
}

/// Maps a [`BeastError`] to its CLI process exit code, honoring an explicit
/// `exit_code` field inside an embedded JSON error envelope (e.g. `SOURCE_NOT_FOUND` -> `1`).
#[must_use]
pub fn error_exit_code(err: &BeastError) -> u8 {
    if let BeastError::Config(msg) = err {
        let trimmed = msg.trim_start();
        if trimmed.starts_with('{')
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed)
            && val.get("error").is_some_and(serde_json::Value::is_object)
            && let Some(code) = val.get("exit_code").and_then(serde_json::Value::as_i64)
            && let Ok(byte) = u8::try_from(code)
        {
            return byte;
        }
        if trimmed.starts_with("[SOURCE_NOT_FOUND]") {
            return 1;
        }
    }
    let (_, default_code) = error_code_and_exit(err);
    u8::try_from(default_code).unwrap_or(1)
}

/// Formats a [`BeastError`] as a structured human or canonical nested `--json` error envelope.
#[must_use]
pub fn format_cli_error(err: &BeastError, json: bool) -> String {
    let env = if matches!(err, BeastError::NonPublicAddress(_)) {
        bs_core::error_envelope::ErrorEnvelope::new(
            "SSRF_BLOCKED",
            err.to_string(),
            false,
            "Target resolved to a non-public or blocked address. Use a public http:// or https:// URL.",
        )
        .with_field("url")
        .with_retry_example("bs fetch https://example.com")
        .with_exit_code(1)
    } else {
        error_envelope_from_beast_error(err)
    };
    if !json {
        if let BeastError::Config(msg) = err
            && msg.trim_start().starts_with('{')
            && let Ok(parsed) = serde_json::from_str::<bs_core::error_envelope::ErrorEnvelope>(msg)
        {
            return format_envelope_human(&parsed);
        }
        return format_envelope_human(&env);
    }
    let (_, default_exit_code) = error_code_and_exit(err);
    if let BeastError::Config(msg) = err
        && msg.trim_start().starts_with('{')
        && let Ok(mut val) = serde_json::from_str::<serde_json::Value>(msg)
        && let Some(obj) = val.as_object_mut()
    {
        if obj.get("error").is_some_and(serde_json::Value::is_object) {
            obj.entry("exit_code".to_string())
                .or_insert_with(|| serde_json::json!(default_exit_code));
            return serde_json::to_string(&val).unwrap_or_else(|_| msg.clone());
        }
        if let Some(err_msg) = obj.get("error").and_then(|v| v.as_str()) {
            let mut wrapped = bs_core::error_envelope::ErrorEnvelope::new(
                obj.get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("INVALID_CONFIG"),
                err_msg,
                obj.get("retryable")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                obj.get("hint")
                    .or_else(|| obj.get("suggestion"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(&env.error.hint),
            )
            .with_exit_code(default_exit_code);
            if let Some(ex) = obj.get("example").and_then(|v| v.as_str()) {
                wrapped = wrapped.with_retry_example(ex);
            }
            return wrapped.to_json_string();
        }
    }
    env.with_exit_code(default_exit_code).to_json_string()
}

#[cfg(test)]
mod w0_error_envelope_tests {
    use super::*;

    #[test]
    fn json_error_envelope_for_empty_query_has_error_and_hint() {
        let err = BeastError::SearchEmptyQuery;
        let out = format_cli_error(&err, true);
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("must be valid JSON error envelope");
        assert_eq!(parsed["error"]["code"], "EMPTY_QUERY");
        assert!(parsed["error"]["message"].as_str().is_some());
        assert_eq!(parsed["error"]["retryable"], false);
        assert!(parsed["error"]["hint"].as_str().is_some());
        assert_eq!(parsed["exit_code"], 2);
    }

    #[test]
    fn json_error_envelope_for_invalid_config_has_error_and_hint() {
        let err = BeastError::Config("invalid --ecosystem 'bogus' for bs pkg".to_string());
        let out = format_cli_error(&err, true);
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("must be valid JSON error envelope");
        assert!(parsed["error"]["code"].as_str().is_some());
        assert!(parsed["error"]["message"].as_str().is_some());
        assert_eq!(parsed["error"]["retryable"], false);
        assert!(parsed["error"]["hint"].as_str().is_some());
        assert_eq!(parsed["exit_code"], 2);
    }

    #[test]
    fn json_error_envelope_preserves_embedded_json_and_adds_hint() {
        let raw = r#"{"error":"invalid flag","suggestion":"use --kind product"}"#;
        let err = BeastError::Config(raw.to_string());
        let out = format_cli_error(&err, true);
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("must be valid JSON error envelope");
        assert_eq!(parsed["error"]["message"].as_str(), Some("invalid flag"));
        assert_eq!(parsed["error"]["hint"].as_str(), Some("use --kind product"));
        assert_eq!(parsed["error"]["retryable"], false);
        assert_eq!(parsed["exit_code"], 2);
    }

    #[test]
    fn error_exit_code_matches_embedded_source_not_found_envelope() {
        let env = crate::sources_cli::unknown_custom_source_envelope("missing-src", &[]);
        let json_err = BeastError::Config(env.to_json_string());
        let formatted = format_cli_error(&json_err, true);
        let parsed: serde_json::Value =
            serde_json::from_str(&formatted).expect("must be valid JSON error envelope");
        assert_eq!(parsed["error"]["code"], "SOURCE_NOT_FOUND");
        assert_eq!(parsed["exit_code"], 1);
        assert_eq!(error_exit_code(&json_err), 1);

        let text_err = BeastError::Config(format!(
            "[{}] {}\nhint: {}",
            env.error.code, env.error.message, env.error.hint
        ));
        assert_eq!(error_exit_code(&text_err), 1);

        assert_eq!(
            error_exit_code(&BeastError::Config("invalid --limit".to_string())),
            2
        );
        assert_eq!(error_exit_code(&BeastError::SearchEmptyQuery), 2);
    }

    #[test]
    fn json_error_envelope_for_ssrf_blocked_uses_canonical_code() {
        let err = BeastError::NonPublicAddress("127.0.0.1".to_string());
        let out = format_cli_error(&err, true);
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("must be valid JSON error envelope");
        assert_eq!(parsed["error"]["code"], "SSRF_BLOCKED");
        assert_eq!(parsed["error"]["retryable"], false);
        assert_eq!(parsed["exit_code"], 1);
        assert_eq!(error_exit_code(&err), 1);
    }

    #[test]
    fn unknown_sources_subcommand_returns_single_json_envelope() {
        let env = crate::sources_cli::unknown_sources_subcommand_envelope("lits");
        let err = BeastError::Config(env.to_json_string());
        let out = format_cli_error(&err, true);
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("must parse as exactly one JSON object");
        assert_eq!(parsed["error"]["code"], "UNKNOWN_SUBCOMMAND");
        assert_eq!(parsed["exit_code"], 2);
        assert_eq!(error_exit_code(&err), 2);
        assert!(
            parsed["error"]["did_you_mean"]
                .as_array()
                .is_some_and(|arr| arr.iter().any(|v| v == "list"))
        );
    }

    #[test]
    fn command_uses_json_detects_json_flag_on_subcommands() {
        let cli_search = Cli::try_parse_from(["bs", "search", "rust", "--json"]).unwrap();
        assert!(command_uses_json(&cli_search.command));
        let cli_search_plain = Cli::try_parse_from(["bs", "search", "rust"]).unwrap();
        assert!(!command_uses_json(&cli_search_plain.command));
        let cli_vuln = Cli::try_parse_from(["bs", "vuln", "CVE-2024-0001", "--json"]).unwrap();
        assert!(command_uses_json(&cli_vuln.command));
        let cli_local = Cli::try_parse_from(["bs", "local", "query", "--json"]).unwrap();
        assert!(command_uses_json(&cli_local.command));
    }

    #[test]
    fn site_url_validation_rejects_invalid_and_ssrf_targets() {
        for bad in [
            "",
            "not-a-url",
            "http://not-a-url",
            "localhost",
            "http://localhost",
            "HTTP://localhost",
            "HTTPS://127.0.0.1",
            "http://169.254.169.254/latest/meta-data",
            "ftp://example.com",
        ] {
            assert!(
                normalize_and_validate_public_site_url(bad, "url").is_err(),
                "expected '{bad}' to be rejected"
            );
        }
        let (normalized, parsed) =
            normalize_and_validate_public_site_url("example.com", "url").expect("valid domain");
        assert!(normalized.starts_with("https://example.com"));
        assert_eq!(parsed.host, "example.com");

        let (upper, _) =
            normalize_and_validate_public_site_url("HTTPS://Example.COM/path", "--site")
                .expect("case-insensitive scheme should work");
        assert_eq!(upper, "https://example.com/path");
    }

    #[test]
    fn b14_unified_json_error_envelope_has_required_fields() {
        let out = format_cli_error(&BeastError::SearchEmptyQuery, true);
        let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid JSON");
        let err_obj = parsed
            .get("error")
            .and_then(|v| v.as_object())
            .unwrap_or_else(|| panic!("expected nested 'error' object in {out}"));
        for field in ["code", "message", "retryable", "hint"] {
            assert!(
                err_obj.contains_key(field),
                "missing field 'error.{field}' in {out}"
            );
        }
        assert_eq!(parsed.get("exit_code").and_then(|v| v.as_i64()), Some(2));
    }

    #[test]
    fn b41_insta_accepts_instagram_visible_alias() {
        let cli = Cli::try_parse_from(["bs", "instagram", "openai", "--json"])
            .expect("instagram alias should parse");
        assert!(matches!(cli.command, Commands::Insta { json: true, .. }));
    }

    #[test]
    fn b45_global_quiet_and_no_color_flags_parse() {
        let cli = Cli::try_parse_from(["bs", "--quiet", "--no-color", "search", "rust"])
            .expect("global --quiet and --no-color should parse");
        assert!(cli.quiet);
        assert!(cli.no_color);
    }

    #[test]
    fn b34_format_config_list_honors_json_and_compaction() {
        let pairs = vec![
            ("mcp_mode".to_string(), "lean".to_string()),
            ("default_limit".to_string(), "8".to_string()),
        ];
        let json_out = crate::config::format_config_list(&pairs, true);
        let parsed: serde_json::Value = serde_json::from_str(&json_out).expect("valid JSON");
        assert_eq!(
            parsed.get("mcp_mode").and_then(|v| v.as_str()),
            Some("lean")
        );
        let text_out = crate::config::format_config_list(&pairs, false);
        assert!(text_out.contains("mcp_mode = lean"));
    }

    #[test]
    fn b7_search_and_fetch_accept_wrap_untrusted() {
        let s = Cli::try_parse_from(["bs", "search", "rust", "--wrap-untrusted"])
            .expect("search --wrap-untrusted");
        assert!(matches!(
            s.command,
            Commands::Search {
                wrap_untrusted: true,
                ..
            }
        ));
        let f = Cli::try_parse_from(["bs", "fetch", "https://example.com", "--wrap-untrusted"])
            .expect("fetch --wrap-untrusted");
        assert!(matches!(f.command, Commands::Fetch(ref a) if a.wrap_untrusted));
    }

    #[test]
    fn p1_pkg_git_audit_flags_parse() {
        let pkg = Cli::try_parse_from([
            "bs",
            "pkg",
            "serde",
            "--sbom",
            "cyclonedx",
            "--policy",
            "--allow-copyleft",
        ])
        .expect("pkg P1 flags should parse");
        match pkg.command {
            Commands::Pkg(a) => {
                assert_eq!(a.sbom.as_deref(), Some("cyclonedx"));
                assert!(a.policy);
                assert!(a.allow_copyleft);
                assert!(a.lint_actions.is_none());
            }
            _ => panic!("expected Commands::Pkg"),
        }

        let pkg_lint =
            Cli::try_parse_from(["bs", "pkg", "--lint-actions", ".github/workflows/ci.yml"])
                .expect("pkg --lint-actions should parse");
        match pkg_lint.command {
            Commands::Pkg(a) => {
                assert_eq!(
                    a.lint_actions.as_deref(),
                    Some(std::path::Path::new(".github/workflows/ci.yml"))
                );
            }
            _ => panic!("expected Commands::Pkg"),
        }

        let git_default =
            Cli::try_parse_from(["bs", "git", "owner/repo"]).expect("git default should parse");
        assert!(matches!(git_default.command, Commands::Git(ref a) if !a.no_redact));

        let git_no_redact = Cli::try_parse_from(["bs", "git", "owner/repo", "--no-redact"])
            .expect("git --no-redact should parse");
        assert!(matches!(git_no_redact.command, Commands::Git(ref a) if a.no_redact));

        let audit_default = Cli::try_parse_from(["bs", "audit", "https://example.com"])
            .expect("audit default should parse");
        assert!(!command_uses_json(&audit_default.command));
        assert!(matches!(
            audit_default.command,
            Commands::Audit(ref a) if a.format == "json"
        ));

        let audit_sarif =
            Cli::try_parse_from(["bs", "audit", "https://example.com", "--format", "sarif"])
                .expect("audit --format sarif should parse");
        assert!(command_uses_json(&audit_sarif.command));
        assert!(matches!(
            audit_sarif.command,
            Commands::Audit(ref a) if a.format == "sarif"
        ));
    }

    #[test]
    fn w11_v050_status_mcp_search_and_markets_parse_and_schema() {
        let status_plain = Cli::try_parse_from(["bs", "status"]).expect("bs status should parse");
        assert!(!command_uses_json(&status_plain.command));
        let status_json =
            Cli::try_parse_from(["bs", "status", "--json"]).expect("bs status --json should parse");
        assert!(command_uses_json(&status_json.command));

        let nonexistent = std::env::temp_dir().join("beast-search-w11-nonexistent-cache-dir");
        let payload = crate::wire::collect_runtime_assets_status(&nonexistent);
        assert!(
            !nonexistent.exists(),
            "status must perform zero disk writes"
        );
        let obj = payload.as_object().expect("status payload must be object");
        assert_eq!(obj.len(), 7, "schema has additionalProperties: false");
        for key in [
            "ready",
            "version",
            "bytes",
            "cache_dir",
            "compact_extract_ready",
            "static_embed_ready",
            "last_error",
        ] {
            assert!(obj.contains_key(key), "missing key '{key}'");
        }
        assert_eq!(payload["ready"], false);
        assert_eq!(payload["bytes"], 0);
        assert_eq!(payload["version"], "");
        assert!(payload["last_error"].is_null());

        let mcp_search = Cli::try_parse_from(["bs", "mcp-search", "postgres", "--json"])
            .expect("bs mcp-search should parse");
        assert!(command_uses_json(&mcp_search.command));
        assert!(matches!(mcp_search.command, Commands::McpSearch(_)));

        let skill_kind =
            Cli::try_parse_from(["bs", "skill-search", "postgres", "--kind", "mcp", "--json"])
                .expect("bs skill-search --kind mcp should parse");
        assert!(matches!(
            skill_kind.command,
            Commands::SkillSearch(ref a) if a.kind.as_deref() == Some("mcp")
        ));

        let markets =
            Cli::try_parse_from(["bs", "markets", "AAPL", "--json"]).expect("bs markets parses");
        assert!(command_uses_json(&markets.command));
        assert!(matches!(
            markets.command,
            Commands::Markets {
                query: Some(ref q),
                country: None,
                category: None,
                limit: bs_social::markets::DEFAULT_MARKETS_LIMIT,
                offline: false,
                json: true,
            } if q == "AAPL"
        ));

        let markets_flags = Cli::try_parse_from([
            "bs",
            "markets",
            "bnm",
            "--country",
            "MY",
            "--category",
            "central-banks",
            "--limit",
            "5",
            "--offline",
            "--json",
        ])
        .expect("bs markets flags parse");
        assert!(command_uses_json(&markets_flags.command));
        assert!(matches!(
            markets_flags.command,
            Commands::Markets {
                query: Some(ref q),
                country: Some(ref c),
                category: Some(ref cat),
                limit: 5,
                offline: true,
                json: true,
            } if q == "bnm" && c == "MY" && cat == "central-banks"
        ));
    }

    #[test]
    fn w11_v050_new_cli_flags_parse() {
        let local = Cli::try_parse_from([
            "bs",
            "local",
            "config",
            "--ext",
            "rs,toml",
            "--min-size",
            "10",
            "--max-size",
            "1000",
            "--mime",
            "text/plain",
            "--snapshot",
            "snap.json",
            "--from-snapshot",
            "old.json",
            "--all-drives",
        ])
        .expect("local v0.5.0 flags should parse");
        match local.command {
            Commands::Local(a) => {
                assert_eq!(a.ext, vec!["rs", "toml"]);
                assert_eq!(a.min_size, Some(10));
                assert_eq!(a.max_size, Some(1000));
                assert_eq!(a.mime.as_deref(), Some("text/plain"));
                assert_eq!(
                    a.snapshot.as_deref(),
                    Some(std::path::Path::new("snap.json"))
                );
                assert_eq!(
                    a.from_snapshot.as_deref(),
                    Some(std::path::Path::new("old.json"))
                );
                assert!(a.all_drives);
            }
            _ => panic!("expected Commands::Local"),
        }

        let extract = Cli::try_parse_from([
            "bs",
            "extract",
            "get",
            "https://example.com",
            "-",
            "--mode",
            "structured",
            "--sampling",
            "head-middle-tail",
            "--jq",
            ".items[]",
        ])
        .expect("extract v0.5.0 flags should parse");
        match extract.command {
            Commands::Extract(a) => {
                assert_eq!(a.mode.as_deref(), Some("structured"));
                assert_eq!(a.sampling.as_deref(), Some("head-middle-tail"));
                assert_eq!(a.jq.as_deref(), Some(".items[]"));
            }
            _ => panic!("expected Commands::Extract"),
        }

        let vuln_sbom =
            Cli::try_parse_from(["bs", "vuln", "--sbom-file", "bom.json", "--format", "sarif"])
                .expect("vuln --sbom-file --format sarif should parse");
        assert!(command_uses_json(&vuln_sbom.command));
        match vuln_sbom.command {
            Commands::Vuln(a) => {
                assert!(a.query.is_none());
                assert_eq!(
                    a.sbom_file.as_deref(),
                    Some(std::path::Path::new("bom.json"))
                );
                assert_eq!(a.format, "sarif");
            }
            _ => panic!("expected Commands::Vuln"),
        }

        let maps = Cli::try_parse_from(["bs", "maps", "coffee", "--missing-website"])
            .expect("maps --missing-website should parse");
        assert!(matches!(maps.command, Commands::Maps(ref a) if a.missing_website));

        let intent = Cli::try_parse_from(["bs", "intent", "crm", "--kind", "buying_intent"])
            .expect("intent --kind buying_intent should parse");
        assert!(matches!(
            intent.command,
            Commands::Intent {
                kind: Some(ref k),
                ..
            } if k == "buying_intent"
        ));

        let git = Cli::try_parse_from([
            "bs",
            "git",
            "owner/repo",
            "--since",
            "HEAD~5",
            "--author",
            "alice",
            "--path",
            "src/",
        ])
        .expect("git v0.5.0 flags should parse");
        assert!(matches!(
            git.command,
            Commands::Git(ref a) if a.since.as_deref() == Some("HEAD~5")
                && a.author.as_deref() == Some("alice")
                && a.subpath.as_deref() == Some("src/")
        ));
    }

    #[test]
    fn analytics_subcommands_parse_and_detect_json() {
        let rec = Cli::try_parse_from([
            "bs",
            "analytics",
            "record",
            "search",
            "--domain",
            "web",
            "--detail",
            "q",
            "--json",
        ])
        .expect("analytics record parses");
        assert!(command_uses_json(&rec.command));

        let q = Cli::try_parse_from([
            "bs",
            "analytics",
            "query",
            "--event",
            "search",
            "--limit",
            "5",
        ])
        .expect("analytics query parses");
        assert!(!command_uses_json(&q.command));

        let s = Cli::try_parse_from(["bs", "analytics", "summary", "--since", "100", "--json"])
            .expect("analytics summary parses");
        assert!(command_uses_json(&s.command));

        let p = Cli::try_parse_from(["bs", "analytics", "prune", "--older-than-secs", "3600"])
            .expect("analytics prune parses");
        assert!(!command_uses_json(&p.command));
    }

    #[test]
    fn vuln_unsupported_json_error_emits_single_envelope_exit_2() {
        let env = bs_core::error_envelope::ErrorEnvelope::new(
            "UNSUPPORTED",
            "SARIF output for `bs vuln` is not supported; use `--format json`",
            false,
            "Re-run with `bs vuln CVE-2024-3094 --format json`.",
        )
        .with_retry_example("bs vuln CVE-2024-3094 --format json")
        .with_exit_code(2);
        let err = BeastError::Config(env.to_json_string());
        let rendered = format_cli_error(&err, true);
        let parsed: serde_json::Value =
            serde_json::from_str(&rendered).expect("single valid JSON object");
        assert_eq!(parsed["error"]["code"], "UNSUPPORTED");
        assert_eq!(parsed["exit_code"], 2);
        assert_eq!(error_exit_code(&err), 2);
    }

    #[test]
    fn research_and_news_recency_flags_parse() {
        let research = Cli::try_parse_from([
            "bs",
            "research",
            "rust async",
            "--window",
            "7d",
            "--from",
            "2026-01-01",
            "--to",
            "2026-01-31",
            "--ago",
            "1y",
            "--span",
            "3m",
            "--json",
        ])
        .expect("research recency flags parse");
        match research.command {
            Commands::Research(a) => {
                assert_eq!(a.window.as_deref(), Some("7d"));
                assert_eq!(a.from.as_deref(), Some("2026-01-01"));
                assert_eq!(a.to.as_deref(), Some("2026-01-31"));
                assert_eq!(a.ago.as_deref(), Some("1y"));
                assert_eq!(a.span.as_deref(), Some("3m"));
                assert!(a.json);
            }
            other => panic!("expected Commands::Research, got {other:?}"),
        }

        let news = Cli::try_parse_from([
            "bs",
            "news",
            "rust",
            "--window",
            "week",
            "--days",
            "7",
            "--since",
            "2026-01-01",
            "--until",
            "2026-01-10",
            "--json",
        ])
        .expect("news recency flags parse");
        match news.command {
            Commands::News(a) => {
                assert_eq!(a.window.as_deref(), Some("week"));
                assert_eq!(a.days, Some(7));
                assert_eq!(a.since.as_deref(), Some("2026-01-01"));
                assert_eq!(a.until.as_deref(), Some("2026-01-10"));
                assert!(a.json);
            }
            other => panic!("expected Commands::News, got {other:?}"),
        }
    }
}

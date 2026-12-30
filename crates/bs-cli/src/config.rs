#![forbid(unsafe_code)]
//! Persistent TOML configuration (`config.toml`), SSRF-safe webhook validation,
//! scriptable dot-key helpers, and the interactive `bs config` Control Center.

use std::fmt;
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};

use bs_core::error::{BeastError, Result};
use serde::{Deserialize, Serialize};

use crate::install_mcp::atomic_write_with_backup;
use crate::tui::{
    RESET, RUST_GOLD, RUST_PRIMARY, RUST_SAGE, SelectItem, colors_enabled, multi_select, select_one,
};

/// Available MCP tools exposed by Beast Search.
pub const AVAILABLE_TOOLS: &[(&str, &str)] = &[
    ("search", "Meta-search across concurrent engines"),
    ("fetch", "Stealth web page fetch as Markdown"),
    (
        "extract",
        "Targeted extraction by format, CSS selector, or regex",
    ),
    ("fetch_batch", "Concurrent batch fetch up to 8 URLs"),
    (
        "map",
        "Site URL discovery via llms.txt, robots.txt, sitemaps",
    ),
    ("search_batch", "Multi-query batch search up to 5 queries"),
    ("batch", "Parallel multi-step workflow execution"),
    ("news", "HN, Lobsters, Product Hunt, Dev.to, Hashnode, RSS"),
    ("reddit", "Reddit search and nested comment-tree extraction"),
    ("youtube", "YouTube search, channel RSS, and transcripts"),
    (
        "doomscroll",
        "Multi-platform trend radar with velocity ranking",
    ),
    ("intent", "Pain-point and alternative product discovery"),
    ("media", "Openverse Creative Commons images, audio, and SFX"),
    ("papers", "arXiv, OpenAlex, Semantic Scholar, Europe PMC"),
    (
        "startups",
        "YC directory, Show HN, and Product Hunt launches",
    ),
    ("maps", "OpenStreetMap Nominatim/Overpass and Google Maps"),
    (
        "social",
        "Public social platform search (x, linkedin, insta, tiktok, facebook)",
    ),
    (
        "git",
        "Repo ingest, Mermaid diagram, wiki, and registry search",
    ),
    ("design", "Two-tier DESIGN.md token and style extractor"),
    ("audit", "Unified SEO + GEO + AEO visibility audit"),
    (
        "local",
        "Local file search, live watch, and AI session search",
    ),
    (
        "jobs",
        "3-tier job search (ATS APIs, free feeds, regional boards)",
    ),
    (
        "research",
        "Zero-LLM deep research with RRF diversity and [1]..[N] citations",
    ),
    (
        "docs",
        "Live docs lookup with /llms.txt indexing and ranked chunks",
    ),
    (
        "dataset",
        "Zero-key dataset search (HF, Zenodo, OpenML, WB, OWID, Data.gov)",
    ),
    (
        "pkg",
        "Package lookup (12 registries), manifest scan, OSV advisories",
    ),
    (
        "osint",
        "Handle check (480+ sites), RDAP, crt.sh, tech fingerprinting, IOC feed",
    ),
    (
        "books",
        "Legal open-access books (Open Library, IA, DOAB, OpenStax, Gutendex, Google Books)",
    ),
    ("ui", "UI libraries, components, themes, and CRO frameworks"),
    ("fonts", "Open-source font catalog and typography pairings"),
    (
        "colors",
        "Color conversion, WCAG contrast, Delta-E diff, harmony, mix, shades, palettes",
    ),
    ("apis", "Curated free/public API directory"),
    (
        "free",
        "Free tiers and credit programs (dev, students, startups, opensource, designers)",
    ),
    (
        "skill_search",
        "Discover and statically audit skills and MCP packages",
    ),
    (
        "academia",
        "Higher-ed universities, scholarships, and entrance exams",
    ),
    (
        "communities",
        "Public communities across Discord, Threads, WhatsApp, Reddit, forums, Lemmy, Matrix, and Slack",
    ),
    (
        "music",
        "Zero-key open music & SFX (MusicBrainz, LRCLIB, Radio Browser, Openverse Audio)",
    ),
    (
        "sponsors",
        "Public sponsor signals (OpenCollective, GitHub Sponsors, JSON-LD, ProPublica 990)",
    ),
    (
        "investors",
        "Public investor signals (SEC EDGAR Form D/C, IARD Form ADV, open VC directories)",
    ),
    (
        "visas",
        "Official government visa portals across 15 jurisdictions",
    ),
    (
        "shop",
        "Zero-key product/barcode lookup, Open Prices, FX conversion, and travel links",
    ),
    (
        "deals",
        "Zero-key deal discovery with coupon-farm blocking and disclaimers",
    ),
    (
        "prospects",
        "Ethical public-signal B2B/B2C prospect discovery",
    ),
    (
        "safety",
        "Public recalls, drug labels/pricing, complaints, and Open Food Facts scores",
    ),
    (
        "vuln",
        "Vulnerability intelligence across NVD, CISA KEV, EPSS, OSV, and GHSA",
    ),
    (
        "site_check",
        "Passive Web Check: security headers, TLS, DoH DNS, and URLHaus reputation",
    ),
    (
        "patents",
        "Zero-key Google Patents search by keyword, assignee, or inventor",
    ),
    (
        "legal",
        "Official legal, regulatory, legislation, and case-law search across US/GB/EU/DE/CA/AU/JP",
    ),
];

/// Maps legacy or alias tool names to their canonical `bs-mcp` tool name.
#[must_use]
pub fn migrate_legacy_tool_name(raw: &str) -> String {
    let norm = raw.trim().to_ascii_lowercase().replace('-', "_");
    match norm.as_str() {
        "x" | "twitter" | "linkedin" | "insta" | "instagram" | "tiktok" | "facebook" | "fb" => {
            "social".to_string()
        }
        "hunter" => "osint".to_string(),
        "cve" | "sec" => "vuln".to_string(),
        "seo" => "audit".to_string(),
        "skill" => "skill_search".to_string(),
        _ => norm,
    }
}

/// Normalizes and deduplicates a tool allowlist while migrating legacy aliases.
#[must_use]
pub fn migrate_legacy_tools(tools: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(tools.len());
    for raw in tools {
        let mapped = migrate_legacy_tool_name(raw);
        if !mapped.is_empty() && !out.contains(&mapped) {
            out.push(mapped);
        }
    }
    out
}

/// Default tools enabled in `lean` mode.
pub const DEFAULT_LEAN_TOOLS: &[&str] = &["search", "fetch"];

/// Persistent MCP tool exposure mode stored in `config.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfigMcpMode {
    /// Minimal 2-tool mode (`search`, `fetch`).
    #[default]
    Lean,
    /// Full mode (all available tools).
    Full,
    /// Custom subset of [`AVAILABLE_TOOLS`].
    Custom,
}

impl fmt::Display for ConfigMcpMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lean => f.write_str("lean"),
            Self::Full => f.write_str("full"),
            Self::Custom => f.write_str("custom"),
        }
    }
}

/// Optional local-AI compute tier (`off` by default so installs remain zero-weight).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LocalAiTier {
    /// Disabled (default, `[0 MB]`).
    #[default]
    Off,
    /// Lightweight local helpers (`[~20 MB]`).
    Low,
    /// Balanced local inference (`[~80 MB]`).
    Medium,
    /// Full local inference pipeline (`[~250+ MB]`).
    High,
}

impl fmt::Display for LocalAiTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Off => f.write_str("off"),
            Self::Low => f.write_str("low"),
            Self::Medium => f.write_str("medium"),
            Self::High => f.write_str("high"),
        }
    }
}

/// Parses a [`LocalAiTier`] from a user-provided string.
pub fn parse_local_ai_tier(raw: &str) -> Result<LocalAiTier> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" | "none" | "disabled" => Ok(LocalAiTier::Off),
        "low" => Ok(LocalAiTier::Low),
        "medium" | "med" => Ok(LocalAiTier::Medium),
        "high" => Ok(LocalAiTier::High),
        other => Err(BeastError::Config(format!(
            "invalid local_ai.tier '{other}' (expected off, low, medium, or high)"
        ))),
    }
}

fn default_true() -> bool {
    true
}

/// Feature toggles for web search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchFeatureConfig {
    /// Enable meta-search (`bs search`).
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Enable batch search (`bs search-batch`).
    #[serde(default = "default_true")]
    pub batch: bool,
    /// Prefer safe-search filtering when supported by engines.
    pub safe_search: bool,
}

impl Default for SearchFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            batch: true,
            safe_search: false,
        }
    }
}

/// Feature toggles for fetching, extraction, mapping, and crawling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FetchFeatureConfig {
    /// Enable page fetch (`bs fetch`).
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Enable targeted extraction (`bs extract`).
    #[serde(default = "default_true")]
    pub extract: bool,
    /// Enable site URL mapping (`bs map`).
    #[serde(default = "default_true")]
    pub map: bool,
    /// Enable bounded site crawling (`bs crawl`).
    #[serde(default = "default_true")]
    pub crawl: bool,
    /// Enable offline challenge solving during fetch.
    #[serde(default = "default_true")]
    pub offline_challenges: bool,
}

impl Default for FetchFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            extract: true,
            map: true,
            crawl: true,
            offline_challenges: true,
        }
    }
}

/// Feature toggles for live documentation lookup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocsFeatureConfig {
    /// Enable `bs docs`.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Prefer `/llms.txt` indexing when available.
    #[serde(default = "default_true")]
    pub llms_txt: bool,
}

impl Default for DocsFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            llms_txt: true,
        }
    }
}

/// Feature toggles for research, papers, datasets, and books.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResearchFeatureConfig {
    /// Enable `bs research`.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Enable academic papers (`bs papers`).
    #[serde(default = "default_true")]
    pub papers: bool,
    /// Enable zero-key datasets (`bs dataset`).
    #[serde(default = "default_true")]
    pub dataset: bool,
    /// Enable open-access books (`bs books`).
    #[serde(default = "default_true")]
    pub books: bool,
}

impl Default for ResearchFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            papers: true,
            dataset: true,
            books: true,
        }
    }
}

/// Feature toggles for 3-tier job search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JobsFeatureConfig {
    /// Enable `bs jobs`.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Query public ATS APIs.
    #[serde(default = "default_true")]
    pub ats: bool,
    /// Query free job feeds.
    #[serde(default = "default_true")]
    pub feeds: bool,
    /// Query regional job boards.
    #[serde(default = "default_true")]
    pub regional: bool,
}

impl Default for JobsFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ats: true,
            feeds: true,
            regional: true,
        }
    }
}

/// Feature toggles for news, social platforms, trend radar, and intent discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialFeatureConfig {
    /// Master toggle for social & news commands.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Enable `bs news`.
    #[serde(default = "default_true")]
    pub news: bool,
    /// Enable `bs reddit`.
    #[serde(default = "default_true")]
    pub reddit: bool,
    /// Enable `bs youtube`.
    #[serde(default = "default_true")]
    pub youtube: bool,
    /// Enable `bs x` (off by default to keep noise low).
    pub x: bool,
    /// Enable `bs linkedin` (off by default).
    pub linkedin: bool,
    /// Enable `bs insta` (off by default).
    pub insta: bool,
    /// Enable `bs tiktok` (off by default).
    pub tiktok: bool,
    /// Enable `bs doomscroll`.
    #[serde(default = "default_true")]
    pub doomscroll: bool,
    /// Enable `bs intent`.
    #[serde(default = "default_true")]
    pub intent: bool,
}

impl Default for SocialFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            news: true,
            reddit: true,
            youtube: true,
            x: false,
            linkedin: false,
            insta: false,
            tiktok: false,
            doomscroll: true,
            intent: true,
        }
    }
}

/// Feature toggles for unified SEO/GEO/AEO auditing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AuditFeatureConfig {
    /// Enable `bs audit`.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Run SEO checks.
    #[serde(default = "default_true")]
    pub seo: bool,
    /// Run GEO (generative engine optimization) checks.
    #[serde(default = "default_true")]
    pub geo: bool,
    /// Run AEO (answer engine optimization) checks.
    #[serde(default = "default_true")]
    pub aeo: bool,
}

impl Default for AuditFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            seo: true,
            geo: true,
            aeo: true,
        }
    }
}

/// Feature toggles for OSINT / hunter utilities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HunterFeatureConfig {
    /// Enable `bs osint` / `bs hunter`.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Enable username handle checks.
    #[serde(default = "default_true")]
    pub handles: bool,
    /// Enable RDAP lookups.
    #[serde(default = "default_true")]
    pub rdap: bool,
    /// Enable passive subdomain discovery.
    #[serde(default = "default_true")]
    pub subdomains: bool,
    /// Enable technology fingerprinting.
    #[serde(default = "default_true")]
    pub tech: bool,
    /// Enable threat-intel IOC feed checks.
    #[serde(default = "default_true")]
    pub ioc: bool,
}

impl Default for HunterFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            handles: true,
            rdap: true,
            subdomains: true,
            tech: true,
            ioc: true,
        }
    }
}

/// Feature toggles for local file search, live watch, and AI session search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LocalFeatureConfig {
    /// Enable `bs local` (off by default for privacy / least privilege).
    pub enabled: bool,
    /// Enable filesystem live watching.
    pub watch: bool,
    /// Enable local AI session indexing.
    pub ai_sessions: bool,
}

/// Feature toggles for design, UI, colors, fonts, media, and free directories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesignFeatureConfig {
    /// Enable `bs design`.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Enable `bs ui`.
    #[serde(default = "default_true")]
    pub ui: bool,
    /// Enable `bs colors`.
    #[serde(default = "default_true")]
    pub colors: bool,
    /// Enable `bs fonts`.
    #[serde(default = "default_true")]
    pub fonts: bool,
    /// Enable `bs media`.
    #[serde(default = "default_true")]
    pub media: bool,
    /// Enable `bs apis`.
    #[serde(default = "default_true")]
    pub apis: bool,
    /// Enable `bs free`.
    #[serde(default = "default_true")]
    pub free: bool,
}

impl Default for DesignFeatureConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ui: true,
            colors: true,
            fonts: true,
            media: true,
            apis: true,
            free: true,
        }
    }
}

/// Per-feature and subfeature configuration toggles.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FeatureConfig {
    /// Web search toggles.
    pub search: SearchFeatureConfig,
    /// Fetch, extract, map, and crawl toggles.
    pub fetch: FetchFeatureConfig,
    /// Live documentation lookup toggles.
    pub docs: DocsFeatureConfig,
    /// Research, papers, datasets, and books toggles.
    pub research: ResearchFeatureConfig,
    /// Job search toggles.
    pub jobs: JobsFeatureConfig,
    /// Social and news toggles.
    pub social: SocialFeatureConfig,
    /// SEO/GEO/AEO audit toggles.
    pub audit: AuditFeatureConfig,
    /// OSINT / hunter toggles.
    pub hunter: HunterFeatureConfig,
    /// Local search toggles.
    pub local: LocalFeatureConfig,
    /// Design, UI, colors, fonts, and media toggles.
    pub design: DesignFeatureConfig,
}

/// Default output formatting preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputConfig {
    /// Emit JSON by default when supported.
    pub json: bool,
    /// Prefer compact token-saving output by default.
    #[serde(default = "default_true")]
    pub lean: bool,
    /// Allow ANSI colors in TTY output (still overridden by `NO_COLOR`).
    #[serde(default = "default_true")]
    pub ansi: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            json: false,
            lean: true,
            ansi: true,
        }
    }
}

/// Outbound hook configuration (SSRF-validated).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HooksConfig {
    /// Optional public HTTPS/HTTP webhook URL (localhost/private/link-local IPs rejected).
    pub webhook_url: Option<String>,
}

/// Optional local-AI configuration (defaults to `off` with zero extra footprint).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalAiConfig {
    /// Compute tier (`off`, `low`, `medium`, `high`).
    pub tier: LocalAiTier,
    /// Optional path to local extraction/retrieval model or binary.
    pub extract_model_path: Option<PathBuf>,
    /// Optional path to local vision/layout model or binary.
    pub vision_model_path: Option<PathBuf>,
    /// Allow local OCR fallback when text extraction is empty.
    pub ocr_fallback: bool,
}

/// Persistent Beast Search CLI/MCP configuration stored as `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BsConfig {
    /// Active MCP tool exposure mode (`lean`, `full`, or `custom`).
    pub mcp_mode: ConfigMcpMode,
    /// Enabled MCP tool names when `mcp_mode = "custom"`.
    pub enabled_tools: Vec<String>,
    /// Allowed local filesystem roots for local document/file access.
    pub allow_local_roots: Vec<PathBuf>,
    /// Per-feature and subfeature toggles.
    #[serde(default)]
    pub features: FeatureConfig,
    /// Output formatting defaults (`json`, `lean`, `ansi`).
    #[serde(default)]
    pub output: OutputConfig,
    /// Outbound hook settings (`webhook_url`).
    #[serde(default)]
    pub hooks: HooksConfig,
    /// Optional local-AI configuration (`tier`, `extract_model_path`, `vision_model_path`, `ocr_fallback`).
    #[serde(default)]
    pub local_ai: LocalAiConfig,
    /// Whether the one-time onboarding hint has been shown/acknowledged.
    #[serde(default)]
    pub first_run_seen: bool,
    /// Optional number of sessions to wait before showing the onboarding hint again.
    #[serde(default)]
    pub remind_after_sessions: Option<u32>,
}

impl Default for BsConfig {
    fn default() -> Self {
        Self {
            mcp_mode: ConfigMcpMode::Lean,
            enabled_tools: DEFAULT_LEAN_TOOLS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            allow_local_roots: Vec::new(),
            features: FeatureConfig::default(),
            output: OutputConfig::default(),
            hooks: HooksConfig::default(),
            local_ai: LocalAiConfig::default(),
            first_run_seen: false,
            remind_after_sessions: None,
        }
    }
}

impl BsConfig {
    /// Loads configuration from the OS-specific default `config.toml` path.
    pub fn load() -> Result<Self> {
        let path = default_config_path()?;
        Self::load_from(&path)
    }

    /// Loads configuration from `path`, returning [`BsConfig::default`] if the file does not exist.
    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)?;
        if raw.trim().is_empty() {
            return Ok(Self::default());
        }
        warn_legacy_local_ai_keys(&raw, path);
        let mut cfg: Self = match toml::from_str(&raw) {
            Ok(parsed) => parsed,
            Err(orig_err) => {
                // Never crash on removed/invalid legacy `local_ai.*` keys: strip `[local_ai]` and retry.
                let mut val: toml::Value = toml::from_str(&raw).map_err(|_| {
                    BeastError::Config(format!("invalid TOML in {}: {orig_err}", path.display()))
                })?;
                if let Some(table) = val.as_table_mut()
                    && table.remove("local_ai").is_some()
                {
                    eprintln!(
                        "warn [config] ignored invalid legacy [local_ai] section in {}",
                        path.display()
                    );
                    val.try_into().map_err(|e| {
                        BeastError::Config(format!("invalid TOML in {}: {e}", path.display()))
                    })?
                } else {
                    return Err(BeastError::Config(format!(
                        "invalid TOML in {}: {orig_err}",
                        path.display()
                    )));
                }
            }
        };
        cfg.enabled_tools = migrate_legacy_tools(&cfg.enabled_tools);
        cfg.local_ai = LocalAiConfig::default();
        Ok(cfg)
    }

    /// Saves configuration to the OS-specific default `config.toml` path.
    pub fn save(&self) -> Result<PathBuf> {
        let path = default_config_path()?;
        self.save_to(&path)?;
        Ok(path)
    }

    /// Atomically serializes and writes configuration to `path`, keeping a `.bak` backup
    /// when overwriting an existing file.
    ///
    /// Note: synchronous callers perform lexical SSRF validation via [`validate_webhook_url`].
    /// Async production save paths should prefer [`BsConfig::save_to_verified`], which also
    /// performs live DNS resolution and IP pinning via [`validate_webhook_url_dns`].
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(url) = self.hooks.webhook_url.as_deref() {
            validate_webhook_url(url)?;
        }
        let rendered = toml::to_string_pretty(self)
            .map_err(|e| BeastError::Config(format!("failed to serialize config: {e}")))?;
        atomic_write_with_backup(path, &rendered)
    }

    /// Saves configuration to `path` after verifying any configured `hooks.webhook_url` with
    /// full lexical + live DNS SSRF pinning ([`validate_webhook_url_dns`]).
    pub async fn save_to_verified(&self, path: &Path) -> Result<()> {
        if let Some(url) = self.hooks.webhook_url.as_deref() {
            validate_webhook_url_dns(url).await?;
        }
        self.save_to(path)
    }

    /// Resets `path` to [`BsConfig::default`] and writes it to disk atomically (with `.bak`).
    pub fn reset_at(path: &Path) -> Result<Self> {
        let cfg = Self::default();
        cfg.save_to(path)?;
        Ok(cfg)
    }

    /// Returns the effective tool list for the configured `mcp_mode`.
    #[must_use]
    pub fn effective_tools(&self) -> Vec<String> {
        match self.mcp_mode {
            ConfigMcpMode::Lean => DEFAULT_LEAN_TOOLS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            ConfigMcpMode::Full => AVAILABLE_TOOLS
                .iter()
                .map(|(name, _)| (*name).to_string())
                .collect(),
            ConfigMcpMode::Custom => migrate_legacy_tools(&self.enabled_tools),
        }
    }
}

const LEGACY_LOCAL_AI_KEYS: &[&str] = &[
    "tier",
    "extract_model_path",
    "vision_model_path",
    "ocr_fallback",
];

fn warn_legacy_local_ai_keys(raw: &str, path: &Path) {
    let Ok(val) = toml::from_str::<toml::Value>(raw) else {
        return;
    };
    let Some(table) = val.get("local_ai").and_then(toml::Value::as_table) else {
        return;
    };
    for &key in LEGACY_LOCAL_AI_KEYS {
        if table.contains_key(key) {
            eprintln!(
                "warn [config] legacy key 'local_ai.{key}' in {} is deprecated and ignored",
                path.display()
            );
        }
    }
}

/// Validates a webhook URL against common SSRF targets using [`bs_core::ssrf::validate_public_http_url`].
///
/// Blocks non-`http(s)` schemes, embedded userinfo, `localhost` / `.local` / `.internal` /
/// `metadata.*` hostnames, Azure WireServer (`168.63.129.16`), private / loopback / link-local /
/// unspecified / CGNAT / multicast IP literals (including IPv4-mapped IPv6, NAT64, 6to4, RFC 9637
/// `3fff::/20`, ORCHIDv2 `2001:20::/28`), and obfuscated numeric/octal/hex IPv4 forms.
pub fn validate_webhook_url(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BeastError::Config("webhook_url cannot be empty".into()));
    }
    bs_core::ssrf::validate_public_http_url(trimmed)
        .map_err(|e| BeastError::Config(format!("webhook_url rejected (SSRF protection): {e}")))?;
    Ok(trimmed.to_string())
}

/// Validates a webhook URL both lexically (via [`validate_webhook_url`]) and by resolving DNS
/// through `resolver` so every returned A/AAAA record passes [`bs_core::ssrf::is_public_ip`] and
/// is pinned inside [`bs_core::resolver::PinnedResolver`] against DNS rebinding.
pub async fn validate_webhook_url_with_resolver(
    raw: &str,
    resolver: &bs_core::resolver::PinnedResolver,
) -> Result<(bs_core::ssrf::ValidatedUrl, Vec<std::net::SocketAddr>)> {
    let trimmed = validate_webhook_url(raw)?;
    resolver
        .validate_and_pin(&trimmed)
        .await
        .map_err(|e| BeastError::Config(format!("webhook_url rejected (DNS/SSRF check): {e}")))
}

/// Validates a webhook URL with full lexical SSRF checks plus live system DNS resolution and
/// IP pinning via [`bs_core::resolver::PinnedResolver`].
pub async fn validate_webhook_url_dns(raw: &str) -> Result<String> {
    let resolver = bs_core::resolver::PinnedResolver::new();
    let (validated, _) = validate_webhook_url_with_resolver(raw, &resolver).await?;
    Ok(validated.as_str().to_string())
}

fn parse_bool(raw: &str) -> Result<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Ok(true),
        "false" | "0" | "no" | "off" => Ok(false),
        other => Err(BeastError::Config(format!(
            "invalid boolean '{other}' (expected true/false, on/off, yes/no, or 1/0)"
        ))),
    }
}

fn fmt_opt_str(val: &Option<String>) -> String {
    val.clone().unwrap_or_default()
}

/// Returns all known dot-keys and their current values from `cfg`.
#[must_use]
#[optimize(size)]
pub fn config_list_from(cfg: &BsConfig) -> Vec<(String, String)> {
    let roots = cfg
        .allow_local_roots
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(",");
    vec![
        ("mcp_mode".into(), cfg.mcp_mode.to_string()),
        ("enabled_tools".into(), cfg.enabled_tools.join(",")),
        ("allow_local_roots".into(), roots),
        (
            "features.search.enabled".into(),
            cfg.features.search.enabled.to_string(),
        ),
        (
            "features.search.batch".into(),
            cfg.features.search.batch.to_string(),
        ),
        (
            "features.search.safe_search".into(),
            cfg.features.search.safe_search.to_string(),
        ),
        (
            "features.fetch.enabled".into(),
            cfg.features.fetch.enabled.to_string(),
        ),
        (
            "features.fetch.extract".into(),
            cfg.features.fetch.extract.to_string(),
        ),
        (
            "features.fetch.map".into(),
            cfg.features.fetch.map.to_string(),
        ),
        (
            "features.fetch.crawl".into(),
            cfg.features.fetch.crawl.to_string(),
        ),
        (
            "features.fetch.offline_challenges".into(),
            cfg.features.fetch.offline_challenges.to_string(),
        ),
        (
            "features.docs.enabled".into(),
            cfg.features.docs.enabled.to_string(),
        ),
        (
            "features.docs.llms_txt".into(),
            cfg.features.docs.llms_txt.to_string(),
        ),
        (
            "features.research.enabled".into(),
            cfg.features.research.enabled.to_string(),
        ),
        (
            "features.research.papers".into(),
            cfg.features.research.papers.to_string(),
        ),
        (
            "features.research.dataset".into(),
            cfg.features.research.dataset.to_string(),
        ),
        (
            "features.research.books".into(),
            cfg.features.research.books.to_string(),
        ),
        (
            "features.jobs.enabled".into(),
            cfg.features.jobs.enabled.to_string(),
        ),
        (
            "features.jobs.ats".into(),
            cfg.features.jobs.ats.to_string(),
        ),
        (
            "features.jobs.feeds".into(),
            cfg.features.jobs.feeds.to_string(),
        ),
        (
            "features.jobs.regional".into(),
            cfg.features.jobs.regional.to_string(),
        ),
        (
            "features.social.enabled".into(),
            cfg.features.social.enabled.to_string(),
        ),
        (
            "features.social.news".into(),
            cfg.features.social.news.to_string(),
        ),
        (
            "features.social.reddit".into(),
            cfg.features.social.reddit.to_string(),
        ),
        (
            "features.social.youtube".into(),
            cfg.features.social.youtube.to_string(),
        ),
        (
            "features.social.x".into(),
            cfg.features.social.x.to_string(),
        ),
        (
            "features.social.linkedin".into(),
            cfg.features.social.linkedin.to_string(),
        ),
        (
            "features.social.insta".into(),
            cfg.features.social.insta.to_string(),
        ),
        (
            "features.social.tiktok".into(),
            cfg.features.social.tiktok.to_string(),
        ),
        (
            "features.social.doomscroll".into(),
            cfg.features.social.doomscroll.to_string(),
        ),
        (
            "features.social.intent".into(),
            cfg.features.social.intent.to_string(),
        ),
        (
            "features.audit.enabled".into(),
            cfg.features.audit.enabled.to_string(),
        ),
        (
            "features.audit.seo".into(),
            cfg.features.audit.seo.to_string(),
        ),
        (
            "features.audit.geo".into(),
            cfg.features.audit.geo.to_string(),
        ),
        (
            "features.audit.aeo".into(),
            cfg.features.audit.aeo.to_string(),
        ),
        (
            "features.hunter.enabled".into(),
            cfg.features.hunter.enabled.to_string(),
        ),
        (
            "features.hunter.handles".into(),
            cfg.features.hunter.handles.to_string(),
        ),
        (
            "features.hunter.rdap".into(),
            cfg.features.hunter.rdap.to_string(),
        ),
        (
            "features.hunter.subdomains".into(),
            cfg.features.hunter.subdomains.to_string(),
        ),
        (
            "features.hunter.tech".into(),
            cfg.features.hunter.tech.to_string(),
        ),
        (
            "features.hunter.ioc".into(),
            cfg.features.hunter.ioc.to_string(),
        ),
        (
            "features.local.enabled".into(),
            cfg.features.local.enabled.to_string(),
        ),
        (
            "features.local.watch".into(),
            cfg.features.local.watch.to_string(),
        ),
        (
            "features.local.ai_sessions".into(),
            cfg.features.local.ai_sessions.to_string(),
        ),
        (
            "features.design.enabled".into(),
            cfg.features.design.enabled.to_string(),
        ),
        (
            "features.design.ui".into(),
            cfg.features.design.ui.to_string(),
        ),
        (
            "features.design.colors".into(),
            cfg.features.design.colors.to_string(),
        ),
        (
            "features.design.fonts".into(),
            cfg.features.design.fonts.to_string(),
        ),
        (
            "features.design.media".into(),
            cfg.features.design.media.to_string(),
        ),
        (
            "features.design.apis".into(),
            cfg.features.design.apis.to_string(),
        ),
        (
            "features.design.free".into(),
            cfg.features.design.free.to_string(),
        ),
        ("output.json".into(), cfg.output.json.to_string()),
        ("output.lean".into(), cfg.output.lean.to_string()),
        ("output.ansi".into(), cfg.output.ansi.to_string()),
        (
            "hooks.webhook_url".into(),
            fmt_opt_str(&cfg.hooks.webhook_url),
        ),
        ("first_run_seen".into(), cfg.first_run_seen.to_string()),
        (
            "remind_after_sessions".into(),
            cfg.remind_after_sessions
                .map(|n| n.to_string())
                .unwrap_or_default(),
        ),
    ]
}

fn normalize_key_alias(key: &str) -> String {
    match key.trim().to_ascii_lowercase().as_str() {
        "mode" => "mcp_mode".to_string(),
        "tools" => "enabled_tools".to_string(),
        "roots" | "allow-local-root" => "allow_local_roots".to_string(),
        other => other.to_string(),
    }
}

/// Reads a single dot-key value from an in-memory [`BsConfig`].
pub fn config_get_from(cfg: &BsConfig, key: &str) -> Result<String> {
    let canonical = normalize_key_alias(key);
    config_list_from(cfg)
        .into_iter()
        .find_map(|(k, v)| (k == canonical).then_some(v))
        .ok_or_else(|| BeastError::Config(format!("unknown config key '{key}'")))
}

/// Mutates a single dot-key value in an in-memory [`BsConfig`] with validation.
pub fn config_set_in(cfg: &mut BsConfig, key: &str, val: &str) -> Result<()> {
    let canonical = normalize_key_alias(key);
    match canonical.as_str() {
        "mcp_mode" => {
            cfg.mcp_mode = match val.trim().to_ascii_lowercase().as_str() {
                "lean" => ConfigMcpMode::Lean,
                "full" => ConfigMcpMode::Full,
                "custom" => ConfigMcpMode::Custom,
                other => {
                    return Err(BeastError::Config(format!(
                        "unknown mcp_mode '{other}' (expected lean, full, or custom)"
                    )));
                }
            };
            if cfg.mcp_mode != ConfigMcpMode::Custom {
                cfg.enabled_tools = cfg.effective_tools();
            }
        }
        "enabled_tools" => {
            let tools: Vec<String> = val
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            validate_tools(&tools)?;
            cfg.enabled_tools = tools;
            cfg.mcp_mode = ConfigMcpMode::Custom;
        }
        "allow_local_roots" => {
            cfg.allow_local_roots = val
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
        }
        "features.search.enabled" => cfg.features.search.enabled = parse_bool(val)?,
        "features.search.batch" => cfg.features.search.batch = parse_bool(val)?,
        "features.search.safe_search" => cfg.features.search.safe_search = parse_bool(val)?,
        "features.fetch.enabled" => cfg.features.fetch.enabled = parse_bool(val)?,
        "features.fetch.extract" => cfg.features.fetch.extract = parse_bool(val)?,
        "features.fetch.map" => cfg.features.fetch.map = parse_bool(val)?,
        "features.fetch.crawl" => cfg.features.fetch.crawl = parse_bool(val)?,
        "features.fetch.offline_challenges" => {
            cfg.features.fetch.offline_challenges = parse_bool(val)?
        }
        "features.docs.enabled" => cfg.features.docs.enabled = parse_bool(val)?,
        "features.docs.llms_txt" => cfg.features.docs.llms_txt = parse_bool(val)?,
        "features.research.enabled" => cfg.features.research.enabled = parse_bool(val)?,
        "features.research.papers" => cfg.features.research.papers = parse_bool(val)?,
        "features.research.dataset" => cfg.features.research.dataset = parse_bool(val)?,
        "features.research.books" => cfg.features.research.books = parse_bool(val)?,
        "features.jobs.enabled" => cfg.features.jobs.enabled = parse_bool(val)?,
        "features.jobs.ats" => cfg.features.jobs.ats = parse_bool(val)?,
        "features.jobs.feeds" => cfg.features.jobs.feeds = parse_bool(val)?,
        "features.jobs.regional" => cfg.features.jobs.regional = parse_bool(val)?,
        "features.social.enabled" => cfg.features.social.enabled = parse_bool(val)?,
        "features.social.news" => cfg.features.social.news = parse_bool(val)?,
        "features.social.reddit" => cfg.features.social.reddit = parse_bool(val)?,
        "features.social.youtube" => cfg.features.social.youtube = parse_bool(val)?,
        "features.social.x" => cfg.features.social.x = parse_bool(val)?,
        "features.social.linkedin" => cfg.features.social.linkedin = parse_bool(val)?,
        "features.social.insta" => cfg.features.social.insta = parse_bool(val)?,
        "features.social.tiktok" => cfg.features.social.tiktok = parse_bool(val)?,
        "features.social.doomscroll" => cfg.features.social.doomscroll = parse_bool(val)?,
        "features.social.intent" => cfg.features.social.intent = parse_bool(val)?,
        "features.audit.enabled" => cfg.features.audit.enabled = parse_bool(val)?,
        "features.audit.seo" => cfg.features.audit.seo = parse_bool(val)?,
        "features.audit.geo" => cfg.features.audit.geo = parse_bool(val)?,
        "features.audit.aeo" => cfg.features.audit.aeo = parse_bool(val)?,
        "features.hunter.enabled" => cfg.features.hunter.enabled = parse_bool(val)?,
        "features.hunter.handles" => cfg.features.hunter.handles = parse_bool(val)?,
        "features.hunter.rdap" => cfg.features.hunter.rdap = parse_bool(val)?,
        "features.hunter.subdomains" => cfg.features.hunter.subdomains = parse_bool(val)?,
        "features.hunter.tech" => cfg.features.hunter.tech = parse_bool(val)?,
        "features.hunter.ioc" => cfg.features.hunter.ioc = parse_bool(val)?,
        "features.local.enabled" => cfg.features.local.enabled = parse_bool(val)?,
        "features.local.watch" => cfg.features.local.watch = parse_bool(val)?,
        "features.local.ai_sessions" => cfg.features.local.ai_sessions = parse_bool(val)?,
        "features.design.enabled" => cfg.features.design.enabled = parse_bool(val)?,
        "features.design.ui" => cfg.features.design.ui = parse_bool(val)?,
        "features.design.colors" => cfg.features.design.colors = parse_bool(val)?,
        "features.design.fonts" => cfg.features.design.fonts = parse_bool(val)?,
        "features.design.media" => cfg.features.design.media = parse_bool(val)?,
        "features.design.apis" => cfg.features.design.apis = parse_bool(val)?,
        "features.design.free" => cfg.features.design.free = parse_bool(val)?,
        "output.json" => cfg.output.json = parse_bool(val)?,
        "output.lean" => cfg.output.lean = parse_bool(val)?,
        "output.ansi" => cfg.output.ansi = parse_bool(val)?,
        "hooks.webhook_url" => {
            let trimmed = val.trim();
            if trimmed.is_empty()
                || matches!(
                    trimmed.to_ascii_lowercase().as_str(),
                    "none" | "null" | "off"
                )
            {
                cfg.hooks.webhook_url = None;
            } else {
                cfg.hooks.webhook_url = Some(validate_webhook_url(trimmed)?);
            }
        }
        "local_ai.tier"
        | "local_ai.extract_model_path"
        | "local_ai.vision_model_path"
        | "local_ai.ocr_fallback" => {
            return Err(BeastError::Config(format!(
                "config key '{key}' is deprecated and ignored; local_ai settings are no longer mutable"
            )));
        }
        "first_run_seen" => cfg.first_run_seen = parse_bool(val)?,
        "remind_after_sessions" => {
            let trimmed = val.trim();
            if trimmed.is_empty()
                || matches!(
                    trimmed.to_ascii_lowercase().as_str(),
                    "none" | "null" | "off"
                )
            {
                cfg.remind_after_sessions = None;
            } else {
                let parsed = trimmed.parse::<u32>().map_err(|_| {
                    BeastError::Config(format!(
                        "invalid remind_after_sessions '{val}' (expected non-negative integer or none)"
                    ))
                })?;
                cfg.remind_after_sessions = Some(parsed);
            }
        }
        _ => return Err(BeastError::Config(format!("unknown config key '{key}'"))),
    }
    Ok(())
}

/// Computes a concise `"What I'll change"` diff between two configs.
#[must_use]
pub fn diff_summary(before: &BsConfig, after: &BsConfig) -> Vec<String> {
    let b = config_list_from(before);
    let a = config_list_from(after);
    let mut changes = Vec::new();
    for ((k, bv), (_, av)) in b.into_iter().zip(a) {
        if bv != av {
            changes.push(format!("{k}: {bv} -> {av}"));
        }
    }
    changes
}

/// Non-interactive helper: reads `key` from the persisted `config.toml`.
pub fn config_get(key: &str) -> Result<String> {
    let cfg = BsConfig::load()?;
    config_get_from(&cfg, key)
}

/// Non-interactive helper: updates `key` to `val` and saves `config.toml` atomically (with `.bak`).
///
/// For `hooks.webhook_url`, prefer [`config_set_verified`] in async production paths so DNS
/// resolution and IP pinning are enforced via [`validate_webhook_url_dns`].
pub fn config_set(key: &str, val: &str) -> Result<PathBuf> {
    let path = default_config_path()?;
    let mut cfg = BsConfig::load_from(&path)?;
    config_set_in(&mut cfg, key, val)?;
    cfg.save_to(&path)?;
    Ok(path)
}

/// Async helper: validates `hooks.webhook_url` with full DNS + SSRF pinning
/// ([`validate_webhook_url_dns`]) before updating `key` to `val` and saving `config.toml`.
pub async fn config_set_verified(key: &str, val: &str) -> Result<PathBuf> {
    let canonical = normalize_key_alias(key);
    if canonical == "hooks.webhook_url" {
        let trimmed = val.trim();
        if !trimmed.is_empty()
            && !matches!(
                trimmed.to_ascii_lowercase().as_str(),
                "none" | "null" | "off"
            )
        {
            validate_webhook_url_dns(trimmed).await?;
        }
    }
    config_set(key, val)
}

/// Non-interactive helper: lists all `(key, value)` pairs from the persisted `config.toml`.
pub fn config_list() -> Result<Vec<(String, String)>> {
    let cfg = BsConfig::load()?;
    Ok(config_list_from(&cfg))
}

/// Formats `config_list` pairs as either a JSON object (`as_json = true`) or `key = value` lines,
/// passing the output through the shared CLI `--max-chars` / `--budget-tokens` truncator.
#[must_use]
pub fn format_config_list(pairs: &[(String, String)], as_json: bool) -> String {
    if as_json {
        let map: serde_json::Map<String, serde_json::Value> = pairs
            .iter()
            .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
            .collect();
        crate::wire::render_json_with_budget(&map, crate::wire::current_max_chars())
    } else {
        let raw = pairs
            .iter()
            .map(|(k, v)| format!("{k} = {v}"))
            .collect::<Vec<_>>()
            .join("\n");
        crate::wire::format_cli_output(&raw)
    }
}

/// Non-interactive helper: resets persisted `config.toml` to defaults atomically (with `.bak`).
pub fn config_reset() -> Result<(PathBuf, BsConfig)> {
    let path = default_config_path()?;
    let cfg = BsConfig::reset_at(&path)?;
    Ok((path, cfg))
}

/// Resolves the OS-appropriate `beast-search/config.toml` path using `std::env` only.
pub fn default_config_path() -> Result<PathBuf> {
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    config_path_with(xdg, home, appdata)
}

/// Deterministic helper for resolving `config.toml` from explicit environment directories.
pub fn config_path_with(
    xdg: Option<PathBuf>,
    home: Option<PathBuf>,
    appdata: Option<PathBuf>,
) -> Result<PathBuf> {
    let base = if cfg!(windows) {
        appdata
            .filter(|p| !p.as_os_str().is_empty())
            .or_else(|| xdg.filter(|p| !p.as_os_str().is_empty()))
            .or_else(|| home.map(|h| h.join(".config")))
    } else if cfg!(target_os = "macos") {
        xdg.filter(|p| !p.as_os_str().is_empty())
            .or_else(|| home.map(|h| h.join("Library").join("Application Support")))
    } else {
        xdg.filter(|p| !p.as_os_str().is_empty())
            .or_else(|| home.map(|h| h.join(".config")))
    };

    let dir = base
        .ok_or_else(|| BeastError::Config("could not determine OS config directory".to_string()))?;
    Ok(dir.join("beast-search").join("config.toml"))
}

/// Validates that all requested tool names are known [`AVAILABLE_TOOLS`] (accepting legacy aliases).
pub fn validate_tools(tools: &[String]) -> Result<()> {
    for tool in tools {
        let canonical = migrate_legacy_tool_name(tool);
        let known = AVAILABLE_TOOLS.iter().any(|(name, _)| *name == canonical);
        if !known {
            let valid = AVAILABLE_TOOLS
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(BeastError::Config(format!(
                "unknown tool '{tool}' (expected one of: {valid})"
            )));
        }
    }
    Ok(())
}

/// Executes `bs config` with optional CLI flags or the interactive Control Center in a TTY.
pub fn run_config(
    mode: Option<ConfigMcpMode>,
    tools: Option<Vec<String>>,
    allow_local_roots: Option<Vec<PathBuf>>,
    show: bool,
    reset: bool,
    as_json: bool,
) -> Result<()> {
    let path = default_config_path()?;

    if reset {
        let cfg = BsConfig::reset_at(&path)?;
        if as_json {
            let payload = serde_json::json!({
                "reset": true,
                "path": path,
                "config": cfg,
            });
            println!(
                "{}",
                serde_json::to_string_pretty(&payload).unwrap_or_default()
            );
        } else if colors_enabled() {
            println!(
                "{RUST_PRIMARY}reset{RESET} {} {RUST_SAGE}(mode={}){RESET}",
                path.display(),
                cfg.mcp_mode
            );
        } else {
            println!("reset {} (mode={})", path.display(), cfg.mcp_mode);
        }
        return Ok(());
    }

    let before = BsConfig::load_from(&path)?;
    let mut cfg = before.clone();
    let has_updates = mode.is_some() || tools.is_some() || allow_local_roots.is_some();

    if has_updates {
        if let Some(m) = mode {
            cfg.mcp_mode = m;
            if m != ConfigMcpMode::Custom {
                cfg.enabled_tools = cfg.effective_tools();
            }
        }
        if let Some(t) = tools {
            validate_tools(&t)?;
            cfg.enabled_tools = t;
            if mode.is_none() {
                cfg.mcp_mode = ConfigMcpMode::Custom;
            }
        }
        if let Some(roots) = allow_local_roots {
            cfg.allow_local_roots = roots;
        }
        cfg.save_to(&path)?;
        if as_json {
            let payload = serde_json::json!({
                "path": path,
                "config": cfg,
            });
            println!(
                "{}",
                serde_json::to_string_pretty(&payload).unwrap_or_default()
            );
        } else {
            print_config(&path, &cfg);
        }
        return Ok(());
    }

    if as_json {
        let payload = serde_json::json!({
            "path": path,
            "config": cfg,
        });
        println!(
            "{}",
            crate::wire::render_json_with_budget(&payload, crate::wire::current_max_chars())
        );
        return Ok(());
    }

    if show || !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        print_config(&path, &cfg);
        return Ok(());
    }

    // Progressive-disclosure Control Center (6 items max, jump links included)
    let section = select_one(
        "Beast Search Control Center:",
        vec![
            SelectItem::new(
                "mcp",
                "MCP Mode & Tools",
                "Why ON: controls tools exposed to AI clients. Why OFF: keeps current profile. [fewest tokens] [0 MB]",
                false,
            ),
            SelectItem::new(
                "features",
                "Feature Groups",
                "Why ON: toggle search, docs, research, social, audit, hunter, local. [0 MB]",
                false,
            ),
            SelectItem::new(
                "output_ai",
                "Output & Local AI",
                "Why ON: set JSON/lean/ANSI defaults or local AI tier (default off). [0 MB..~20 MB]",
                false,
            ),
            SelectItem::new(
                "install-mcp",
                "Jump: Install MCP",
                "Run `bs install-mcp` to register detected IDEs or copy manual snippet.",
                false,
            ),
            SelectItem::new(
                "doctor",
                "Jump: Diagnostics",
                "Show config path and health check command (`bs doctor`).",
                false,
            ),
            SelectItem::new(
                "reset",
                "Reset Defaults",
                "Restore default config.toml (previous file saved as .bak). Use `bs uninstall` to remove IDE links.",
                false,
            ),
        ],
        0,
    )?;

    match section.as_str() {
        "install-mcp" => {
            println!("Run: bs install-mcp (or bs install-mcp --dry-run to preview)");
            return Ok(());
        }
        "doctor" => {
            println!("Config path: {}", path.display());
            println!("Run: bs doctor");
            return Ok(());
        }
        "reset" => {
            let reset_cfg = BsConfig::reset_at(&path)?;
            println!(
                "Reset {} to defaults (backup saved if file existed).",
                path.display()
            );
            print_config(&path, &reset_cfg);
            return Ok(());
        }
        "mcp" => {
            let default_idx = match cfg.mcp_mode {
                ConfigMcpMode::Lean => 0,
                ConfigMcpMode::Full => 1,
                ConfigMcpMode::Custom => 2,
            };
            let mode_choice = select_one(
                "Configure MCP tool exposure:",
                vec![
                    SelectItem::new(
                        "lean",
                        "Lean (default)",
                        "Why ON: search + fetch only. Why OFF: hides extra tools. [fewest tokens] [0 MB]",
                        false,
                    ),
                    SelectItem::new(
                        "full",
                        "Full",
                        "Why ON: all tools visible. Why OFF: larger context window. [0 MB]",
                        false,
                    ),
                    SelectItem::new(
                        "custom",
                        "Custom",
                        "Why ON: exact tool subset. Why OFF: 1 extra step. [0 MB]",
                        false,
                    ),
                ],
                default_idx,
            )?;
            cfg.mcp_mode = match mode_choice.as_str() {
                "full" => ConfigMcpMode::Full,
                "custom" => ConfigMcpMode::Custom,
                _ => ConfigMcpMode::Lean,
            };
            if cfg.mcp_mode == ConfigMcpMode::Custom {
                let items: Vec<SelectItem> = AVAILABLE_TOOLS
                    .iter()
                    .map(|(name, desc)| {
                        let checked = cfg.enabled_tools.iter().any(|t| t == name);
                        SelectItem::new(*name, *name, *desc, checked)
                    })
                    .collect();
                cfg.enabled_tools = multi_select("Select enabled MCP tools:", items)?;
            } else {
                cfg.enabled_tools = cfg.effective_tools();
            }
        }
        "features" => {
            let items = vec![
                SelectItem::new(
                    "search",
                    "Search & Fetch",
                    "Why ON: core web search & markdown fetch. [0 MB]",
                    cfg.features.search.enabled,
                ),
                SelectItem::new(
                    "docs",
                    "Docs & Research",
                    "Why ON: live docs, papers, datasets, books. [0 MB]",
                    cfg.features.docs.enabled && cfg.features.research.enabled,
                ),
                SelectItem::new(
                    "jobs",
                    "Jobs",
                    "Why ON: ATS APIs, free feeds, regional boards. [0 MB]",
                    cfg.features.jobs.enabled,
                ),
                SelectItem::new(
                    "social",
                    "Social & News",
                    "Why ON: news, Reddit, YouTube, trends. [0 MB]",
                    cfg.features.social.enabled,
                ),
                SelectItem::new(
                    "audit_hunter",
                    "Audit & Hunter",
                    "Why ON: SEO/GEO/AEO audit & OSINT tools. [0 MB]",
                    cfg.features.audit.enabled && cfg.features.hunter.enabled,
                ),
                SelectItem::new(
                    "local",
                    "Local Files",
                    "Why OFF: privacy-first default. Why ON: local file/session search. [0 MB]",
                    cfg.features.local.enabled,
                ),
                SelectItem::new(
                    "design",
                    "Design / UI / Colors",
                    "Why ON: design tokens, UI catalog, colors, fonts. [0 MB]",
                    cfg.features.design.enabled,
                ),
            ];
            let selected = multi_select("Toggle feature groups:", items)?;
            let has = |id: &str| selected.iter().any(|s| s == id);
            cfg.features.search.enabled = has("search");
            cfg.features.fetch.enabled = has("search");
            cfg.features.docs.enabled = has("docs");
            cfg.features.research.enabled = has("docs");
            cfg.features.jobs.enabled = has("jobs");
            cfg.features.social.enabled = has("social");
            cfg.features.audit.enabled = has("audit_hunter");
            cfg.features.hunter.enabled = has("audit_hunter");
            cfg.features.local.enabled = has("local");
            cfg.features.design.enabled = has("design");
        }
        "output_ai" => {
            let tier_idx = match cfg.local_ai.tier {
                LocalAiTier::Off => 0,
                LocalAiTier::Low => 1,
                LocalAiTier::Medium => 2,
                LocalAiTier::High => 3,
            };
            let tier = select_one(
                "Local AI tier (optional):",
                vec![
                    SelectItem::new(
                        "off",
                        "Off (default)",
                        "Why ON: zero downloads, instant startup. [0 MB]",
                        false,
                    ),
                    SelectItem::new(
                        "low",
                        "Low",
                        "Why ON: light local helper tier. [~20 MB]",
                        false,
                    ),
                    SelectItem::new(
                        "medium",
                        "Medium",
                        "Why ON: balanced local inference. [~80 MB]",
                        false,
                    ),
                    SelectItem::new(
                        "high",
                        "High",
                        "Why ON: maximum local quality. [~250+ MB]",
                        false,
                    ),
                ],
                tier_idx,
            )?;
            cfg.local_ai.tier = parse_local_ai_tier(&tier)?;
        }
        _ => return Ok(()),
    }

    let changes = diff_summary(&before, &cfg);
    if changes.is_empty() {
        println!("No changes made.");
        return Ok(());
    }

    println!("What I'll change ({}):", path.display());
    for line in &changes {
        println!("  - {line}");
    }
    let confirm = select_one(
        "Save changes atomically (previous file backed up to .bak)?",
        vec![
            SelectItem::new("save", "Save", "Write config.toml atomically", true),
            SelectItem::new("cancel", "Cancel", "Discard changes", false),
        ],
        0,
    )?;
    if confirm != "save" {
        println!("Cancelled. No files were modified.");
        return Ok(());
    }

    cfg.save_to(&path)?;
    print_config(&path, &cfg);
    Ok(())
}

fn print_config(path: &Path, cfg: &BsConfig) {
    if colors_enabled() {
        println!("{RUST_GOLD}# {}{RESET}", path.display());
    } else {
        println!("# {}", path.display());
    }
    let body = toml::to_string_pretty(cfg).unwrap_or_default();
    print!("{body}");
    if !body.ends_with('\n') {
        println!();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_toml_with_all_fields() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("beast-search").join("config.toml");

        let mut cfg = BsConfig {
            mcp_mode: ConfigMcpMode::Custom,
            enabled_tools: vec!["search".into(), "fetch".into(), "map".into()],
            allow_local_roots: vec![PathBuf::from("/tmp/docs")],
            ..BsConfig::default()
        };
        cfg.features.local.enabled = true;
        cfg.output.json = true;
        cfg.hooks.webhook_url = Some("https://hooks.example.com/events".into());
        cfg.first_run_seen = true;
        cfg.remind_after_sessions = Some(5);

        cfg.save_to(&path).unwrap();
        let loaded = BsConfig::load_from(&path).unwrap();
        assert_eq!(loaded, cfg);
        assert_eq!(loaded.effective_tools(), vec!["search", "fetch", "map"]);

        let reset = BsConfig::reset_at(&path).unwrap();
        assert_eq!(reset, BsConfig::default());
        assert_eq!(BsConfig::load_from(&path).unwrap(), BsConfig::default());
        // Atomic save should leave a .bak copy of the previous file.
        let bak = path.with_file_name("config.toml.bak");
        assert!(bak.is_file());
    }

    #[test]
    fn legacy_minimal_config_is_backwards_compatible() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            "mcp_mode = \"full\"\nenabled_tools = [\"search\", \"fetch\"]\nallow_local_roots = []\n",
        )
        .unwrap();

        let cfg = BsConfig::load_from(&path).unwrap();
        assert_eq!(cfg.mcp_mode, ConfigMcpMode::Full);
        assert!(cfg.features.search.enabled);
        assert!(cfg.features.docs.enabled);
        assert!(!cfg.features.local.enabled);
        assert!(cfg.output.lean);
        assert!(cfg.output.ansi);
        assert!(!cfg.output.json);
        assert_eq!(cfg.local_ai.tier, LocalAiTier::Off);
        assert!(!cfg.first_run_seen);
        assert!(cfg.remind_after_sessions.is_none());
        assert!(cfg.hooks.webhook_url.is_none());
    }

    #[test]
    fn missing_config_returns_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("nonexistent.toml");
        let cfg = BsConfig::load_from(&path).unwrap();
        assert_eq!(cfg.mcp_mode, ConfigMcpMode::Lean);
        assert_eq!(cfg.effective_tools(), vec!["search", "fetch"]);
    }

    #[test]
    fn dot_key_get_set_list_and_diff() {
        let before = BsConfig::default();
        let mut cfg = before.clone();

        config_set_in(&mut cfg, "features.social.x", "true").unwrap();
        config_set_in(&mut cfg, "output.json", "on").unwrap();
        assert!(config_set_in(&mut cfg, "local_ai.tier", "medium").is_err());
        assert!(config_set_in(&mut cfg, "local_ai.extract_model_path", "/tmp/ext.bin").is_err());
        assert!(config_set_in(&mut cfg, "local_ai.vision_model_path", "/tmp/vis.bin").is_err());
        assert!(config_set_in(&mut cfg, "local_ai.ocr_fallback", "true").is_err());
        config_set_in(&mut cfg, "first_run_seen", "true").unwrap();
        config_set_in(&mut cfg, "remind_after_sessions", "3").unwrap();
        config_set_in(&mut cfg, "hooks.webhook_url", "https://example.org/hook").unwrap();

        assert_eq!(config_get_from(&cfg, "features.social.x").unwrap(), "true");
        assert_eq!(config_get_from(&cfg, "output.json").unwrap(), "true");
        assert_eq!(config_get_from(&cfg, "first_run_seen").unwrap(), "true");
        assert_eq!(config_get_from(&cfg, "remind_after_sessions").unwrap(), "3");
        config_set_in(&mut cfg, "remind_after_sessions", "none").unwrap();
        assert_eq!(config_get_from(&cfg, "remind_after_sessions").unwrap(), "");
        assert_eq!(
            config_get_from(&cfg, "hooks.webhook_url").unwrap(),
            "https://example.org/hook"
        );
        assert!(config_list_from(&cfg).len() >= 45);
        assert!(
            !config_list_from(&cfg)
                .iter()
                .any(|(k, _)| k.starts_with("local_ai."))
        );

        let diff = diff_summary(&before, &cfg);
        assert!(diff.iter().any(|l| l.starts_with("features.social.x:")));

        config_set_in(&mut cfg, "hooks.webhook_url", "none").unwrap();
        assert!(cfg.hooks.webhook_url.is_none());
        assert!(config_get_from(&cfg, "does.not.exist").is_err());
        assert!(config_set_in(&mut cfg, "does.not.exist", "1").is_err());
    }

    #[test]
    fn webhook_url_blocks_ssrf_and_allows_public_https() {
        assert!(validate_webhook_url("https://hooks.example.com/notify").is_ok());
        assert!(validate_webhook_url("http://93.184.216.34:8080/hook").is_ok());

        for bad in [
            "",
            "file:///etc/passwd",
            "ftp://example.com/hook",
            "https://user:pass@example.com/hook",
            "http://localhost:8080/hook",
            "http://sub.localhost/hook",
            "http://127.0.0.1/hook",
            "http://0.0.0.0/hook",
            "http://10.0.0.5/hook",
            "http://172.16.0.1/hook",
            "http://192.168.1.10/hook",
            "http://168.63.129.16/hook",
            "http://169.254.169.254/latest/meta-data/",
            "http://metadata.google.internal/computeMetadata/v1/",
            "http://100.64.0.1/hook",
            "http://[::1]:8080/hook",
            "http://[::ffff:127.0.0.1]/hook",
            "http://[64:ff9b::7f00:1]/hook",
            "http://[2002:7f00:1::1]/hook",
            "http://[3fff::1]/hook",
            "http://[2001:20::1]/hook",
            "http://[fec0::1]/hook",
            "http://[fe80::1]/hook",
            "http://[fc00::1]/hook",
            "http://2130706433/hook",
            "http://0x7f000001/hook",
            "http://0177.0.0.1/hook",
        ] {
            assert!(
                validate_webhook_url(bad).is_err(),
                "expected SSRF rejection for '{bad}'"
            );
        }
    }

    #[test]
    fn validates_known_and_unknown_tools() {
        assert!(validate_tools(&["search".into(), "map".into()]).is_ok());
        assert!(validate_tools(&["nonexistent_tool".into()]).is_err());
    }

    #[test]
    fn legacy_invalid_local_ai_keys_do_not_crash_load() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            "mcp_mode = \"full\"\n[local_ai]\ntier = \"removed-tier\"\nextract_model_path = 123\nocr_fallback = \"yes\"\n",
        )
        .unwrap();

        let cfg = BsConfig::load_from(&path).unwrap();
        assert_eq!(cfg.mcp_mode, ConfigMcpMode::Full);
        assert_eq!(cfg.local_ai.tier, LocalAiTier::Off);
    }

    #[test]
    fn resolves_config_path_deterministically() {
        let p = config_path_with(
            Some(PathBuf::from("/xdg")),
            Some(PathBuf::from("/home/u")),
            Some(PathBuf::from("C:\\Users\\u\\AppData\\Roaming")),
        )
        .unwrap();
        assert!(p.ends_with(Path::new("beast-search").join("config.toml")));
    }

    struct MockDns(std::net::IpAddr);

    #[async_trait::async_trait]
    impl bs_core::resolver::DnsLookup for MockDns {
        async fn lookup(&self, _host: &str, port: u16) -> Result<Vec<std::net::SocketAddr>> {
            Ok(vec![std::net::SocketAddr::new(self.0, port)])
        }
    }

    #[tokio::test]
    async fn webhook_url_with_resolver_blocks_private_dns_and_pins_public() {
        use std::net::IpAddr;
        use std::sync::Arc;

        for ip_str in [
            "127.0.0.1",
            "10.0.0.1",
            "168.63.129.16",
            "169.254.169.254",
            "::ffff:127.0.0.1",
            "64:ff9b::7f00:1",
            "3fff::1",
        ] {
            let ip: IpAddr = ip_str.parse().unwrap();
            let resolver = bs_core::resolver::PinnedResolver::with_policy(
                Arc::new(MockDns(ip)),
                Arc::new(bs_core::ssrf::is_public_ip),
            );
            let res =
                validate_webhook_url_with_resolver("https://rebind.example.com/hook", &resolver)
                    .await;
            assert!(
                res.is_err(),
                "expected DNS SSRF rejection for resolved IP {ip_str}"
            );
        }

        let public_ip: IpAddr = "93.184.215.14".parse().unwrap();
        let resolver = bs_core::resolver::PinnedResolver::with_policy(
            Arc::new(MockDns(public_ip)),
            Arc::new(bs_core::ssrf::is_public_ip),
        );
        let (validated, addrs) =
            validate_webhook_url_with_resolver("https://hooks.example.com/hook", &resolver)
                .await
                .expect("public DNS resolution must pass");
        assert_eq!(validated.host, "hooks.example.com");
        assert_eq!(addrs, vec![std::net::SocketAddr::new(public_ip, 443)]);
        assert_eq!(resolver.pinned_addrs("hooks.example.com"), Some(addrs));
    }

    #[tokio::test]
    async fn save_to_verified_and_config_set_verified_reject_ssrf_targets() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config.toml");
        let mut cfg = BsConfig::default();
        cfg.hooks.webhook_url = Some("http://127.0.0.1:8080/hook".into());
        assert!(cfg.save_to_verified(&path).await.is_err());
        assert!(!path.exists());
        assert!(
            config_set_verified(
                "hooks.webhook_url",
                "http://169.254.169.254/latest/meta-data/"
            )
            .await
            .is_err()
        );
    }
}

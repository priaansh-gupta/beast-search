#![forbid(unsafe_code)]
//! Persistent TOML configuration (`config.toml`) and `bs config` command handler.

use std::fmt;
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};

use bs_core::error::{BeastError, Result};
use serde::{Deserialize, Serialize};

use crate::tui::{RESET, RUST_GOLD, RUST_PRIMARY, RUST_SAGE, SelectItem, multi_select, select_one};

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
    ("x", "X / Twitter public search and post extraction"),
    ("linkedin", "LinkedIn public profile and post discovery"),
    ("insta", "Instagram public profile and post discovery"),
    ("tiktok", "TikTok public video and creator discovery"),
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
        "Handle check (50 sites), RDAP, crt.sh, tech fingerprinting, IOC feed",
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
];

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
        toml::from_str(&raw)
            .map_err(|e| BeastError::Config(format!("invalid TOML in {}: {e}", path.display())))
    }

    /// Saves configuration to the OS-specific default `config.toml` path.
    pub fn save(&self) -> Result<PathBuf> {
        let path = default_config_path()?;
        self.save_to(&path)?;
        Ok(path)
    }

    /// Serializes and writes configuration to `path`, creating parent directories if needed.
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let rendered = toml::to_string_pretty(self)
            .map_err(|e| BeastError::Config(format!("failed to serialize config: {e}")))?;
        std::fs::write(path, rendered)?;
        Ok(())
    }

    /// Resets `path` to [`BsConfig::default`] and writes it to disk.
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
            ConfigMcpMode::Custom => self.enabled_tools.clone(),
        }
    }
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

/// Validates that all requested tool names are known [`AVAILABLE_TOOLS`].
pub fn validate_tools(tools: &[String]) -> Result<()> {
    for tool in tools {
        let known = AVAILABLE_TOOLS.iter().any(|(name, _)| *name == tool);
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

/// Executes `bs config` with optional CLI flags or interactive TUI when run without flags.
pub fn run_config(
    mode: Option<ConfigMcpMode>,
    tools: Option<Vec<String>>,
    allow_local_roots: Option<Vec<PathBuf>>,
    show: bool,
    reset: bool,
) -> Result<()> {
    let path = default_config_path()?;

    if reset {
        let cfg = BsConfig::reset_at(&path)?;
        println!(
            "{RUST_PRIMARY}reset{RESET} {} {RUST_SAGE}(mode={}){RESET}",
            path.display(),
            cfg.mcp_mode
        );
        return Ok(());
    }

    let mut cfg = BsConfig::load_from(&path)?;
    let has_updates = mode.is_some() || tools.is_some() || allow_local_roots.is_some();

    if has_updates {
        if let Some(m) = mode {
            cfg.mcp_mode = m;
            match m {
                ConfigMcpMode::Lean => {
                    cfg.enabled_tools = DEFAULT_LEAN_TOOLS
                        .iter()
                        .map(|s| (*s).to_string())
                        .collect();
                }
                ConfigMcpMode::Full => {
                    cfg.enabled_tools = AVAILABLE_TOOLS
                        .iter()
                        .map(|(name, _)| (*name).to_string())
                        .collect();
                }
                ConfigMcpMode::Custom => {}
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
        print_config(&path, &cfg);
        return Ok(());
    }

    if show || !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        print_config(&path, &cfg);
        return Ok(());
    }

    // Interactive configuration editor
    let default_idx = match cfg.mcp_mode {
        ConfigMcpMode::Lean => 0,
        ConfigMcpMode::Full => 1,
        ConfigMcpMode::Custom => 2,
    };
    let mode_choice = select_one(
        "Configure Beast Search MCP mode:",
        vec![
            SelectItem::new(
                "lean",
                "Lean",
                "2 tools: search, fetch (minimal context)",
                false,
            ),
            SelectItem::new(
                "full",
                "Full",
                "All 30 tools: search, fetch, extract, batch, social, dev, audit, local, jobs, research, docs, dataset, pkg, osint",
                false,
            ),
            SelectItem::new("custom", "Custom", "Choose exact tools to enable", false),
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
        let selected = multi_select("Select enabled MCP tools:", items)?;
        cfg.enabled_tools = selected;
    } else {
        cfg.enabled_tools = cfg.effective_tools();
    }

    cfg.save_to(&path)?;
    print_config(&path, &cfg);
    Ok(())
}

fn print_config(path: &Path, cfg: &BsConfig) {
    println!("{RUST_GOLD}# {}{RESET}", path.display());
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

        let cfg = BsConfig {
            mcp_mode: ConfigMcpMode::Custom,
            enabled_tools: vec!["search".into(), "fetch".into(), "map".into()],
            allow_local_roots: vec![PathBuf::from("/tmp/docs")],
        };
        cfg.save_to(&path).unwrap();

        let loaded = BsConfig::load_from(&path).unwrap();
        assert_eq!(loaded, cfg);
        assert_eq!(loaded.effective_tools(), vec!["search", "fetch", "map"]);

        let reset = BsConfig::reset_at(&path).unwrap();
        assert_eq!(reset, BsConfig::default());
        assert_eq!(BsConfig::load_from(&path).unwrap(), BsConfig::default());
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
    fn validates_known_and_unknown_tools() {
        assert!(validate_tools(&["search".into(), "map".into()]).is_ok());
        assert!(validate_tools(&["nonexistent_tool".into()]).is_err());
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
}

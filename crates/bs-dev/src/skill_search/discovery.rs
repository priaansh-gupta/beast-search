#![forbid(unsafe_code)]
//! Multi-source discovery and BM25F ranking for agent skills and MCP servers.
//!
//! Queries public directories (`skills.sh`, GitHub `SKILL.md` search, and the
//! public MCP registry) via [`bs_core::traits::Fetcher`] with zero mandatory
//! API keys and graceful offline/error fallback.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use bs_core::traits::{FetchRequest, Fetcher};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

/// Maximum number of discovery candidates returned per query when unspecified.
pub const DEFAULT_DISCOVERY_LIMIT: usize = 20;

/// Public directory endpoint templates (zero API key required).
pub const SKILLS_SH_SEARCH_URL: &str = "https://skills.sh/api/search";
pub const GITHUB_CODE_SEARCH_URL: &str = "https://api.github.com/search/repositories";
pub const MCP_REGISTRY_SEARCH_URL: &str = "https://registry.modelcontextprotocol.io/v0.1/servers";

/// Overlay entry for built-in or custom skill/MCP registries loaded from `skills.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillRegistryOverlay {
    /// Stable registry identifier (`skills-sh`, `github`, `mcp-registry`, or custom slug).
    pub id: String,
    /// Display name.
    #[serde(default)]
    pub name: String,
    /// Public HTTP(S) registry endpoint URL.
    pub url: String,
    /// Optional description.
    #[serde(default)]
    pub description: String,
    /// Optional tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Optional environment variable name supplying an API key (never a raw secret).
    #[serde(default)]
    pub api_key_env: Option<String>,
}

impl OverlayEntry for SkillRegistryOverlay {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        vec![self.url.as_str()]
    }

    fn api_key_env(&self) -> Option<&str> {
        self.api_key_env.as_deref()
    }
}

/// Loads `skills.toml` / `skills.json` overlays merged over the three built-in skill registries.
#[must_use]
#[optimize(size)]
pub fn load_skill_registry_overlay_from_dir(
    dir: Option<&Path>,
) -> LoadedOverlay<SkillRegistryOverlay> {
    let defaults = vec![
        SkillRegistryOverlay {
            id: "skills-sh".to_string(),
            name: "skills.sh".to_string(),
            url: SKILLS_SH_SEARCH_URL.to_string(),
            description: "Public skills.sh directory".to_string(),
            tags: vec!["skills".to_string()],
            api_key_env: None,
        },
        SkillRegistryOverlay {
            id: "github".to_string(),
            name: "GitHub".to_string(),
            url: GITHUB_CODE_SEARCH_URL.to_string(),
            description: "GitHub public repository search".to_string(),
            tags: vec!["github".to_string()],
            api_key_env: None,
        },
        SkillRegistryOverlay {
            id: "mcp-registry".to_string(),
            name: "MCP Registry".to_string(),
            url: MCP_REGISTRY_SEARCH_URL.to_string(),
            description: "Public Model Context Protocol registry".to_string(),
            tags: vec!["mcp".to_string()],
            api_key_env: None,
        },
    ];
    let Some(dir) = dir else {
        return LoadedOverlay {
            items: defaults,
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        };
    };
    load_overlay_dir(dir, "skills", "skills", defaults)
}

/// Classified input target accepted by `skill_search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillTarget {
    /// Free-text keyword search across public skill/MCP directories.
    Keywords(String),
    /// GitHub shorthand (`owner/repo`).
    OwnerRepo {
        /// Repository owner or organization.
        owner: String,
        /// Repository name.
        repo: String,
    },
    /// Remote HTTP(S) repository or manifest URL.
    Url(String),
    /// Local directory path containing `SKILL.md` and/or scripts.
    LocalDir(String),
    /// Local `.zip` skill archive path.
    ZipArchive(String),
    /// Local `mcp.json` configuration path.
    McpJson(String),
}

/// Kind filter (`--kind`) for agent skills, plugins, MCP servers, and editor rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillKind {
    /// Agent skills (`SKILL.md` / `skills.sh`).
    Skill,
    /// IDE / agent plugins and extensions.
    Plugin,
    /// Model Context Protocol (MCP) servers and configs.
    Mcp,
    /// Prompt/editor rule packs (e.g. `.cursorrules`, `AGENTS.md`).
    Rule,
    /// No kind filter (return all candidates).
    #[default]
    All,
}

impl SkillKind {
    /// Canonical lowercase label for CLI/MCP reporting.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Skill => "skill",
            Self::Plugin => "plugin",
            Self::Mcp => "mcp",
            Self::Rule => "rule",
            Self::All => "all",
        }
    }

    /// Parses a `--kind` flag value loosely.
    #[must_use]
    pub fn parse_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "skill" | "skills" => Some(Self::Skill),
            "plugin" | "plugins" => Some(Self::Plugin),
            "mcp" | "server" | "servers" => Some(Self::Mcp),
            "rule" | "rules" | "cursorrules" => Some(Self::Rule),
            "all" | "any" | "*" => Some(Self::All),
            _ => None,
        }
    }

    /// Returns true if `candidate` matches this kind filter.
    #[must_use]
    pub fn matches(self, candidate: &SkillCandidate) -> bool {
        if self == Self::All {
            return true;
        }
        let hay = format!(
            "{} {} {} {}",
            candidate.name,
            candidate.description,
            candidate.url,
            candidate.tags.join(" ")
        )
        .to_ascii_lowercase();
        match self {
            Self::All => true,
            Self::Mcp => candidate.source == SkillSource::McpRegistry || hay.contains("mcp"),
            Self::Rule => {
                hay.contains("cursorrules")
                    || hay.contains("agents.md")
                    || hay.contains("rule")
                    || hay.contains("prompt")
            }
            Self::Plugin => hay.contains("plugin") || hay.contains("extension"),
            Self::Skill => {
                candidate.source == SkillSource::SkillsSh
                    || hay.contains("skill")
                    || (!hay.contains("mcp") && !hay.contains("plugin") && !hay.contains("rule"))
            }
        }
    }
}

/// Filters discovery candidates by [`SkillKind`].
#[must_use]
pub fn filter_candidates_by_kind(
    candidates: &[SkillCandidate],
    kind: SkillKind,
) -> Vec<SkillCandidate> {
    candidates
        .iter()
        .filter(|c| kind.matches(c))
        .cloned()
        .collect()
}

/// Curated zero-key registry metadata entry for skill, MCP, and rule discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CuratedSkillRegistry {
    /// Stable lowercase slug identifier.
    pub id: &'static str,
    /// Human-readable registry name.
    pub name: &'static str,
    /// Primary artifact kind served by this registry.
    pub kind: SkillKind,
    /// Public directory or repository URL.
    pub url: &'static str,
    /// True when no API key is required.
    pub zero_key: bool,
    /// Short description.
    pub description: &'static str,
    /// Searchable tags.
    pub tags: &'static [&'static str],
}

/// Curated zero-key registries beyond the live default search endpoints.
pub const CURATED_SKILL_REGISTRIES: &[CuratedSkillRegistry] = &[
    CuratedSkillRegistry {
        id: "not-human-search",
        name: "Not Human Search",
        kind: SkillKind::All,
        url: "https://nothumansearch.ai/",
        zero_key: true,
        description: "Agent-native search index for tools, MCP servers, and machine-readable APIs.",
        tags: &["search", "agents", "mcp", "zero-key"],
    },
    CuratedSkillRegistry {
        id: "trusted-mcp",
        name: "TrustedMCP",
        kind: SkillKind::Mcp,
        url: "https://trustedmcp.com/",
        zero_key: true,
        description: "Curated directory of vetted Model Context Protocol servers.",
        tags: &["mcp", "security", "directory", "zero-key"],
    },
    CuratedSkillRegistry {
        id: "awesome-cursorrules",
        name: "awesome-cursorrules",
        kind: SkillKind::Rule,
        url: "https://github.com/PatrickJS/awesome-cursorrules",
        zero_key: true,
        description: "Community collection of `.cursorrules` and coding-agent instruction files.",
        tags: &["rules", "cursorrules", "prompts", "zero-key"],
    },
];

/// Returns all curated zero-key skill/MCP/rule registry metadata entries.
#[must_use]
pub const fn curated_skill_registries() -> &'static [CuratedSkillRegistry] {
    CURATED_SKILL_REGISTRIES
}

/// Source registry that produced a discovery candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillSource {
    /// `skills.sh` public skill directory.
    SkillsSh,
    /// GitHub public repository search for `SKILL.md` / skills.
    GitHub,
    /// Public Model Context Protocol registry.
    McpRegistry,
    /// Local filesystem / archive target.
    Local,
}

/// Candidate skill or MCP server returned by discovery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillCandidate {
    /// Skill or MCP server name.
    pub name: String,
    /// Repository slug (`owner/repo`) when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Canonical homepage or source URL.
    pub url: String,
    /// Short summary or description.
    pub description: String,
    /// Keywords / tags associated with the skill.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Originating public registry.
    pub source: SkillSource,
    /// Install count when reported by the directory.
    #[serde(default)]
    pub installs: u64,
    /// GitHub stars or equivalent popularity counter.
    #[serde(default)]
    pub stars: u64,
    /// Approximate age in days since last update (smaller = fresher).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_days: Option<u64>,
    /// Combined BM25F + popularity + recency ranking score.
    #[serde(default)]
    pub score: f64,
}

/// Options controlling multi-source discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryOptions {
    /// Maximum ranked candidates to return.
    pub limit: usize,
    /// Query `skills.sh`.
    pub include_skills_sh: bool,
    /// Query GitHub repository search.
    pub include_github: bool,
    /// Query the public MCP registry.
    pub include_mcp_registry: bool,
    /// Per-request timeout in milliseconds.
    pub timeout_ms: u64,
}

impl Default for DiscoveryOptions {
    fn default() -> Self {
        Self {
            limit: DEFAULT_DISCOVERY_LIMIT,
            include_skills_sh: true,
            include_github: true,
            include_mcp_registry: true,
            timeout_ms: 8_000,
        }
    }
}

/// Result envelope for [`discover_skills`], preserving partial hits on offline/error fallback.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscoveryResult {
    /// Normalized query string.
    pub query: String,
    /// Parsed target kind.
    pub target: SkillTarget,
    /// Ranked candidate list (highest score first).
    pub candidates: Vec<SkillCandidate>,
    /// Sources that responded successfully.
    pub sources_queried: Vec<SkillSource>,
    /// Non-fatal warnings (e.g. offline/rate-limited directory skipped).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Classifies user input into a [`SkillTarget`] (keywords, `owner/repo`, URL, local dir, `.zip`, or `mcp.json`).
#[must_use]
pub fn parse_target(input: &str) -> SkillTarget {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return SkillTarget::Keywords(String::new());
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return SkillTarget::Url(trimmed.to_string());
    }

    let path = Path::new(trimmed);
    if lower.ends_with(".zip") {
        return SkillTarget::ZipArchive(trimmed.to_string());
    }
    if lower.ends_with("mcp.json")
        || path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("mcp.json"))
    {
        return SkillTarget::McpJson(trimmed.to_string());
    }
    if path.exists() && path.is_dir() {
        return SkillTarget::LocalDir(trimmed.to_string());
    }

    if let Some((owner, repo)) = parse_owner_repo(trimmed) {
        return SkillTarget::OwnerRepo { owner, repo };
    }

    if looks_like_local_path(trimmed) {
        return SkillTarget::LocalDir(trimmed.to_string());
    }

    SkillTarget::Keywords(trimmed.to_string())
}

/// Queries enabled public skill/MCP registries with graceful offline/error fallback and ranks with BM25F.
pub async fn discover_skills(
    fetcher: Option<&dyn Fetcher>,
    input: &str,
    opts: &DiscoveryOptions,
) -> DiscoveryResult {
    let target = parse_target(input);
    let query = match &target {
        SkillTarget::Keywords(q) => q.clone(),
        SkillTarget::OwnerRepo { owner, repo } => format!("{owner}/{repo}"),
        SkillTarget::Url(u) => u.clone(),
        SkillTarget::LocalDir(p) | SkillTarget::ZipArchive(p) | SkillTarget::McpJson(p) => {
            p.clone()
        }
    };

    let mut candidates = Vec::new();
    let mut sources_queried = Vec::new();
    let mut warnings = Vec::new();

    match &target {
        SkillTarget::LocalDir(p) | SkillTarget::ZipArchive(p) | SkillTarget::McpJson(p) => {
            candidates.push(SkillCandidate {
                name: Path::new(p)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(p)
                    .to_string(),
                repo: None,
                url: p.clone(),
                description: "Local skill/MCP target".to_string(),
                tags: Vec::new(),
                source: SkillSource::Local,
                installs: 0,
                stars: 0,
                age_days: None,
                score: 1.0,
            });
            sources_queried.push(SkillSource::Local);
            return DiscoveryResult {
                query,
                target,
                candidates,
                sources_queried,
                warnings,
            };
        }
        SkillTarget::Url(url) => {
            candidates.push(SkillCandidate {
                name: url_display_name(url),
                repo: extract_github_slug(url),
                url: url.clone(),
                description: "Direct URL skill/MCP target".to_string(),
                tags: Vec::new(),
                source: if url.contains("github.com") {
                    SkillSource::GitHub
                } else {
                    SkillSource::SkillsSh
                },
                installs: 0,
                stars: 0,
                age_days: None,
                score: 1.0,
            });
            return DiscoveryResult {
                query,
                target,
                candidates,
                sources_queried,
                warnings,
            };
        }
        SkillTarget::OwnerRepo { owner, repo } => {
            candidates.push(SkillCandidate {
                name: repo.clone(),
                repo: Some(format!("{owner}/{repo}")),
                url: format!("https://github.com/{owner}/{repo}"),
                description: format!("GitHub repository {owner}/{repo}"),
                tags: vec!["github".to_string()],
                source: SkillSource::GitHub,
                installs: 0,
                stars: 0,
                age_days: None,
                score: 1.0,
            });
            sources_queried.push(SkillSource::GitHub);
            if let Some(f) = fetcher
                && let Ok(repo_url) =
                    build_search_url(GITHUB_CODE_SEARCH_URL, "q", &format!("{owner}/{repo}"))
            {
                match fetch_json(f, &repo_url, opts.timeout_ms).await {
                    Ok(val) => {
                        let extra = parse_github_response(&val);
                        if !extra.is_empty() {
                            candidates = extra;
                        }
                    }
                    Err(e) => {
                        warnings.push(format!("github lookup skipped (offline/error): {e}"));
                    }
                }
            }
            rank_candidates(&mut candidates, &query);
            candidates.truncate(opts.limit);
            return DiscoveryResult {
                query,
                target,
                candidates,
                sources_queried,
                warnings,
            };
        }
        SkillTarget::Keywords(_) => {}
    }

    let Some(f) = fetcher else {
        warnings.push("offline mode: no fetcher provided; returning empty results".to_string());
        return DiscoveryResult {
            query,
            target,
            candidates,
            sources_queried,
            warnings,
        };
    };

    if query.trim().is_empty() {
        return DiscoveryResult {
            query,
            target,
            candidates,
            sources_queried,
            warnings,
        };
    }

    let overlay = load_skill_registry_overlay_from_dir(resolve_sources_dir().as_deref());
    for diag in &overlay.diagnostics {
        warnings.push(format!("skills overlay warning: {}", diag.message));
    }

    if opts.include_skills_sh
        && !overlay.disabled_ids.iter().any(|d| d == "skills-sh")
        && let Ok(url) = build_search_url(SKILLS_SH_SEARCH_URL, "q", &query)
    {
        match fetch_json(f, &url, opts.timeout_ms).await {
            Ok(val) => {
                sources_queried.push(SkillSource::SkillsSh);
                candidates.extend(parse_skills_sh_response(&val));
            }
            Err(e) => warnings.push(format!("skills.sh skipped (offline/error): {e}")),
        }
    }

    if opts.include_github
        && !overlay.disabled_ids.iter().any(|d| d == "github")
        && let Ok(url) = build_search_url(
            GITHUB_CODE_SEARCH_URL,
            "q",
            &format!("{query} SKILL.md OR mcp-server"),
        )
    {
        match fetch_json(f, &url, opts.timeout_ms).await {
            Ok(val) => {
                sources_queried.push(SkillSource::GitHub);
                candidates.extend(parse_github_response(&val));
            }
            Err(e) => warnings.push(format!("github skipped (offline/error): {e}")),
        }
    }

    if opts.include_mcp_registry && !overlay.disabled_ids.iter().any(|d| d == "mcp-registry") {
        if query.trim().chars().count() < 3 {
            warnings.push(
                "mcp-registry skipped: query must be at least 3 characters for v0.1/servers search"
                    .to_string(),
            );
        } else if let Ok(mut parsed) = Url::parse(MCP_REGISTRY_SEARCH_URL) {
            {
                let mut pairs = parsed.query_pairs_mut();
                pairs.append_pair("search", query.trim());
                pairs.append_pair("limit", &opts.limit.to_string());
            }
            match fetch_json(f, parsed.as_str(), opts.timeout_ms).await {
                Ok(val) => {
                    sources_queried.push(SkillSource::McpRegistry);
                    candidates.extend(parse_mcp_registry_response(&val));
                }
                Err(e) => warnings.push(format!("mcp-registry skipped (offline/error): {e}")),
            }
        }
    }

    dedup_candidates(&mut candidates);
    rank_candidates(&mut candidates, &query);
    candidates.truncate(opts.limit);

    DiscoveryResult {
        query,
        target,
        candidates,
        sources_queried,
        warnings,
    }
}

/// Parses JSON responses returned by `skills.sh/api/search`.
#[must_use]
pub fn parse_skills_sh_response(value: &Value) -> Vec<SkillCandidate> {
    let items = value
        .get("skills")
        .or_else(|| value.get("results"))
        .or_else(|| value.get("items"))
        .and_then(Value::as_array)
        .or_else(|| value.as_array());

    let Some(items) = items else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|item| {
            let name = item
                .get("name")
                .or_else(|| item.get("id"))
                .and_then(Value::as_str)?
                .to_string();
            let repo = item
                .get("source")
                .or_else(|| item.get("repo"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let url = item
                .get("url")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    repo.as_ref()
                        .map(|r| format!("https://skills.sh/{r}/{name}"))
                })
                .unwrap_or_else(|| format!("https://skills.sh/{name}"));
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let installs = item.get("installs").and_then(Value::as_u64).unwrap_or(0);
            let stars = item.get("stars").and_then(Value::as_u64).unwrap_or(0);
            let tags = parse_string_array(item.get("tags"));
            let age_days = item.get("age_days").and_then(Value::as_u64);

            Some(SkillCandidate {
                name,
                repo,
                url,
                description,
                tags,
                source: SkillSource::SkillsSh,
                installs,
                stars,
                age_days,
                score: 0.0,
            })
        })
        .collect()
}

/// Parses JSON responses returned by the GitHub repository search API.
#[must_use]
pub fn parse_github_response(value: &Value) -> Vec<SkillCandidate> {
    let Some(items) = value.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|item| {
            let full_name = item
                .get("full_name")
                .and_then(Value::as_str)
                .map(str::to_string);
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| full_name.clone())?;
            let url = item
                .get("html_url")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    full_name
                        .as_ref()
                        .map(|r| format!("https://github.com/{r}"))
                })?;
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let stars = item
                .get("stargazers_count")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let tags = parse_string_array(item.get("topics"));

            Some(SkillCandidate {
                name,
                repo: full_name,
                url,
                description,
                tags,
                source: SkillSource::GitHub,
                installs: 0,
                stars,
                age_days: None,
                score: 0.0,
            })
        })
        .collect()
}

/// Parses JSON responses returned by the public MCP registry (`v0.1/servers`).
#[must_use]
pub fn parse_mcp_registry_response(value: &Value) -> Vec<SkillCandidate> {
    let items = value
        .get("servers")
        .or_else(|| value.get("items"))
        .and_then(Value::as_array)
        .or_else(|| value.as_array());

    let Some(items) = items else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|entry| {
            let server = entry.get("server").unwrap_or(entry);
            let name = server.get("name").and_then(Value::as_str)?.to_string();
            let description = server
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let repo_url = server
                .get("repository")
                .and_then(|r| r.get("url"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let url = repo_url
                .clone()
                .or_else(|| {
                    server
                        .get("websiteUrl")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .unwrap_or_else(|| format!("https://registry.modelcontextprotocol.io/{name}"));
            let repo = repo_url.as_deref().and_then(extract_github_slug);
            let tags = parse_string_array(server.get("tags"));
            let installs = server.get("installs").and_then(Value::as_u64).unwrap_or(0);

            Some(SkillCandidate {
                name,
                repo,
                url,
                description,
                tags,
                source: SkillSource::McpRegistry,
                installs,
                stars: 0,
                age_days: None,
                score: 0.0,
            })
        })
        .collect()
}

/// Ranks candidates in-place using BM25F (weighted fields) + log-popularity + recency decay.
pub fn rank_candidates(candidates: &mut [SkillCandidate], query: &str) {
    if candidates.is_empty() {
        return;
    }

    let query_terms = tokenize(query);
    let n_docs = candidates.len() as f64;

    // Field weights for BM25F.
    const W_NAME: f64 = 3.0;
    const W_TAGS: f64 = 2.0;
    const W_DESC: f64 = 1.5;
    const W_REPO: f64 = 1.0;
    const K1: f64 = 1.2;
    const B: f64 = 0.75;

    type TokenizedFields = (Vec<String>, Vec<String>, Vec<String>, Vec<String>);
    let tokenized: Vec<TokenizedFields> = candidates
        .iter()
        .map(|c| {
            (
                tokenize(&c.name),
                tokenize(&c.tags.join(" ")),
                tokenize(&c.description),
                tokenize(c.repo.as_deref().unwrap_or("")),
            )
        })
        .collect();

    let avg_dl = {
        let total: f64 = tokenized
            .iter()
            .map(|(n, t, d, r)| {
                n.len() as f64 * W_NAME
                    + t.len() as f64 * W_TAGS
                    + d.len() as f64 * W_DESC
                    + r.len() as f64 * W_REPO
            })
            .sum();
        (total / n_docs).max(1.0)
    };

    // Document frequency per unique query term.
    let mut df: HashMap<&str, usize> = HashMap::new();
    for term in &query_terms {
        if df.contains_key(term.as_str()) {
            continue;
        }
        let count = tokenized
            .iter()
            .filter(|(n, t, d, r)| {
                n.iter().any(|x| x == term)
                    || t.iter().any(|x| x == term)
                    || d.iter().any(|x| x == term)
                    || r.iter().any(|x| x == term)
            })
            .count();
        df.insert(term.as_str(), count);
    }

    for (cand, (n_tok, t_tok, d_tok, r_tok)) in candidates.iter_mut().zip(tokenized.iter()) {
        let dl = (n_tok.len() as f64 * W_NAME
            + t_tok.len() as f64 * W_TAGS
            + d_tok.len() as f64 * W_DESC
            + r_tok.len() as f64 * W_REPO)
            .max(1.0);

        let mut bm25 = 0.0;
        for term in &query_terms {
            let doc_freq = *df.get(term.as_str()).unwrap_or(&0) as f64;
            let idf = ((n_docs - doc_freq + 0.5) / (doc_freq + 0.5) + 1.0).ln();

            let tf_w = count_term(n_tok, term) * W_NAME
                + count_term(t_tok, term) * W_TAGS
                + count_term(d_tok, term) * W_DESC
                + count_term(r_tok, term) * W_REPO;

            if tf_w > 0.0 {
                let norm = tf_w + K1 * (1.0 - B + B * (dl / avg_dl));
                bm25 += idf * ((tf_w * (K1 + 1.0)) / norm);
            }
        }

        // Exact substring bonus on name.
        let q_lower = query.trim().to_ascii_lowercase();
        let exact_bonus = if !q_lower.is_empty() && cand.name.to_ascii_lowercase() == q_lower {
            2.5
        } else if !q_lower.is_empty() && cand.name.to_ascii_lowercase().contains(&q_lower) {
            1.0
        } else {
            0.0
        };

        // Popularity (log-scaled installs + stars).
        let popularity =
            ((cand.installs as f64).ln_1p() * 0.45) + ((cand.stars as f64).ln_1p() * 0.35);

        // Recency boost: decays smoothly with age in days (half-life ~180 days).
        let recency = match cand.age_days {
            Some(days) => 1.0 / (1.0 + (days as f64 / 180.0)),
            None => 0.25,
        };

        cand.score = bm25 + exact_bonus + popularity + recency;
    }

    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.name.cmp(&b.name))
    });
}

async fn fetch_json(fetcher: &dyn Fetcher, url: &str, timeout_ms: u64) -> bs_core::Result<Value> {
    let mut req = FetchRequest::get(url);
    req.timeout_ms = timeout_ms;
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.headers
        .push(("Accept".to_string(), "application/json".to_string()));
    req.headers
        .push(("User-Agent".to_string(), bs_core::USER_AGENT.to_string()));
    let resp = fetcher.fetch(req).await?;
    serde_json::from_slice(&resp.body)
        .map_err(|e| bs_core::BeastError::SearchFailed(format!("invalid JSON from {url}: {e}")))
}

fn build_search_url(base: &str, key: &str, query: &str) -> bs_core::Result<String> {
    let mut url =
        Url::parse(base).map_err(|e| bs_core::BeastError::InvalidUrl(format!("{base}: {e}")))?;
    url.query_pairs_mut().append_pair(key, query);
    Ok(url.to_string())
}

fn dedup_candidates(candidates: &mut Vec<SkillCandidate>) {
    let mut seen = HashSet::new();
    candidates.retain(|c| {
        let key = format!(
            "{}:{}",
            c.repo.as_deref().unwrap_or(&c.url).to_ascii_lowercase(),
            c.name.to_ascii_lowercase()
        );
        seen.insert(key)
    });
}

fn parse_owner_repo(s: &str) -> Option<(String, String)> {
    if s.contains(' ') || s.contains('\\') || s.contains(':') {
        return None;
    }
    let mut parts = s.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let valid = |seg: &str| {
        !seg.is_empty()
            && seg != "."
            && seg != ".."
            && seg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if valid(owner) && valid(repo) {
        Some((owner.to_string(), repo.to_string()))
    } else {
        None
    }
}

fn looks_like_local_path(s: &str) -> bool {
    s.starts_with("./")
        || s.starts_with("../")
        || s.starts_with('/')
        || s.starts_with(".\\")
        || s.starts_with("..\\")
        || (s.len() >= 3 && s.as_bytes()[1] == b':' && matches!(s.as_bytes()[2], b'\\' | b'/'))
}

fn url_display_name(raw: &str) -> String {
    Url::parse(raw)
        .ok()
        .and_then(|u| {
            u.path_segments()
                .and_then(|mut segs| segs.next_back().map(str::to_string))
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| raw.to_string())
}

fn extract_github_slug(raw: &str) -> Option<String> {
    let u = Url::parse(raw).ok()?;
    if !u.host_str()?.eq_ignore_ascii_case("github.com") {
        return None;
    }
    let mut segs = u.path_segments()?;
    let owner = segs.next()?;
    let repo = segs.next()?.trim_end_matches(".git");
    if owner.is_empty() || repo.is_empty() {
        None
    } else {
        Some(format!("{owner}/{repo}"))
    }
}

fn parse_string_array(val: Option<&Value>) -> Vec<String> {
    val.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(|t| t.to_ascii_lowercase())
        .collect()
}

fn count_term(tokens: &[String], term: &str) -> f64 {
    tokens.iter().filter(|t| t.as_str() == term).count() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skills_overlay_merges_disables_and_validates_urls() {
        let missing =
            std::env::temp_dir().join(format!("bs_dev_skills_missing_{}", std::process::id()));
        let default_ov = load_skill_registry_overlay_from_dir(Some(&missing));
        assert!(default_ov.diagnostics.is_empty());
        assert_eq!(default_ov.items.len(), 3);

        let dir =
            std::env::temp_dir().join(format!("bs_dev_skills_overlay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let toml = r#"
disable = ["github"]

[[skills]]
id = "custom-registry"
name = "Custom Registry"
url = "https://skills.example.org/search"

[[skills]]
id = "bad-registry"
name = "Bad Registry"
url = "http://127.0.0.1:7777/skills"
"#;
        std::fs::write(dir.join("skills.toml"), toml).unwrap();

        let ov = load_skill_registry_overlay_from_dir(Some(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!ov.items.iter().any(|s| s.id == "github"));
        assert!(ov.items.iter().any(|s| s.id == "custom-registry"));
        assert!(!ov.items.iter().any(|s| s.id == "bad-registry"));
        assert!(!ov.diagnostics.is_empty());
    }

    #[test]
    fn skill_kind_filter_and_curated_registries() {
        assert_eq!(SkillKind::parse_loose("mcp"), Some(SkillKind::Mcp));
        assert_eq!(SkillKind::parse_loose("cursorrules"), Some(SkillKind::Rule));
        assert_eq!(SkillKind::parse_loose("plugin"), Some(SkillKind::Plugin));
        assert_eq!(SkillKind::parse_loose("skills"), Some(SkillKind::Skill));
        assert_eq!(SkillKind::parse_loose("all"), Some(SkillKind::All));
        assert!(SkillKind::parse_loose("unknown-kind").is_none());

        let cands = vec![
            SkillCandidate {
                name: "playwright-mcp".to_string(),
                repo: Some("microsoft/playwright-mcp".to_string()),
                url: "https://github.com/microsoft/playwright-mcp".to_string(),
                description: "Browser MCP server".to_string(),
                tags: vec!["mcp".to_string()],
                source: SkillSource::McpRegistry,
                installs: 100,
                stars: 500,
                age_days: Some(3),
                score: 0.0,
            },
            SkillCandidate {
                name: "rust-cursorrules".to_string(),
                repo: Some("org/rust-rules".to_string()),
                url: "https://github.com/org/rust-rules".to_string(),
                description: "Strict Rust .cursorrules".to_string(),
                tags: vec!["cursorrules".to_string()],
                source: SkillSource::GitHub,
                installs: 0,
                stars: 50,
                age_days: Some(10),
                score: 0.0,
            },
            SkillCandidate {
                name: "git-plugin".to_string(),
                repo: None,
                url: "https://example.org/git-plugin".to_string(),
                description: "IDE plugin for git".to_string(),
                tags: vec!["plugin".to_string()],
                source: SkillSource::GitHub,
                installs: 0,
                stars: 20,
                age_days: None,
                score: 0.0,
            },
        ];

        assert_eq!(filter_candidates_by_kind(&cands, SkillKind::All).len(), 3);
        assert_eq!(
            filter_candidates_by_kind(&cands, SkillKind::Mcp)[0].name,
            "playwright-mcp"
        );
        assert_eq!(
            filter_candidates_by_kind(&cands, SkillKind::Rule)[0].name,
            "rust-cursorrules"
        );
        assert_eq!(
            filter_candidates_by_kind(&cands, SkillKind::Plugin)[0].name,
            "git-plugin"
        );

        let regs = curated_skill_registries();
        assert!(regs.len() >= 3);
        assert!(
            regs.iter()
                .all(|r| r.zero_key && r.url.starts_with("https://"))
        );
        assert!(regs.iter().any(|r| r.name == "Not Human Search"));
        assert!(regs.iter().any(|r| r.name == "TrustedMCP"));
        assert!(regs.iter().any(|r| r.name == "awesome-cursorrules"));
    }
}

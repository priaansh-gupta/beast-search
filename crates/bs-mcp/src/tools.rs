#![forbid(unsafe_code)]
//! MCP tool definitions, argument validation, and search result formatting.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    ChallengeSolver, ExtractFormat, Extractor, Fetcher, SearchProvider, SearchResult,
};
use serde_json::{Map, Value, json};
use url::Url;

use crate::cache::PageCache;
use crate::discover::{discover_tool_definitions, run_call_tool, run_search_tools};
use crate::domain_exec::{
    run_audit, run_design, run_doomscroll, run_git, run_intent, run_local, run_maps, run_media,
    run_news, run_papers, run_reddit, run_social, run_startups, run_youtube,
};
use crate::domain_ext_exec::{
    ext_domain_tool_definitions, run_academia, run_apis, run_books, run_colors, run_communities,
    run_dataset, run_deals, run_docs, run_fonts, run_free, run_investors, run_jobs, run_legal,
    run_music, run_osint, run_patents, run_pkg, run_prospects, run_research, run_safety, run_shop,
    run_site_check, run_skill_search, run_sponsors, run_ui, run_visas, run_vuln,
};
use crate::tools_exec::{
    run_batch_tool, run_extract, run_fetch, run_fetch_batch, run_map, run_search, run_search_batch,
};

/// Default search result count (`8`).
pub const DEFAULT_LIMIT: usize = 8;

/// Maximum search result count (`20`).
pub const MAX_LIMIT: usize = 20;

/// Maximum snippet character length before appending `"…"` (`500`).
pub const MAX_SNIPPET: usize = 500;

/// Maximum URLs accepted by `fetch_batch` in `--mode full`.
pub const MAX_BATCH_URLS: usize = 8;

/// Maximum queries accepted by `search_batch` in `--mode full`.
pub const MAX_BATCH_QUERIES: usize = 5;

/// Maximum URLs returned by `map` in `--mode full`.
pub const MAX_MAP_URLS: usize = 100;

/// Maximum timeout in milliseconds for `map` in `--mode full`.
pub const MAX_MAP_TIMEOUT_MS: usize = 30_000;

/// MCP tool exposure profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum McpMode {
    /// Default ultra-minimal 2-tool mode (`search` and `fetch` only, `<= 1,100` chars).
    #[default]
    Lean,
    /// Progressive-discovery meta-router exposing `search_tools` and `call_tool` over all 32+ tools.
    Discover,
    /// Full scraper mode adding `extract`, `fetch_batch`, `map`, `search_batch`, and `batch`.
    Full,
    /// Custom mode filtering exposed tools to an explicit allowlist (`--tools` / config).
    Custom,
}

/// Optional external WebSocket CDP bridge hook for rare visual CAPTCHA fallback.
#[async_trait]
pub trait CdpBridge: Send + Sync {
    /// Returns the configured `ws://` or `wss://` endpoint URL.
    fn endpoint(&self) -> &str;

    /// Fetches rendered HTML from an external Chromium instance over CDP.
    async fn fetch_html(&self, url: &str) -> Result<String>;
}

/// Validates a `--cdp-url` WebSocket URL (`ws://` or `wss://` with non-empty host).
pub fn validate_cdp_url(raw: &str) -> Result<Url> {
    let parsed = Url::parse(raw.trim())
        .map_err(|e| BeastError::Config(format!("invalid --cdp-url '{raw}': {e}")))?;
    if !matches!(parsed.scheme(), "ws" | "wss") || parsed.host_str().is_none() {
        return Err(BeastError::Config(format!(
            "--cdp-url must be a ws:// or wss:// URL with a host: {raw}"
        )));
    }
    Ok(parsed)
}

/// Dependency-injected service container powering [`crate::McpServer`].
#[derive(Clone)]
pub struct McpServices {
    /// SSRF-safe HTTP fetcher.
    pub fetcher: Arc<dyn Fetcher>,
    /// Meta-search provider.
    pub search: Arc<dyn SearchProvider>,
    /// HTML-to-Markdown / text / selector extractor.
    pub extractor: Arc<dyn Extractor>,
    /// Optional offline JS challenge solver reference.
    pub challenge_solver: Option<Arc<dyn ChallengeSolver>>,
    /// Optional external WebSocket CDP bridge hook.
    pub cdp_bridge: Option<Arc<dyn CdpBridge>>,
}

/// Parses a comma-separated `--tools` string into normalized tool names.
#[must_use]
pub fn parse_tools_list(raw: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for part in raw.split(',') {
        let norm = normalize_tool_name(part);
        if !norm.is_empty() && seen.insert(norm.clone()) {
            out.push(norm);
        }
    }
    out
}

fn normalize_tool_name(raw: &str) -> String {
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

fn resolved_custom_allowlist(enabled_tools: &[String]) -> HashSet<String> {
    let set: HashSet<String> = enabled_tools
        .iter()
        .map(|s| normalize_tool_name(s))
        .filter(|s| !s.is_empty())
        .collect();
    if set.is_empty() {
        ["search".to_string(), "fetch".to_string()]
            .into_iter()
            .collect()
    } else {
        set
    }
}

/// Returns the JSON tool schemas for `tools/list`.
///
/// In [`McpMode::Lean`] with `extended_params = false`, only `search` and `fetch`
/// are emitted and the serialized array stays well under `1,100` characters.
///
/// # Examples
///
/// ```
/// use bs_mcp::tools::{McpMode, tool_definitions};
///
/// let tools = tool_definitions(McpMode::Lean, false);
/// assert_eq!(tools.len(), 2);
/// let json = serde_json::to_string(&tools).unwrap();
/// assert!(json.len() <= 1_100, "lean schema length was {}", json.len());
/// ```
#[must_use]
pub fn tool_definitions(mode: McpMode, extended_params: bool) -> Vec<Value> {
    tool_definitions_filtered(mode, extended_params, &[])
}

/// Returns the JSON tool schemas for `tools/list` with optional [`McpMode::Custom`] allowlist filtering.
#[must_use]
pub fn tool_definitions_filtered(
    mode: McpMode,
    extended_params: bool,
    enabled_tools: &[String],
) -> Vec<Value> {
    tool_definitions_for_config(mode, extended_params, enabled_tools, &[])
}

/// Returns the JSON tool schemas for `tools/list` with [`McpMode::Custom`] filtering and `local` root gating.
#[must_use]
pub fn tool_definitions_for_config(
    mode: McpMode,
    extended_params: bool,
    enabled_tools: &[String],
    allow_local_roots: &[PathBuf],
) -> Vec<Value> {
    if mode == McpMode::Discover {
        return discover_tool_definitions();
    }
    let include_full_params = matches!(mode, McpMode::Full | McpMode::Custom);
    let mut fetch_props = json!({
        "url": {"type": "string", "description": "http or https URL"},
        "offset": {"type": "number", "description": "Character offset to start from (default 0)"}
    });
    if (extended_params || include_full_params)
        && let Some(obj) = fetch_props.as_object_mut()
    {
        obj.insert(
            "format".to_string(),
            json!({"type": "string", "description": "Output format: markdown, text, or html"}),
        );
        obj.insert(
            "css_selector".to_string(),
            json!({"type": "string", "description": "Optional CSS selector filter"}),
        );
    }
    if include_full_params && let Some(obj) = fetch_props.as_object_mut() {
        obj.insert(
            "raw".to_string(),
            json!({"type": "boolean", "description": "Disable Markdown negotiation and content pruning (default false)"}),
        );
        obj.insert(
            "outline".to_string(),
            json!({"type": "boolean", "description": "Prepend H1-H3 heading outline with character offsets (default false)"}),
        );
        obj.insert(
            "no_links".to_string(),
            json!({"type": "boolean", "description": "Strip hyperlink targets, keeping anchor text (default false)"}),
        );
        obj.insert(
            "max_chars".to_string(),
            json!({"type": "number", "description": "Max characters for fence-safe Markdown truncation"}),
        );
    }

    let mut tools = vec![
        json!({
            "name": "search",
            "description": "Search the web. Returns the title, URL and snippet of each result. Use fetch to read a page.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum number of results (default 8, at most 20)"},
                    "scope": {"type": "string", "description": "Optional domain/scope"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "fetch",
            "description": "Fetch a web page as Markdown. Reads pages that other fetch tools often can't, such as Reddit and sites behind bot checks. Long pages are split into chunks; to continue, pass the offset given at the end of the previous chunk.",
            "inputSchema": {
                "type": "object",
                "properties": fetch_props,
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
    ];

    if include_full_params {
        tools.push(json!({
            "name": "extract",
            "description": "Fetch a web page and extract content by format, CSS selector, or regex.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "http or https URL"},
                    "format": {"type": "string", "description": "markdown, text, or html (default markdown)"},
                    "css_selector": {"type": "string", "description": "CSS selector to filter elements"},
                    "regex": {"type": "string", "description": "Regex to match element text"},
                    "main_content_only": {"type": "boolean", "description": "Focus on main/article content (default true)"},
                    "raw": {"type": "boolean", "description": "Disable Markdown negotiation and content pruning (default false)"},
                    "outline": {"type": "boolean", "description": "Prepend H1-H3 heading outline with character offsets (default false)"},
                    "no_links": {"type": "boolean", "description": "Strip hyperlink targets, keeping anchor text (default false)"},
                    "max_chars": {"type": "number", "description": "Max characters for fence-safe Markdown truncation"}
                },
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }));
        tools.push(json!({
            "name": "fetch_batch",
            "description": "Concurrently fetch up to 8 URLs as Markdown under bounded memory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "urls": {"type": "array", "items": {"type": "string"}, "description": "List of http/https URLs (max 8)"},
                    "max_chars": {"type": "number", "description": "Max characters per page (default 8000)"}
                },
                "required": ["urls"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }));
        tools.push(json!({
            "name": "map",
            "description": "Discover site URLs from llms.txt, robots.txt, sitemaps, and 1-hop seed links.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "Seed http or https URL"},
                    "max_urls": {"type": "number", "description": "Maximum URLs to return (default 100, max 100)"},
                    "include_links": {"type": "boolean", "description": "Include 1-hop links from seed page (default true)"},
                    "timeout_ms": {"type": "number", "description": "Total timeout in ms (default 15000, max 30000)"}
                },
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }));
        tools.push(json!({
            "name": "search_batch",
            "description": "Run up to 5 web searches sequentially and return per-query deduplicated results.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "queries": {"type": "array", "items": {"type": "string"}, "description": "List of search queries (max 5)"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results per query (default 8, at most 20)"}
                },
                "required": ["queries"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }));
        tools.push(json!({
            "name": "batch",
            "description": "Execute a heterogeneous DAG of up to 32 steps concurrently with $prev.<id> output chaining, per-host rate-limiting, and partial-failure resilience.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "steps": {
                        "type": "array",
                        "description": "Ordered DAG steps with id, tool, args, and optional depends_on",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": {"type": "string"},
                                "tool": {"type": "string"},
                                "args": {"type": "object"},
                                "depends_on": {"type": "array", "items": {"type": "string"}},
                                "select": {"type": "array", "items": {"type": "string"}, "description": "Optional dot-path JSON fields to retain"}
                            },
                            "required": ["tool"]
                        }
                    },
                    "compact": {"type": "boolean", "description": "Emit condensed per-step output (default false)"},
                    "max_concurrency": {"type": "number", "description": "Max concurrent steps (1..=16, default 8)"}
                },
                "required": ["steps"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }));
        tools.extend(domain_tool_definitions(allow_local_roots));
        tools.extend(ext_domain_tool_definitions());
    }

    if mode == McpMode::Custom {
        let allow = resolved_custom_allowlist(enabled_tools);
        tools.retain(|t| {
            t.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| allow.contains(&normalize_tool_name(n)))
        });
    }

    sort_tools_alphabetically(&mut tools);
    tools
}

/// Deterministically sorts tool definitions alphabetically by `name` to keep
/// LLM prompt-cache prefixes stable across calls and modes.
pub(crate) fn sort_tools_alphabetically(tools: &mut [Value]) {
    tools.sort_by(|a, b| {
        let an = a.get("name").and_then(Value::as_str).unwrap_or("");
        let bn = b.get("name").and_then(Value::as_str).unwrap_or("");
        an.cmp(bn)
    });
}

/// Formats a [`SearchResult`] into compact plain text (`MAX_SNIPPET = 500`, `…`).
#[must_use]
pub fn format_search_result(result: &SearchResult, limit: usize) -> String {
    let mut blocks = Vec::new();

    for ans in &result.answers {
        let text = clean_snippet(ans);
        if !text.is_empty() {
            blocks.push(text);
        }
    }

    for box_item in &result.infoboxes {
        let content = clean_snippet(&box_item.content);
        if !content.is_empty() {
            let title = clean_snippet(&box_item.title);
            if title.is_empty() {
                blocks.push(content);
            } else {
                blocks.push(format!("{title}: {content}"));
            }
        }
    }

    let valid_hits = result.hits.iter().filter(|h| !h.url.is_empty()).take(limit);
    for (idx, hit) in valid_hits.enumerate() {
        let rank = idx + 1;
        let title = clean_snippet(&hit.title);
        let snippet = clean_snippet(&hit.snippet);
        let heading = if title.is_empty() {
            hit.url.as_str()
        } else {
            title.as_str()
        };
        let mut entry = format!("{rank}. {heading}\n   {}", hit.url);
        if !snippet.is_empty() {
            entry.push_str("\n   ");
            entry.push_str(&snippet);
        }
        blocks.push(entry);
    }

    if !blocks.is_empty() {
        return blocks.join("\n\n");
    }

    if !result.unresponsive_engines.is_empty() {
        let failed: Vec<String> = result
            .unresponsive_engines
            .iter()
            .map(|(engine, reason)| format!("{engine}: {reason}"))
            .collect();
        return format!(
            "No results found. Engines that failed: {}",
            failed.join("; ")
        );
    }

    "No results found".to_string()
}

fn clean_snippet(raw: &str) -> String {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let prefix: String = chars.by_ref().take(MAX_SNIPPET).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

/// Executes an MCP tool call and returns text output or a human-readable error message.
pub async fn execute_tool(
    name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
) -> std::result::Result<String, String> {
    execute_tool_with_filter(
        name,
        args,
        services,
        cache,
        mode,
        extended_params,
        no_fallbacks,
        &[],
    )
    .await
}

/// Executes an MCP tool call, enforcing [`McpMode::Custom`] `enabled_tools` filtering.
#[allow(clippy::too_many_arguments)]
pub async fn execute_tool_with_filter(
    name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
    enabled_tools: &[String],
) -> std::result::Result<String, String> {
    execute_tool_with_config(
        name,
        args,
        services,
        cache,
        mode,
        extended_params,
        no_fallbacks,
        enabled_tools,
        &[],
    )
    .await
}

/// Executes an MCP tool call, enforcing [`McpMode::Custom`] filtering and `allow_local_roots` gating.
#[allow(clippy::too_many_arguments)]
pub async fn execute_tool_with_config(
    name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
    enabled_tools: &[String],
    allow_local_roots: &[PathBuf],
) -> std::result::Result<String, String> {
    execute_tool_with_options(
        name,
        args,
        services,
        cache,
        mode,
        extended_params,
        no_fallbacks,
        enabled_tools,
        allow_local_roots,
        false,
    )
    .await
}

/// Executes an MCP tool call with full configuration including `compact_schemas` for `Discover` mode.
#[allow(clippy::too_many_arguments)]
pub async fn execute_tool_with_options(
    name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
    enabled_tools: &[String],
    allow_local_roots: &[PathBuf],
    compact_schemas: bool,
) -> std::result::Result<String, String> {
    let norm = normalize_tool_name(name);
    if mode == McpMode::Discover {
        return match norm.as_str() {
            "search_tools" => run_search_tools(args, allow_local_roots, compact_schemas),
            "call_tool" => {
                run_call_tool(
                    args,
                    services,
                    cache,
                    no_fallbacks,
                    allow_local_roots,
                    compact_schemas,
                )
                .await
            }
            _ => Err(format!(
                "Unknown tool: {name} (use search_tools and call_tool in discover mode)"
            )),
        };
    }
    if mode == McpMode::Custom {
        let allow = resolved_custom_allowlist(enabled_tools);
        if !allow.contains(&norm) {
            return Err(format!("Unknown tool: {name}"));
        }
    }

    let allow_extended_tools = matches!(mode, McpMode::Full | McpMode::Custom);
    let exec_mode = if mode == McpMode::Custom {
        McpMode::Full
    } else {
        mode
    };

    match norm.as_str() {
        "batch" if allow_extended_tools => {
            run_batch_tool(args, services, cache, no_fallbacks, allow_local_roots).await
        }
        _ => {
            execute_leaf_tool(
                &norm,
                args,
                services,
                cache,
                exec_mode,
                extended_params,
                no_fallbacks,
                allow_extended_tools,
                allow_local_roots,
            )
            .await
        }
    }
}

/// Canonical list of all leaf tool names accepted by [`execute_leaf_tool`] and `batch`.
pub(crate) const LEAF_TOOL_NAMES: &[&str] = &[
    "search",
    "fetch",
    "extract",
    "fetch_batch",
    "map",
    "search_batch",
    "news",
    "reddit",
    "youtube",
    "doomscroll",
    "intent",
    "media",
    "papers",
    "startups",
    "maps",
    "social",
    "git",
    "design",
    "audit",
    "jobs",
    "research",
    "docs",
    "dataset",
    "pkg",
    "osint",
    "books",
    "ui",
    "fonts",
    "colors",
    "apis",
    "free",
    "skill_search",
    "academia",
    "communities",
    "music",
    "sponsors",
    "investors",
    "visas",
    "shop",
    "deals",
    "prospects",
    "safety",
    "vuln",
    "site_check",
    "patents",
    "legal",
    "local",
];

/// Returns `true` if `name` is a known leaf tool name in [`LEAF_TOOL_NAMES`].
pub(crate) fn is_leaf_tool(name: &str) -> bool {
    LEAF_TOOL_NAMES.contains(&name)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn execute_leaf_tool(
    norm_name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    exec_mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
    allow_extended_tools: bool,
    allow_local_roots: &[PathBuf],
) -> std::result::Result<String, String> {
    match norm_name {
        "search" => run_search(args, services).await,
        "fetch" => {
            run_fetch(
                args,
                services,
                cache,
                exec_mode,
                extended_params,
                no_fallbacks,
            )
            .await
        }
        "extract" if allow_extended_tools => run_extract(args, services, no_fallbacks).await,
        "fetch_batch" if allow_extended_tools => {
            run_fetch_batch(args, services, no_fallbacks).await
        }
        "map" if allow_extended_tools => run_map(args, services).await,
        "search_batch" if allow_extended_tools => run_search_batch(args, services).await,
        "news" if allow_extended_tools => run_news(args, services).await,
        "reddit" if allow_extended_tools => run_reddit(args, services).await,
        "youtube" if allow_extended_tools => run_youtube(args, services).await,
        "doomscroll" if allow_extended_tools => run_doomscroll(args, services).await,
        "intent" if allow_extended_tools => run_intent(args, services).await,
        "media" if allow_extended_tools => run_media(args, services).await,
        "papers" if allow_extended_tools => run_papers(args, services).await,
        "startups" if allow_extended_tools => run_startups(args, services).await,
        "maps" if allow_extended_tools => run_maps(args, services).await,
        "social" if allow_extended_tools => run_social(args, services).await,
        "git" if allow_extended_tools => run_git(args, services).await,
        "design" if allow_extended_tools => run_design(args, services).await,
        "audit" if allow_extended_tools => run_audit(args, services).await,
        "jobs" if allow_extended_tools => run_jobs(args, services).await,
        "research" if allow_extended_tools => run_research(args, services).await,
        "docs" if allow_extended_tools => run_docs(args, services).await,
        "dataset" if allow_extended_tools => run_dataset(args, services).await,
        "pkg" if allow_extended_tools => run_pkg(args, services).await,
        "osint" | "hunter" if allow_extended_tools => run_osint(args, services).await,
        "books" if allow_extended_tools => run_books(args, services).await,
        "ui" if allow_extended_tools => run_ui(args).await,
        "fonts" if allow_extended_tools => run_fonts(args).await,
        "colors" if allow_extended_tools => run_colors(args).await,
        "apis" if allow_extended_tools => run_apis(args).await,
        "free" if allow_extended_tools => run_free(args).await,
        "skill_search" if allow_extended_tools => run_skill_search(args, services).await,
        "academia" if allow_extended_tools => run_academia(args, services).await,
        "communities" if allow_extended_tools => run_communities(args, services).await,
        "music" if allow_extended_tools => run_music(args, services).await,
        "sponsors" if allow_extended_tools => run_sponsors(args, services).await,
        "investors" if allow_extended_tools => run_investors(args, services).await,
        "visas" if allow_extended_tools => run_visas(args, services).await,
        "shop" if allow_extended_tools => run_shop(args, services).await,
        "deals" if allow_extended_tools => run_deals(args, services).await,
        "prospects" if allow_extended_tools => run_prospects(args, services).await,
        "safety" if allow_extended_tools => run_safety(args, services).await,
        "vuln" if allow_extended_tools => run_vuln(args, services).await,
        "site_check" if allow_extended_tools => run_site_check(args, services).await,
        "patents" if allow_extended_tools => run_patents(args, services).await,
        "legal" if allow_extended_tools => run_legal(args, services).await,
        "local" if allow_extended_tools && !allow_local_roots.is_empty() => {
            run_local(args, allow_local_roots).await
        }
        _ => Err(format!("Unknown tool: {norm_name}")),
    }
}

fn domain_tool_definitions(allow_local_roots: &[PathBuf]) -> Vec<Value> {
    let mut defs = vec![
        json!({
            "name": "news",
            "description": "Search tech/global news (HN, Lobsters, Product Hunt, Dev.to, Hashnode, Google News RSS) and Forex Factory economic calendar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query"},
                    "sources": {"type": "array", "items": {"type": "string"}, "description": "Optional sources (hn, lobsters, producthunt, devto, hashnode, google, forexfactory)"},
                    "topic": {"type": "string", "description": "Optional topic (e.g. technology, business, finance)"},
                    "currency": {"type": "string", "description": "Optional Forex Factory currency filter (e.g. USD, EUR)"},
                    "impact": {"type": "string", "description": "Optional Forex Factory impact filter (High, Medium, Low, Holiday)"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "reddit",
            "description": "Search Reddit posts, fetch user posts/comments, or extract a thread/post and comment tree.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "description": "search (default), thread, post, user_posts, or user_comments"},
                    "query": {"type": "string", "description": "Search query, username, or keyword (auto-resolves for thread/post)"},
                    "url": {"type": "string", "description": "Reddit thread URL or permalink to extract"},
                    "subreddit": {"type": "string", "description": "Optional subreddit filter"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "youtube",
            "description": "Search YouTube videos, watch channel RSS feeds, or extract video transcripts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Video search query"},
                    "video": {"type": "string", "description": "Video ID or URL for transcript extraction"},
                    "channel_id": {"type": "string", "description": "Channel ID for RSS feed"},
                    "quote": {"type": "string", "description": "Timestamped quote search in transcript"},
                    "media_sidecar": {"type": "boolean", "description": "Optional: use local media sidecar when available for fallback extraction (default false)"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "doomscroll",
            "description": "Concurrent multi-platform trend radar across Reddit, News, YouTube, GitHub, and X.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": {"type": "string", "description": "Topic to monitor"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum trend items (default 20, max 100)"}
                },
                "required": ["topic"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "intent",
            "description": "Discover user pain points and alternatives for a product or topic.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": {"type": "string", "description": "Product or problem topic"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["topic"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "media",
            "description": "Search Creative Commons and open-source media (Openverse, Wikimedia, Archive, Iconify, NASA, Met, Art Institute, Poly Haven).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Media search query"},
                    "kind": {"type": "string", "description": "all (default), image, audio, video, icon, gif, or 3d"},
                    "sources": {"type": "array", "items": {"type": "string"}, "description": "Optional sources (openverse, wikimedia, archive, iconify, nasa, met, artinstitute, polyhaven)"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "papers",
            "description": "Search academic papers across arXiv, OpenAlex, Semantic Scholar, and Europe PMC.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Research query"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "startups",
            "description": "Search startup launches across YC directory, Show HN, and Product Hunt.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Startup or market query"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "maps",
            "description": "Search places and points of interest via OpenStreetMap Nominatim/Overpass.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Place or address query"},
                    "preset": {"type": "string", "description": "Optional Overpass preset (events-venues, events-vendors, transit)"},
                    "city": {"type": "string", "description": "Optional city name for preset/place search"},
                    "lat": {"type": "number", "description": "Optional latitude"},
                    "lon": {"type": "number", "description": "Optional longitude"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "social",
            "description": "Search public social platforms (x, linkedin, insta, tiktok, facebook) with auth diagnostics.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "platform": {"type": "string", "description": "Platform: x, linkedin, insta, tiktok, or facebook (default x)"},
                    "query": {"type": "string", "description": "Search query, @handle, or URL"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "git",
            "description": "Ingest repos, generate Mermaid diagrams or wikis, and search GitHub/crates.io/npm/PyPI/awesome.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "description": "ingest, diagram, wiki, search, or awesome (default ingest)"},
                    "target": {"type": "string", "description": "Repo slug, URL, or path (for ingest/diagram/wiki)"},
                    "query": {"type": "string", "description": "Search query (for search/awesome)"},
                    "ecosystem": {"type": "string", "description": "github, crates, npm, or pypi (for search)"},
                    "compress": {"type": "boolean", "description": "Compress ingested output"},
                    "anatomy": {"type": "boolean", "description": "Optional: emit compact repository anatomy summary (languages, entrypoints, modules)"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "design",
            "description": "Extract a DESIGN.md specification, color tokens, typography, and motion DNA from a URL.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "Target http or https URL"},
                    "cdp_url": {"type": "string", "description": "Optional CDP HTTP endpoint for rendered styles"}
                },
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "audit",
            "description": "Run a unified SEO, GEO, AEO, or CRO/psychology audit on a URL.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "Target http/https URL (or 'checklist' with cro=true)"},
                    "cro": {"type": "boolean", "description": "Run CRO & behavioral psychology audit instead of SEO/GEO/AEO"},
                    "max_graph_pages": {"type": "number", "description": "Additional internal pages for PageRank graph (default 0, max 50)"}
                },
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
    ];

    if !allow_local_roots.is_empty() {
        defs.push(json!({
            "name": "local",
            "description": "Search allowed local filesystem roots (fuzzy path, BM25 content, AI session logs, and read-only file intel).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query (optional when props, all_drives, or scan is set)"},
                    "mode": {"type": "string", "description": "fuzzy, bm25, or hybrid (default hybrid)"},
                    "sessions": {"type": "boolean", "description": "Search local AI session logs (default false)"},
                    "roots": {"type": "array", "items": {"type": "string"}, "description": "Subset of allowed local roots"},
                    "props": {"type": "string", "description": "Optional file path for read-only properties/SHA-256/MIME inspection"},
                    "all_drives": {"type": "boolean", "description": "List mounted drives/volumes (read-only)"},
                    "scan": {"type": "string", "description": "Optional file path for read-only threat/signature scan"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 25, max 200)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }));
    }

    defs
}

pub(crate) fn parse_format(raw: &str) -> std::result::Result<ExtractFormat, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "markdown" | "md" => Ok(ExtractFormat::Markdown),
        "text" | "txt" => Ok(ExtractFormat::Text),
        "html" => Ok(ExtractFormat::Html),
        other => Err(format!(
            "Unsupported format '{other}': expected markdown, text, or html"
        )),
    }
}

pub(crate) fn parse_number(value: Option<&Value>, default: usize) -> usize {
    let Some(v) = value else {
        return default;
    };
    if v.is_boolean() {
        return default;
    }
    if let Some(u) = v.as_u64() {
        return usize::try_from(u).unwrap_or(usize::MAX);
    }
    if let Some(i) = v.as_i64() {
        return if i < 0 { 0 } else { i as usize };
    }
    if let Some(f) = v.as_f64()
        && f.is_finite()
    {
        return if f < 0.0 { 0 } else { f as usize };
    }
    default
}

/// Strictly parses a `limit` argument, rejecting negative numbers, non-integer floats,
/// strings, booleans, arrays, objects, and explicit `null`.
/// When omitted (`None`), returns `default.clamp(min, max)`.
pub(crate) fn parse_limit_strict(
    value: Option<&Value>,
    default: usize,
    min: usize,
    max: usize,
) -> std::result::Result<usize, String> {
    let Some(v) = value else {
        return Ok(default.clamp(min, max));
    };
    if v.is_null() {
        return Err(
            "invalid limit: null is not allowed; expected a non-negative integer".to_string(),
        );
    }
    if v.is_boolean() {
        return Err(
            "invalid limit: boolean is not allowed; expected a non-negative integer".to_string(),
        );
    }
    if let Some(u) = v.as_u64() {
        let parsed = usize::try_from(u).unwrap_or(max);
        if parsed < min {
            return Err(format!("invalid limit: {parsed} is below minimum {min}"));
        }
        return Ok(parsed.min(max));
    }
    if let Some(i) = v.as_i64() {
        if i < 0 {
            return Err(format!(
                "invalid limit: {i} is negative; expected an integer >= {min}"
            ));
        }
        let parsed = usize::try_from(i).unwrap_or(max);
        if parsed < min {
            return Err(format!("invalid limit: {parsed} is below minimum {min}"));
        }
        return Ok(parsed.min(max));
    }
    if let Some(f) = v.as_f64() {
        if !f.is_finite() {
            return Err("invalid limit: expected a finite non-negative integer".to_string());
        }
        if f < 0.0 {
            return Err(format!(
                "invalid limit: {f} is negative; expected an integer >= {min}"
            ));
        }
        if f.fract() != 0.0 {
            return Err(format!(
                "invalid limit: {f} is not an integer; expected a whole number >= {min}"
            ));
        }
        let parsed = f as usize;
        if parsed < min {
            return Err(format!("invalid limit: {parsed} is below minimum {min}"));
        }
        return Ok(parsed.min(max));
    }
    Err(format!(
        "invalid limit: expected an integer >= {min}, got {v}"
    ))
}

#[cfg(test)]
mod limit_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_limit_strict_accepts_omitted_and_valid_integers() {
        assert_eq!(parse_limit_strict(None, 8, 0, 20), Ok(8));
        assert_eq!(parse_limit_strict(Some(&json!(0)), 8, 0, 20), Ok(0));
        assert_eq!(parse_limit_strict(Some(&json!(5)), 8, 0, 20), Ok(5));
        assert_eq!(parse_limit_strict(Some(&json!(100)), 8, 0, 20), Ok(20));
        assert_eq!(parse_limit_strict(Some(&json!(3.0)), 8, 0, 20), Ok(3));
    }

    #[test]
    fn parse_limit_strict_rejects_invalid_types_and_values() {
        assert!(parse_limit_strict(Some(&json!(-1)), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!(1.5)), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!("abc")), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!("5")), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!(true)), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!(false)), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!(null)), 8, 0, 20).is_err());
    }
}

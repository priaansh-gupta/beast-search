#![forbid(unsafe_code)]
//! MCP tool definitions, argument validation, and search result formatting.

use std::sync::Arc;

use async_trait::async_trait;
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    ChallengeSolver, ExtractFormat, Extractor, Fetcher, SearchProvider, SearchResult,
};
use serde_json::{Map, Value, json};
use url::Url;

use crate::cache::PageCache;
use crate::tools_exec::{
    run_extract, run_fetch, run_fetch_batch, run_map, run_search, run_search_batch,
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
    /// Full scraper mode adding `extract`, `fetch_batch`, `map`, and `search_batch`.
    Full,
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
    let mut fetch_props = json!({
        "url": {"type": "string", "description": "http or https URL"},
        "offset": {"type": "number", "description": "Character offset to start from (default 0)"}
    });
    if (extended_params || mode == McpMode::Full)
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
    if mode == McpMode::Full
        && let Some(obj) = fetch_props.as_object_mut()
    {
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
                    "limit": {"type": "number", "description": "Maximum number of results (default 8, at most 20)"}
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

    if mode == McpMode::Full {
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
                    "limit": {"type": "number", "description": "Maximum results per query (default 8, at most 20)"}
                },
                "required": ["queries"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }));
    }

    tools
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
    match name {
        "search" => run_search(args, services).await,
        "fetch" => run_fetch(args, services, cache, mode, extended_params, no_fallbacks).await,
        "extract" if mode == McpMode::Full => run_extract(args, services, no_fallbacks).await,
        "fetch_batch" if mode == McpMode::Full => {
            run_fetch_batch(args, services, no_fallbacks).await
        }
        "map" if mode == McpMode::Full => run_map(args, services).await,
        "search_batch" if mode == McpMode::Full => run_search_batch(args, services).await,
        other => Err(format!("Unknown tool: {other}")),
    }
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

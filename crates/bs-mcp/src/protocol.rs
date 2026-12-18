#![forbid(unsafe_code)]
//! JSON-RPC 2.0 MCP protocol dispatcher and server state.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::cache::{PageCache, WorkLimiter};
use crate::tools::{McpMode, McpServices, execute_tool_with_config, tool_definitions_for_config};

/// Default MCP protocol version advertised during `initialize`.
pub const DEFAULT_PROTOCOL_VERSION: &str = "2025-11-25";

/// Configuration for [`McpServer`].
#[derive(Debug, Clone, Default)]
pub struct McpConfig {
    /// Tool exposure mode (`Lean` = 2 tools, `Full` = all tools, `Custom` = `enabled_tools` allowlist).
    pub mode: McpMode,
    /// Explicit tool allowlist used when `mode == McpMode::Custom`.
    pub enabled_tools: Vec<String>,
    /// Allowed local filesystem roots for the `local` tool (empty = `local` disabled).
    pub allow_local_roots: Vec<PathBuf>,
    /// Expose `format` and `css_selector` on the `fetch` tool in lean mode.
    pub extended_params: bool,
    /// Disable link-preview fallback user agents when blocked.
    pub no_fallbacks: bool,
    /// Optional external WebSocket CDP endpoint (`ws://` or `wss://`).
    pub cdp_url: Option<String>,
}

/// Serialized JSON-RPC 2.0 response payload with null-id indicator for HTTP 400 mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonRpcOutcome {
    /// Complete JSON-RPC 2.0 response object.
    pub payload: Value,
    /// `true` when the response carries `"id": null` (parse / invalid request errors).
    pub is_null_id: bool,
}

#[derive(Clone)]
struct McpServerInner {
    services: McpServices,
    config: McpConfig,
    cache: PageCache,
    work_limiter: WorkLimiter,
}

/// Transport-agnostic MCP JSON-RPC 2.0 server.
///
/// # Examples
///
/// ```
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// use std::sync::Arc;
/// use async_trait::async_trait;
/// use bs_core::error::Result;
/// use bs_core::traits::{
///     ExtractOptions, ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher,
///     SearchProvider, SearchResult,
/// };
/// use bs_mcp::{McpConfig, McpServer, McpServices};
///
/// struct NoopFetcher;
/// #[async_trait]
/// impl Fetcher for NoopFetcher {
///     async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
///         unreachable!("not called for ping: {}", req.url)
///     }
/// }
/// struct NoopSearch;
/// #[async_trait]
/// impl SearchProvider for NoopSearch {
///     fn name(&self) -> &'static str { "noop" }
///     async fn search(&self, _q: &str, _l: usize) -> Result<SearchResult> {
///         Ok(SearchResult::default())
///     }
/// }
/// struct NoopExtract;
/// impl Extractor for NoopExtract {
///     fn extract_into(&self, _: &[u8], opts: &ExtractOptions, _: &mut String) -> Result<ExtractedPage> {
///         Ok(ExtractedPage { url: opts.base_url.clone(), title: String::new(), text: String::new(), link_count: 0 })
///     }
/// }
///
/// let services = McpServices {
///     fetcher: Arc::new(NoopFetcher),
///     search: Arc::new(NoopSearch),
///     extractor: Arc::new(NoopExtract),
///     challenge_solver: None,
///     cdp_bridge: None,
/// };
/// let server = McpServer::new(services, McpConfig::default());
/// let out = server.handle_line(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#).await.unwrap();
/// assert_eq!(out.payload["result"], serde_json::json!({}));
/// # });
/// ```
#[derive(Clone)]
pub struct McpServer {
    inner: Arc<McpServerInner>,
}

impl McpServer {
    /// Constructs a new [`McpServer`] with default LRU cache and 4-permit work semaphore.
    #[must_use]
    pub fn new(services: McpServices, config: McpConfig) -> Self {
        Self {
            inner: Arc::new(McpServerInner {
                services,
                config,
                cache: PageCache::new(),
                work_limiter: WorkLimiter::default(),
            }),
        }
    }

    /// Returns a reference to the shared page cache.
    #[must_use]
    pub fn cache(&self) -> &PageCache {
        &self.inner.cache
    }

    /// Returns the active server configuration.
    #[must_use]
    pub fn config(&self) -> &McpConfig {
        &self.inner.config
    }

    /// Processes a single JSON-RPC 2.0 input line, returning `None` for notifications.
    pub async fn handle_line(&self, raw_line: &str) -> Option<JsonRpcOutcome> {
        let trimmed = raw_line.trim_start_matches('\u{FEFF}');
        let parsed: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => {
                return Some(JsonRpcOutcome {
                    payload: json!({
                        "jsonrpc": "2.0",
                        "id": Value::Null,
                        "error": {"code": -32700, "message": "Parse error"}
                    }),
                    is_null_id: true,
                });
            }
        };
        self.handle_value(parsed).await
    }

    /// Processes a pre-parsed JSON-RPC 2.0 value, returning `None` for notifications.
    pub async fn handle_value(&self, value: Value) -> Option<JsonRpcOutcome> {
        let Some(obj) = value.as_object() else {
            return Some(JsonRpcOutcome {
                payload: json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {"code": -32600, "message": "Invalid Request"}
                }),
                is_null_id: true,
            });
        };
        self.handle_object(obj).await
    }

    async fn handle_object(&self, msg: &Map<String, Value>) -> Option<JsonRpcOutcome> {
        let id = match msg.get("id") {
            Some(v) if !v.is_null() => v.clone(),
            _ => return None,
        };

        let params = msg
            .get("params")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");

        let result = match method {
            "initialize" => self.handle_initialize(&params),
            "ping" => json!({}),
            "tools/list" => json!({
                "tools": tool_definitions_for_config(
                    self.inner.config.mode,
                    self.inner.config.extended_params,
                    &self.inner.config.enabled_tools,
                    &self.inner.config.allow_local_roots
                )
            }),
            "tools/call" => self.handle_tools_call(&params).await,
            _ => {
                return Some(JsonRpcOutcome {
                    payload: json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {"code": -32601, "message": "Method not found"}
                    }),
                    is_null_id: false,
                });
            }
        };

        Some(JsonRpcOutcome {
            payload: json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": result
            }),
            is_null_id: false,
        })
    }

    fn handle_initialize(&self, params: &Map<String, Value>) -> Value {
        let protocol_version = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_PROTOCOL_VERSION);

        let mut res = json!({
            "protocolVersion": protocol_version,
            "capabilities": {"tools": {}},
            "serverInfo": {
                "name": "beast-search",
                "version": env!("CARGO_PKG_VERSION")
            }
        });

        if let Some(cdp_url) = &self.inner.config.cdp_url
            && let Some(obj) = res.as_object_mut()
        {
            obj.insert(
                "instructions".to_string(),
                Value::String(format!("External CDP fallback configured at {cdp_url}")),
            );
        }
        res
    }

    async fn handle_tools_call(&self, params: &Map<String, Value>) -> Value {
        let name = params.get("name").and_then(Value::as_str).unwrap_or("");
        let arguments = params
            .get("arguments")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        let _permit = self.inner.work_limiter.acquire().await;
        match execute_tool_with_config(
            name,
            &arguments,
            &self.inner.services,
            &self.inner.cache,
            self.inner.config.mode,
            self.inner.config.extended_params,
            self.inner.config.no_fallbacks,
            &self.inner.config.enabled_tools,
            &self.inner.config.allow_local_roots,
        )
        .await
        {
            Ok(text) => json!({
                "content": [{"type": "text", "text": text}]
            }),
            Err(err_text) => json!({
                "content": [{"type": "text", "text": err_text}],
                "isError": true
            }),
        }
    }
}

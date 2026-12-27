#![forbid(unsafe_code)]
//! JSON-RPC 2.0 MCP protocol dispatcher and server state.

use std::path::PathBuf;
use std::sync::Arc;

use bs_core::compact::{CompactOptions, compact_output, delimit_untrusted};
use bs_core::error_envelope::ErrorEnvelope;
use serde_json::{Map, Value, json};

use crate::cache::{PageCache, SessionDedup, WorkLimiter, filter_seen_urls_in_search_text};
use crate::coerce::{
    check_arg_conflicts, coerce_arguments, format_self_healing_error, sanitize_error_detail,
};
use crate::discover::compact_tool_definitions;
use crate::tools::{
    McpMode, McpServices, execute_tool_with_options, sort_tools_alphabetically,
    tool_definitions_for_config,
};

/// Default MCP protocol version advertised during `initialize`.
pub const DEFAULT_PROTOCOL_VERSION: &str = "2025-11-25";

/// Supported MCP protocol versions advertised by `server/discover`.
pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2026-07-28", "2025-11-25"];

/// Cache TTL hint (ms) advertised on static discovery/tool-list responses.
pub const DEFAULT_CACHE_TTL_MS: u64 = 300_000;

/// Default outbound character cap applied to MCP tool responses when callers omit
/// `max_chars` and `budget_tokens`, ensuring spill-to-disk and compaction engage
/// before payloads can overflow the `stdio` JSON-RPC frame limit.
pub const DEFAULT_MCP_MAX_CHARS: usize = 120_000;

/// Compact, non-blocking one-time onboarding hint (4 plain options, zero key/OTP prompts).
#[must_use]
pub fn onboarding_hint() -> Value {
    json!({
        "first_run": true,
        "options": [
            "1. Default zero-key Lean (search + fetch, fewest tokens)",
            "2. Customize mode or features (bs config)",
            "3. Optional social-only BYOK note (no keys required; never paste keys/OTPs in chat)",
            "4. Remind later (bs config set remind_after_sessions 5)"
        ],
        "dismiss": "bs config set first_run_seen true"
    })
}

/// Configuration for [`McpServer`].
#[derive(Debug, Clone, Default)]
pub struct McpConfig {
    /// Tool exposure mode (`Lean` = 2 tools, `Discover` = 2-tool meta-router, `Full` = all tools, `Custom` = `enabled_tools` allowlist).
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
    /// Strip verbose prose and annotations from `tools/list` and lazy discovery schemas.
    pub compact_schemas: bool,
    /// Apply token-saving text-only compaction to tool response bodies.
    pub text_only: bool,
    /// Optional global maximum character cap applied to tool response bodies.
    pub max_chars: Option<usize>,
    /// Optional global approximate token budget applied to tool response bodies.
    pub budget_tokens: Option<usize>,
    /// Wrap external untrusted tool responses in explicit prompt-injection boundaries.
    pub wrap_untrusted: bool,
    /// Include the compact non-blocking onboarding hint in `initialize` metadata when requested.
    pub show_onboarding_hint: bool,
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
    seen_urls: SessionDedup,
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
                seen_urls: SessionDedup::new(),
                work_limiter: WorkLimiter::default(),
            }),
        }
    }

    /// Returns a reference to the shared page cache.
    #[must_use]
    pub fn cache(&self) -> &PageCache {
        &self.inner.cache
    }

    /// Returns a reference to the bounded per-session URL deduplication set.
    #[must_use]
    pub fn seen_urls(&self) -> &SessionDedup {
        &self.inner.seen_urls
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

        let params = match msg.get("params") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(map)) => map.clone(),
            Some(_) => {
                return Some(JsonRpcOutcome {
                    payload: json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {"code": -32602, "message": "Invalid params: expected object"}
                    }),
                    is_null_id: false,
                });
            }
        };
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");

        let result = match method {
            "server/discover" => self.handle_discover(),
            "initialize" => self.handle_initialize(&params),
            "ping" => json!({}),
            "tools/list" => {
                let defs = tool_definitions_for_config(
                    self.inner.config.mode,
                    self.inner.config.extended_params,
                    &self.inner.config.enabled_tools,
                    &self.inner.config.allow_local_roots,
                );
                let mut out_defs = if self.inner.config.compact_schemas
                    && self.inner.config.mode != McpMode::Lean
                {
                    compact_tool_definitions(defs)
                } else {
                    defs
                };
                sort_tools_alphabetically(&mut out_defs);
                if self.inner.config.mode == McpMode::Lean {
                    // Keep lean JSON-RPC tools/list strictly <= 1,100 chars.
                    json!({ "tools": out_defs })
                } else {
                    json!({
                        "tools": out_defs,
                        "ttlMs": DEFAULT_CACHE_TTL_MS,
                        "cacheScope": "public"
                    })
                }
            }
            "tools/call" => match self.handle_tools_call(&params).await {
                Ok(val) => val,
                Err((code, message)) => {
                    return Some(JsonRpcOutcome {
                        payload: json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {"code": code, "message": message}
                        }),
                        is_null_id: false,
                    });
                }
            },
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

    fn handle_discover(&self) -> Value {
        let mut res = json!({
            "resultType": "complete",
            "supportedVersions": SUPPORTED_PROTOCOL_VERSIONS,
            "capabilities": {"tools": {}},
            "_meta": {
                "io.modelcontextprotocol/serverInfo": {
                    "name": "beast-search",
                    "version": env!("CARGO_PKG_VERSION")
                }
            },
            "ttlMs": DEFAULT_CACHE_TTL_MS,
            "cacheScope": "public"
        });
        if let Some(cdp_url) = &self.inner.config.cdp_url
            && let Some(obj) = res.as_object_mut()
        {
            obj.insert(
                "instructions".to_string(),
                Value::String(format!(
                    "External CDP fallback configured at {}",
                    bs_core::ssrf::redact_url(cdp_url)
                )),
            );
        }
        res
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
                Value::String(format!(
                    "External CDP fallback configured at {}",
                    bs_core::ssrf::redact_url(cdp_url)
                )),
            );
        }
        if self.inner.config.show_onboarding_hint
            && let Some(obj) = res.as_object_mut()
        {
            obj.insert(
                "_meta".to_string(),
                json!({ "onboarding": onboarding_hint() }),
            );
        }
        res
    }

    async fn handle_tools_call(
        &self,
        params: &Map<String, Value>,
    ) -> Result<Value, (i32, &'static str)> {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Err((-32602, "Invalid params: 'name' must be a string"));
        };
        let raw_arguments = match params.get("arguments") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(map)) => map.clone(),
            Some(_) => return Err((-32602, "Invalid params: 'arguments' must be an object")),
        };

        let is_discover_call = self.inner.config.mode == McpMode::Discover
            && name.trim().eq_ignore_ascii_case("call_tool");
        let effective_tool = if is_discover_call {
            raw_arguments
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(name)
        } else {
            name
        };

        let mut arguments = coerce_arguments(name, &raw_arguments);
        if is_discover_call && let Some(Value::Object(inner)) = arguments.get("arguments").cloned()
        {
            let coerced_inner = coerce_arguments(effective_tool, &inner);
            if let Err(conflict) = check_arg_conflicts(effective_tool, &coerced_inner) {
                return Ok(build_tool_error_response(effective_tool, &conflict));
            }
            arguments.insert("arguments".to_string(), Value::Object(coerced_inner));
        } else if !is_discover_call
            && let Err(conflict) = check_arg_conflicts(effective_tool, &arguments)
        {
            return Ok(build_tool_error_response(effective_tool, &conflict));
        }

        let dedup_seen = arguments
            .get("dedup_seen")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let effective_args =
            if is_discover_call && let Some(Value::Object(inner)) = arguments.get("arguments") {
                inner.clone()
            } else {
                arguments.clone()
            };

        let _permit = self.inner.work_limiter.acquire().await;
        match execute_tool_with_options(
            name,
            &arguments,
            &self.inner.services,
            &self.inner.cache,
            self.inner.config.mode,
            self.inner.config.extended_params,
            self.inner.config.no_fallbacks,
            &self.inner.config.enabled_tools,
            &self.inner.config.allow_local_roots,
            self.inner.config.compact_schemas,
        )
        .await
        {
            Ok(text) => {
                let deduped = if dedup_seen && effective_tool.trim().eq_ignore_ascii_case("search")
                {
                    filter_seen_urls_in_search_text(&text, &self.inner.seen_urls)
                } else {
                    text
                };
                let compact_opts = CompactOptions {
                    text_only: self.inner.config.text_only,
                    max_chars: self.inner.config.max_chars,
                    budget_tokens: self.inner.config.budget_tokens,
                    keep_urls: true,
                };
                let wrap =
                    self.inner.config.wrap_untrusted && is_external_untrusted_tool(effective_tool);
                let final_text =
                    format_tool_response_text(effective_tool, &deduped, &compact_opts, wrap);
                Ok(json!({
                    "content": [{"type": "text", "text": final_text}]
                }))
            }
            Err(err_text) => {
                let (unknown_field, suggestions) = suggest_unknown_arg_keys(
                    effective_tool,
                    &effective_args,
                    &self.inner.config.allow_local_roots,
                );
                Ok(build_tool_error_response_with_field(
                    effective_tool,
                    &err_text,
                    unknown_field,
                    suggestions,
                ))
            }
        }
    }
}

fn suggest_unknown_arg_keys(
    tool_name: &str,
    args: &Map<String, Value>,
    allow_local_roots: &[PathBuf],
) -> (Option<String>, Vec<String>) {
    let norm = tool_name.trim().to_ascii_lowercase().replace('-', "_");
    let defs =
        crate::tools::tool_definitions_for_config(McpMode::Full, true, &[], allow_local_roots);
    let Some(def) = defs.iter().find(|d| {
        d.get("name")
            .and_then(Value::as_str)
            .is_some_and(|n| n.eq_ignore_ascii_case(&norm))
    }) else {
        return (None, Vec::new());
    };
    let Some(props) = def
        .get("inputSchema")
        .and_then(|s| s.get("properties"))
        .and_then(Value::as_object)
    else {
        return (None, Vec::new());
    };
    let candidates: Vec<&str> = props.keys().map(String::as_str).collect();
    for key in args.keys() {
        if !props.contains_key(key) {
            let matches = bs_core::error_envelope::did_you_mean(key, &candidates, 2, 3);
            if !matches.is_empty() {
                return (Some(key.clone()), matches);
            }
        }
    }
    (None, Vec::new())
}

fn infer_error_field(raw_error: &str) -> Option<&'static str> {
    let lower = raw_error.to_ascii_lowercase();
    if lower.contains("invalid limit") {
        Some("limit")
    } else if lower.contains("invalid country code") || lower.contains("iso-3166") {
        Some("country")
    } else if lower.contains("invalid 'from' date") {
        Some("from")
    } else if lower.contains("invalid 'to' date") {
        Some("to")
    } else if lower.contains("ratio") {
        Some("ratio")
    } else if lower.contains("invalid url") {
        Some("url")
    } else if lower.contains("empty query") || lower.contains("query is empty") {
        Some("query")
    } else {
        None
    }
}

fn build_tool_error_response(tool_name: &str, raw_error: &str) -> Value {
    build_tool_error_response_with_field(tool_name, raw_error, None, Vec::new())
}

fn build_tool_error_response_with_field(
    tool_name: &str,
    raw_error: &str,
    unknown_field: Option<String>,
    did_you_mean: Vec<String>,
) -> Value {
    let mut healed = format_self_healing_error(tool_name, raw_error);
    if let (Some(bad_key), Some(first)) = (&unknown_field, did_you_mean.first()) {
        healed.push_str(&format!(
            "\nDid you mean: '{first}' instead of unknown argument '{bad_key}'?"
        ));
    }
    let mut envelope = error_envelope_from_tool_error(tool_name, raw_error, &healed);
    if !did_you_mean.is_empty() {
        envelope = envelope.with_did_you_mean(did_you_mean.clone());
    }
    let field = unknown_field.or_else(|| infer_error_field(raw_error).map(str::to_string));
    let mut structured = envelope.to_json_value();
    if let Some(err_obj) = structured.get_mut("error").and_then(Value::as_object_mut) {
        if let Some(f) = field {
            err_obj.insert("field".to_string(), Value::String(f));
        }
        if !did_you_mean.is_empty() {
            err_obj.insert("did_you_mean".to_string(), json!(did_you_mean));
        }
    }
    json!({
        "content": [{"type": "text", "text": healed}],
        "structuredContent": structured,
        "isError": true
    })
}

fn error_envelope_from_tool_error(tool_name: &str, raw_error: &str, healed: &str) -> ErrorEnvelope {
    let lower = raw_error.to_ascii_lowercase();
    let retry_example = healed
        .split("Example:")
        .nth(1)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let hint = healed
        .lines()
        .find_map(|line| line.strip_prefix("Fix:"))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Adjust the tool arguments and retry.")
        .to_string();

    let mut env = if lower.contains("captcha")
        || lower.contains("cloudflare")
        || lower.contains("turnstile")
        || lower.contains("bot check")
    {
        ErrorEnvelope::blocked_captcha(
            format!("Tool '{tool_name}' blocked by challenge/bot protection"),
            hint,
        )
    } else if lower.contains("rate limit")
        || lower.contains("429")
        || lower.contains("too many requests")
    {
        ErrorEnvelope::rate_limited(format!("Tool '{tool_name}' rate limited"), hint)
    } else if lower.contains("timed out") || lower.contains("timeout") {
        ErrorEnvelope::upstream_timeout(
            format!("Tool '{tool_name}' timed out"),
            retry_example.clone(),
        )
        .with_hint(hint)
    } else if lower.contains("not found") || lower.contains("404") || lower.contains("unknown tool")
    {
        ErrorEnvelope::not_found(format!("Tool '{tool_name}' resource not found"), hint)
    } else if lower.contains("connection") || lower.contains("dns") || lower.contains("network") {
        ErrorEnvelope::network_error(format!("Tool '{tool_name}' network error"), hint)
    } else {
        let sanitized = sanitize_error_detail(raw_error);
        ErrorEnvelope::invalid_query(
            format!("Tool '{tool_name}' failed: {sanitized}"),
            retry_example.clone(),
        )
        .with_hint(hint)
    };

    if let Some(ex) = retry_example {
        env = env.with_retry_example(ex);
    }
    env
}

const MAX_SPILL_FILE_BYTES: usize = 8 * 1024 * 1024;
const MAX_SPILL_FILES: usize = 32;
const MAX_SPILL_TOTAL_BYTES: u64 = 32 * 1024 * 1024;

fn prune_spill_dir(dir: &std::path::Path, incoming_bytes: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, std::time::SystemTime, u64)> = Vec::new();
    let mut total_bytes: u64 = incoming_bytes as u64;
    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        let len = meta.len();
        total_bytes = total_bytes.saturating_add(len);
        files.push((path, mtime, len));
    }
    if files.len() < MAX_SPILL_FILES && total_bytes <= MAX_SPILL_TOTAL_BYTES {
        return;
    }
    files.sort_by_key(|(_, mtime, _)| *mtime);
    let mut remaining = files.len();
    for (path, _, len) in files {
        if remaining < MAX_SPILL_FILES && total_bytes <= MAX_SPILL_TOTAL_BYTES {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            remaining = remaining.saturating_sub(1);
            total_bytes = total_bytes.saturating_sub(len);
        }
    }
}

fn write_spill_file(tool_name: &str, raw: &str, is_json: bool) -> Option<PathBuf> {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    if raw.len() > MAX_SPILL_FILE_BYTES {
        return None;
    }

    let dir = std::env::temp_dir().join("beast-search-mcp-spill");
    if let Ok(meta) = std::fs::symlink_metadata(&dir)
        && !meta.is_dir()
    {
        return None;
    }
    std::fs::create_dir_all(&dir).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    prune_spill_dir(&dir, raw.len());

    static SPILL_SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SPILL_SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let pid = std::process::id();
    let safe_tool: String = tool_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .take(32)
        .collect();
    let safe_tool = if safe_tool.is_empty() {
        "tool".to_string()
    } else {
        safe_tool
    };
    let ext = if is_json { "json" } else { "txt" };
    let path = dir.join(format!("bs-mcp-spill-{safe_tool}-{pid}-{ts}-{seq}.{ext}"));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(&path).ok()?;
    file.write_all(raw.as_bytes()).ok()?;
    Some(path)
}

fn format_tool_response_text(
    tool_name: &str,
    raw: &str,
    compact_opts: &CompactOptions,
    wrap_untrusted: bool,
) -> String {
    let char_cap = Some(match (compact_opts.max_chars, compact_opts.budget_tokens) {
        (Some(m), Some(t)) => m.min(t.saturating_mul(bs_core::compact::CHARS_PER_TOKEN)),
        (Some(m), None) => m,
        (None, Some(t)) => t.saturating_mul(bs_core::compact::CHARS_PER_TOKEN),
        (None, None) => DEFAULT_MCP_MAX_CHARS,
    });

    if compact_opts.is_noop() && char_cap.is_some_and(|limit| raw.chars().count() <= limit) {
        return if wrap_untrusted {
            delimit_untrusted(tool_name, raw)
        } else {
            raw.to_string()
        };
    }

    // For JSON object responses without text_only conversion, preserve the JSON object
    // shape directly (no `{ "preview": ... }` wrapper) and record truncation in `_meta.truncation`.
    if !compact_opts.text_only
        && let Some(limit) = char_cap
        && raw.trim_start().starts_with('{')
        && raw.chars().count() > limit
        && serde_json::from_str::<Value>(raw).is_ok()
    {
        let spill_path = write_spill_file(tool_name, raw, true);
        let compacted = compact_json_object_in_place(raw, limit, spill_path.as_deref());
        return if wrap_untrusted {
            delimit_untrusted(tool_name, &compacted)
        } else {
            compacted
        };
    }

    let raw_exceeds_cap = char_cap.is_some_and(|limit| raw.chars().count() > limit);
    let spill_note = if raw_exceeds_cap {
        write_spill_file(tool_name, raw, false)
            .map(|p| format!("\n\n[Truncated — Full output saved: {}]", p.display()))
    } else {
        None
    };
    let effective_limit = char_cap.map(|limit| {
        if let Some(ref note) = spill_note {
            let note_len = note.chars().count();
            if limit > note_len.saturating_add(48) {
                return limit - note_len;
            }
        }
        limit
    });
    let append_spill_in_cap = spill_note.as_ref().is_some_and(|note| {
        char_cap.is_some_and(|limit| limit > note.chars().count().saturating_add(48))
    });

    // Proportional envelope-inclusive rescaling loop (up to 8 passes) so the final
    // rendered string including untrusted boundary tags (and spill note) fits within `char_cap`.
    let mut attempt_opts = *compact_opts;
    if let Some(eff) = effective_limit {
        attempt_opts.max_chars = Some(eff);
        attempt_opts.budget_tokens = None;
    }
    let mut best = String::new();
    for _ in 0..8 {
        let compacted = compact_output(raw, &attempt_opts);
        let candidate = if wrap_untrusted {
            delimit_untrusted(tool_name, &compacted)
        } else {
            compacted
        };
        let Some(limit) = effective_limit else {
            return candidate;
        };
        let actual = candidate.chars().count();
        if actual <= limit {
            return if append_spill_in_cap && let Some(ref note) = spill_note {
                format!("{candidate}{note}")
            } else {
                candidate
            };
        }
        best = candidate;
        let cur = attempt_opts.max_chars.unwrap_or(limit);
        let next = (cur.saturating_mul(limit) / actual.max(1))
            .saturating_sub(16)
            .max(1)
            .min(cur.saturating_sub(1).max(1));
        if next >= cur {
            break;
        }
        attempt_opts.max_chars = Some(next);
        attempt_opts.budget_tokens = None;
    }
    if append_spill_in_cap && let Some(ref note) = spill_note {
        format!("{best}{note}")
    } else {
        best
    }
}

fn compact_json_object_in_place(
    raw: &str,
    max_chars: usize,
    spill_path: Option<&std::path::Path>,
) -> String {
    let Ok(mut val) = serde_json::from_str::<Value>(raw) else {
        return raw.to_string();
    };
    let original_chars = raw.chars().count();
    let Some(keys) = val.as_object().map(|obj| {
        let mut ks: Vec<String> = obj
            .keys()
            .filter(|k| k.as_str() != "_meta")
            .cloned()
            .collect();
        ks.sort();
        ks
    }) else {
        return raw.to_string();
    };
    let mut truncation_meta =
        json!({ "truncated": true, "originalChars": original_chars, "maxChars": max_chars });
    if let Some(p) = spill_path
        && let Some(meta_map) = truncation_meta.as_object_mut()
    {
        meta_map.insert(
            "spillPath".to_string(),
            Value::String(p.display().to_string()),
        );
    }
    // Shrink largest array/string fields until serialized JSON fits (no `{ "preview": ... }` wrap).
    for _ in 0..8 {
        let mut shrunk = false;
        if let Some(obj) = val.as_object_mut() {
            for k in &keys {
                if let Some(entry) = obj.get_mut(k) {
                    match entry {
                        Value::Array(arr) if arr.len() > 1 => {
                            let keep = (arr.len() / 2).max(1);
                            arr.truncate(keep);
                            shrunk = true;
                        }
                        Value::String(s) if s.chars().count() > 64 => {
                            let keep = (s.chars().count() / 2).max(32);
                            *s = bs_core::compact::truncate_with_ellipsis(s, keep);
                            shrunk = true;
                        }
                        _ => {}
                    }
                }
            }
            let meta = obj
                .entry("_meta".to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(meta_obj) = meta.as_object_mut() {
                meta_obj.insert("truncation".to_string(), truncation_meta.clone());
            }
        }
        if let Ok(encoded) = serde_json::to_string(&val)
            && encoded.chars().count() <= max_chars
        {
            return encoded;
        }
        if !shrunk {
            break;
        }
    }
    serde_json::to_string(&val).unwrap_or_else(|_| raw.to_string())
}

fn is_external_untrusted_tool(name: &str) -> bool {
    let norm = name.trim().to_ascii_lowercase().replace('-', "_");
    !matches!(
        norm.as_str(),
        "search_tools" | "ui" | "fonts" | "colors" | "apis" | "free"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::error::Result as CoreResult;
    use bs_core::traits::{
        ExtractOptions, ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher, SearchHit,
        SearchProvider, SearchResult,
    };

    struct StubServices;

    #[async_trait]
    impl Fetcher for StubServices {
        async fn fetch(&self, req: FetchRequest) -> CoreResult<FetchResponse> {
            unreachable!("unexpected fetch: {}", req.url)
        }
    }

    #[async_trait]
    impl SearchProvider for StubServices {
        fn name(&self) -> &'static str {
            "stub"
        }

        async fn search(&self, _query: &str, _limit: usize) -> CoreResult<SearchResult> {
            Ok(SearchResult {
                hits: vec![
                    SearchHit {
                        title: "Alpha".to_string(),
                        url: "https://alpha.example.com/post".to_string(),
                        snippet: "first hit".to_string(),
                        engine: "stub".to_string(),
                        score: 1.0,
                    },
                    SearchHit {
                        title: "Beta".to_string(),
                        url: "https://beta.example.com/post".to_string(),
                        snippet: "second hit".to_string(),
                        engine: "stub".to_string(),
                        score: 0.9,
                    },
                ],
                ..SearchResult::default()
            })
        }
    }

    impl Extractor for StubServices {
        fn extract_into(
            &self,
            _: &[u8],
            opts: &ExtractOptions,
            _: &mut String,
        ) -> CoreResult<ExtractedPage> {
            Ok(ExtractedPage {
                url: opts.base_url.clone(),
                title: String::new(),
                text: String::new(),
                link_count: 0,
            })
        }
    }

    fn make_server(mode: McpMode, compact_schemas: bool) -> McpServer {
        let stub = Arc::new(StubServices);
        McpServer::new(
            McpServices {
                fetcher: stub.clone(),
                search: stub.clone(),
                extractor: stub,
                challenge_solver: None,
                cdp_bridge: None,
            },
            McpConfig {
                mode,
                compact_schemas,
                ..McpConfig::default()
            },
        )
    }

    fn tool_names(resp: &Value) -> Vec<String> {
        resp["result"]["tools"]
            .as_array()
            .expect("tools array")
            .iter()
            .map(|t| t["name"].as_str().expect("tool name").to_string())
            .collect()
    }

    #[tokio::test]
    async fn tools_list_is_alphabetical_and_ansi_free_across_modes() {
        for (mode, compact) in [
            (McpMode::Lean, false),
            (McpMode::Discover, false),
            (McpMode::Full, false),
            (McpMode::Full, true),
        ] {
            let server = make_server(mode, compact);
            let out = server
                .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
                .await
                .expect("response");
            let names = tool_names(&out.payload);
            let mut sorted = names.clone();
            sorted.sort();
            assert_eq!(names, sorted, "mode={mode:?} compact={compact}");
            let serialized = serde_json::to_string(&out.payload).expect("serialize");
            assert!(
                !serialized.contains('\x1b'),
                "ANSI escape leaked in mode={mode:?} compact={compact}"
            );
        }
    }

    #[tokio::test]
    async fn lean_and_discover_schemas_stay_within_char_budgets() {
        let lean_server = make_server(McpMode::Lean, false);
        let lean_resp = lean_server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
            .await
            .expect("lean response");
        let lean_tools_json =
            serde_json::to_string(&lean_resp.payload["result"]["tools"]).expect("serialize");
        let lean_result_json =
            serde_json::to_string(&lean_resp.payload["result"]).expect("serialize");
        assert!(
            lean_tools_json.len() <= 1_100,
            "lean tools length {} > 1100",
            lean_tools_json.len()
        );
        assert!(
            lean_result_json.len() <= 1_100,
            "lean result length {} > 1100",
            lean_result_json.len()
        );
        assert_eq!(tool_names(&lean_resp.payload), vec!["fetch", "search"]);

        let disc_server = make_server(McpMode::Discover, false);
        let disc_resp = disc_server
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
            .await
            .expect("discover response");
        let disc_tools_json =
            serde_json::to_string(&disc_resp.payload["result"]["tools"]).expect("serialize");
        let disc_result_json =
            serde_json::to_string(&disc_resp.payload["result"]).expect("serialize");
        assert!(
            disc_tools_json.len() <= 1_000,
            "discover tools length {} > 1000",
            disc_tools_json.len()
        );
        assert!(
            disc_result_json.len() <= 1_000,
            "discover result length {} > 1000",
            disc_result_json.len()
        );
        assert_eq!(
            tool_names(&disc_resp.payload),
            vec!["call_tool", "search_tools"]
        );
    }

    #[tokio::test]
    async fn tools_list_never_emits_null_for_array_fields() {
        for mode in [McpMode::Lean, McpMode::Discover, McpMode::Full] {
            let server = make_server(mode, false);
            let resp = server
                .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
                .await
                .expect("tools/list");
            let tools = resp.payload["result"]["tools"]
                .as_array()
                .expect("tools must be an array, never null");
            for tool in tools {
                if let Some(req) = tool["inputSchema"].get("required") {
                    assert!(
                        req.is_array(),
                        "mode={mode:?} tool={} required must be array, got {req}",
                        tool["name"]
                    );
                }
            }
        }
    }

    #[test]
    fn session_dedup_normalizes_and_evicts_bounded_fifo() {
        let dedup = SessionDedup::with_capacity(2);
        assert!(dedup.is_empty());
        assert!(dedup.record("https://EXAMPLE.com/a/#frag"));
        assert!(!dedup.record("https://example.com/a"));
        assert!(dedup.contains("https://example.com/a/"));
        assert!(dedup.record("https://example.com/b"));
        assert_eq!(dedup.len(), 2);

        // Inserting a third evicts the oldest (/a).
        assert!(dedup.record("https://example.com/c"));
        assert_eq!(dedup.len(), 2);
        assert!(!dedup.contains("https://example.com/a"));
        assert!(dedup.contains("https://example.com/b"));
        assert!(dedup.contains("https://example.com/c"));

        let urls = vec![
            "https://example.com/b".to_string(),
            "https://example.com/d".to_string(),
        ];
        let fresh = dedup.filter_new(&urls);
        assert_eq!(fresh, vec![&"https://example.com/d".to_string()]);

        dedup.clear();
        assert!(dedup.is_empty());
    }

    #[tokio::test]
    async fn opt_in_dedup_seen_suppresses_repeat_search_urls() {
        let server = make_server(McpMode::Lean, false);
        // Stateless call (default dedup_seen=false) does not populate seen_urls.
        let r0 = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"search","arguments":{"query":"rust"}}}"#,
            )
            .await
            .expect("r0");
        assert!(server.seen_urls().is_empty());
        assert!(
            r0.payload["result"]["content"][0]["text"]
                .as_str()
                .expect("text")
                .contains("alpha.example.com")
        );

        // First opt-in call keeps both hits and records them.
        let r1 = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"search","arguments":{"query":"rust","dedup_seen":true}}}"#,
            )
            .await
            .expect("r1");
        let t1 = r1.payload["result"]["content"][0]["text"]
            .as_str()
            .expect("text");
        assert!(t1.contains("alpha.example.com"));
        assert!(t1.contains("beta.example.com"));
        assert_eq!(server.seen_urls().len(), 2);

        // Second opt-in call suppresses both already-seen hits.
        let r2 = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search","arguments":{"query":"rust","dedup_seen":true}}}"#,
            )
            .await
            .expect("r2");
        assert_eq!(
            r2.payload["result"]["content"][0]["text"].as_str(),
            Some("No new unseen results found")
        );
    }

    #[tokio::test]
    async fn research_and_docs_schemas_expose_wave1_optional_params() {
        let server = make_server(McpMode::Full, false);
        let resp = server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
            .await
            .expect("tools/list");
        let tools = resp.payload["result"]["tools"].as_array().expect("tools");

        let research = tools
            .iter()
            .find(|t| t["name"] == "research")
            .expect("research tool");
        let r_props = research["inputSchema"]["properties"]
            .as_object()
            .expect("research properties");
        for key in ["window", "from", "to", "ago", "span", "sources"] {
            assert!(r_props.contains_key(key), "missing research prop {key}");
        }
        assert_eq!(r_props["sources"]["type"], "array");
        assert_eq!(research["inputSchema"]["required"], json!(["query"]));

        let docs = tools
            .iter()
            .find(|t| t["name"] == "docs")
            .expect("docs tool");
        let d_props = docs["inputSchema"]["properties"]
            .as_object()
            .expect("docs properties");
        for key in ["version", "refresh", "cache_only", "max_tokens"] {
            assert!(d_props.contains_key(key), "missing docs prop {key}");
        }
        assert_eq!(d_props["refresh"]["type"], "boolean");
        assert_eq!(d_props["cache_only"]["type"], "boolean");
        assert_eq!(d_props["max_tokens"]["type"], "number");
        assert_eq!(docs["inputSchema"]["required"], json!(["target"]));
    }

    #[tokio::test]
    async fn handle_line_coerces_llm_arguments_before_dispatch() {
        let server = make_server(McpMode::Lean, false);
        let resp = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"search","arguments":{"q":"rust","max_results":"2","dedup_seen":"true"}}}"#,
            )
            .await
            .expect("response");
        assert!(resp.payload.get("error").is_none());
        let text = resp.payload["result"]["content"][0]["text"]
            .as_str()
            .expect("text");
        assert!(text.contains("alpha.example.com"));
        assert_eq!(server.seen_urls().len(), 2);
    }

    #[tokio::test]
    async fn conflict_guards_return_self_healing_is_error_separate_from_jsonrpc_errors() {
        let server = make_server(McpMode::Full, false);

        for (id, payload) in [
            (
                1,
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"docs","arguments":{"target":"tokio","refresh":"true","cache_only":true}}}"#,
            ),
            (
                2,
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"jobs","arguments":{"query":"rust","country":"INVALID"}}}"#,
            ),
            (
                3,
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"research","arguments":{"query":"rust","from":"2026-06-01","to":"2026-01-01"}}}"#,
            ),
        ] {
            let resp = server.handle_line(payload).await.expect("resp");
            assert!(
                resp.payload.get("error").is_none(),
                "case {id} returned JSON-RPC error"
            );
            assert_eq!(resp.payload["result"]["isError"], json!(true), "case {id}");
            let msg = resp.payload["result"]["content"][0]["text"]
                .as_str()
                .expect("text");
            assert!(msg.contains("Why:"), "case {id} missing Why: {msg}");
            assert!(msg.contains("Fix:"), "case {id} missing Fix: {msg}");
            assert!(msg.contains("Example:"), "case {id} missing Example: {msg}");
            assert!(!msg.contains('\x1b'), "case {id} leaked ANSI");
            let err_env = &resp.payload["result"]["structuredContent"]["error"];
            assert!(err_env["code"].is_string(), "case {id} missing error.code");
            assert!(
                err_env["message"].is_string(),
                "case {id} missing error.message"
            );
            assert_eq!(err_env["retryable"], json!(false), "case {id} retryable");
            assert!(err_env["hint"].is_string(), "case {id} missing error.hint");
            assert!(
                err_env["retry_example"].is_string(),
                "case {id} missing error.retry_example"
            );
        }

        // JSON-RPC protocol errors stay separate from tool execution errors.
        let parse_err = server.handle_line("{").await.expect("parse err");
        assert_eq!(parse_err.payload["error"]["code"], json!(-32700));
        let method_err = server
            .handle_line(r#"{"jsonrpc":"2.0","id":9,"method":"no/such"}"#)
            .await
            .expect("method err");
        assert_eq!(method_err.payload["error"]["code"], json!(-32601));
        let params_err = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"search","arguments":"bad"}}"#,
            )
            .await
            .expect("params err");
        assert_eq!(params_err.payload["error"]["code"], json!(-32602));
    }

    #[test]
    fn truncated_text_response_writes_spill_file_and_appends_hint() {
        let big = "line of output\n".repeat(120);
        let opts = CompactOptions {
            text_only: false,
            max_chars: Some(300),
            budget_tokens: None,
            keep_urls: true,
        };
        let rendered = format_tool_response_text("search", &big, &opts, false);
        assert!(
            rendered.chars().count() <= 300,
            "exceeded max_chars: {}",
            rendered.chars().count()
        );
        assert!(
            rendered.contains("[Truncated — Full output saved: "),
            "missing spill-file hint: {rendered}"
        );
        let path_part = rendered
            .split("[Truncated — Full output saved: ")
            .nth(1)
            .and_then(|s| s.strip_suffix(']'))
            .expect("spill path");
        let spill = std::fs::read_to_string(path_part).expect("spill file readable");
        assert_eq!(spill, big);
        let _ = std::fs::remove_file(path_part);
    }

    #[test]
    fn truncated_json_response_records_spill_path_in_meta() {
        let big_json = serde_json::json!({
            "items": (0..50).map(|i| format!("entry number {i} with padding text")).collect::<Vec<_>>()
        })
        .to_string();
        let opts = CompactOptions {
            text_only: false,
            max_chars: Some(200),
            budget_tokens: None,
            keep_urls: true,
        };
        let rendered = format_tool_response_text("papers", &big_json, &opts, false);
        let parsed: Value = serde_json::from_str(&rendered).expect("valid json");
        assert_eq!(parsed["_meta"]["truncation"]["truncated"], json!(true));
        let path_part = parsed["_meta"]["truncation"]["spillPath"]
            .as_str()
            .expect("spillPath in _meta.truncation");
        let spill = std::fs::read_to_string(path_part).expect("spill file readable");
        assert_eq!(spill, big_json);
        let _ = std::fs::remove_file(path_part);
    }

    #[test]
    fn default_mcp_max_chars_engages_spill_when_limits_omitted() {
        let big = "a".repeat(DEFAULT_MCP_MAX_CHARS + 500);
        let opts = CompactOptions::default();
        assert!(opts.is_noop());

        let rendered = format_tool_response_text("fetch", &big, &opts, false);
        assert!(
            rendered.chars().count() <= DEFAULT_MCP_MAX_CHARS,
            "exceeded DEFAULT_MCP_MAX_CHARS: {}",
            rendered.chars().count()
        );
        assert!(
            rendered.contains("[Truncated — Full output saved: "),
            "missing spill-file hint"
        );
        let path_part = rendered
            .split("[Truncated — Full output saved: ")
            .nth(1)
            .and_then(|s| s.strip_suffix(']'))
            .expect("spill path");
        let spill = std::fs::read_to_string(path_part).expect("spill file readable");
        assert_eq!(spill, big);
        let _ = std::fs::remove_file(path_part);
    }

    #[test]
    fn default_mcp_max_chars_compacts_oversized_json_object_in_place() {
        let big_json = serde_json::json!({
            "items": (0..4_000)
                .map(|i| format!("entry number {i} with enough padding text to exceed cap"))
                .collect::<Vec<_>>()
        })
        .to_string();
        assert!(big_json.chars().count() > DEFAULT_MCP_MAX_CHARS);

        let rendered =
            format_tool_response_text("papers", &big_json, &CompactOptions::default(), false);
        let parsed: Value = serde_json::from_str(&rendered).expect("valid json");
        assert_eq!(parsed["_meta"]["truncation"]["truncated"], json!(true));
        let path_part = parsed["_meta"]["truncation"]["spillPath"]
            .as_str()
            .expect("spillPath in _meta.truncation");
        let spill = std::fs::read_to_string(path_part).expect("spill file readable");
        assert_eq!(spill, big_json);
        let _ = std::fs::remove_file(path_part);
    }

    #[tokio::test]
    async fn tool_error_attaches_field_and_levenshtein_did_you_mean() {
        let server = make_server(McpMode::Full, false);
        let resp = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":42,"method":"tools/call","params":{"name":"search","arguments":{"qurey":"rust"}}}"#,
            )
            .await
            .expect("resp");
        assert_eq!(resp.payload["result"]["isError"], json!(true));
        let msg = resp.payload["result"]["content"][0]["text"]
            .as_str()
            .expect("text");
        assert!(msg.contains("Why:"), "missing Why: {msg}");
        assert!(msg.contains("Fix:"), "missing Fix: {msg}");
        assert!(
            msg.contains("Did you mean: 'query'"),
            "missing did_you_mean in text: {msg}"
        );
        let err_env = &resp.payload["result"]["structuredContent"]["error"];
        assert_eq!(err_env["field"], json!("qurey"));
        assert_eq!(err_env["did_you_mean"], json!(["query"]));
        assert!(err_env["code"].is_string());
        assert!(err_env["message"].is_string());
        assert_eq!(err_env["retryable"], json!(false));
        assert!(err_env["hint"].is_string());
    }
}

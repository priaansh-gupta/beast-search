#![forbid(unsafe_code)]
//! JSON-RPC 2.0 MCP protocol dispatcher and server state.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use bs_core::compact::{CompactOptions, compact_output, delimit_untrusted};
use bs_core::error_envelope::ErrorEnvelope;
use serde_json::{Map, Value, json};

use crate::cache::{PageCache, SessionDedup, WorkLimiter, filter_seen_urls_in_search_text};
use crate::coerce::{
    check_arg_conflicts, coerce_arguments, format_self_healing_error, normalize_tool_name,
    sanitize_error_detail, unwrap_bs_run,
};
#[allow(deprecated)]
use crate::tools::{
    BS_RUN_ACTIONS, McpMode, McpServices, action_help_card, bs_run_tool_definition,
    compact_action_schema, execute_leaf_tool, execute_tool_with_options, is_bs_run_action,
    warn_legacy_mode_once,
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
#[optimize(size)]
pub fn onboarding_hint() -> Value {
    json!({
        "first_run": true,
        "options": [
            "1. Default zero-key 1-tool bs_run (53 read-only actions, readOnlyHint: true; use action='help')",
            "2. Filter actions via BS_POLICY_PROFILE / BS_ALLOW_ACTIONS / BS_DENY_ACTIONS (no user-facing --mode flag)",
            "3. Optional social-only auth note (no keys required; never paste keys/OTPs in chat)",
            "4. Remind later (bs config set remind_after_sessions 5)"
        ],
        "dismiss": "bs config set first_run_seen true"
    })
}

/// Configuration for [`McpServer`].
#[allow(deprecated)]
#[derive(Debug, Clone, Default)]
pub struct McpConfig {
    /// Legacy tool exposure mode (deprecated in v0.5.0; MCP exposes unified `bs_run`).
    pub mode: McpMode,
    /// Legacy explicit tool allowlist (deprecated in v0.5.0; use `BS_ALLOW_ACTIONS` / `BS_DENY_ACTIONS`).
    pub enabled_tools: Vec<String>,
    /// Allowed local filesystem roots for the `local` tool (empty = `local` disabled).
    pub allow_local_roots: Vec<PathBuf>,
    /// Expose `format` and `css_selector` on legacy `fetch` schemas.
    pub extended_params: bool,
    /// Disable link-preview fallback user agents when blocked.
    pub no_fallbacks: bool,
    /// Optional external WebSocket CDP endpoint (`ws://` or `wss://`).
    pub cdp_url: Option<String>,
    /// Strip verbose prose and annotations from legacy schema helpers.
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

/// Server-side startup action policy for `bs_run`.
///
/// Precedence: **`deny_actions` > `allow_actions` > `profile`**.
///
/// Environment variables read by [`ActionPolicy::from_env`]:
/// - `BS_POLICY_PROFILE`: `"read-only"` excludes `watch`, `analytics`, and `local`.
/// - `BS_ALLOW_ACTIONS`: comma-separated action allowlist (overrides `profile`).
/// - `BS_DENY_ACTIONS`: comma-separated action denylist (always wins).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionPolicy {
    /// Policy profile name (e.g. `"read-only"`, `"full"`, or `""`).
    pub profile: String,
    /// Optional explicit allowlist overriding `profile`.
    pub allow_actions: Option<HashSet<String>>,
    /// Explicit denylist taking precedence over both `allow_actions` and `profile`.
    pub deny_actions: HashSet<String>,
}

impl ActionPolicy {
    /// Loads startup action policy from `BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, and `BS_DENY_ACTIONS`.
    #[must_use]
    pub fn from_env() -> Self {
        let profile = std::env::var("BS_POLICY_PROFILE").ok();
        let allow = std::env::var("BS_ALLOW_ACTIONS").ok();
        let deny = std::env::var("BS_DENY_ACTIONS").ok();
        Self::from_spec(profile.as_deref(), allow.as_deref(), deny.as_deref())
    }

    /// Parses an [`ActionPolicy`] from optional profile, allow CSV, and deny CSV strings.
    #[must_use]
    pub fn from_spec(profile: Option<&str>, allow: Option<&str>, deny: Option<&str>) -> Self {
        let norm_profile = profile
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let allow_set = allow.and_then(|raw| {
            let parsed = parse_action_csv(raw);
            (!parsed.is_empty()).then_some(parsed)
        });
        let deny_set = deny.map(parse_action_csv).unwrap_or_default();
        Self {
            profile: norm_profile,
            allow_actions: allow_set,
            deny_actions: deny_set,
        }
    }

    /// Returns `true` when `profile` is `"read-only"` (`readonly` / `read_only`).
    #[must_use]
    pub fn is_read_only_profile(&self) -> bool {
        matches!(
            self.profile.as_str(),
            "read-only" | "readonly" | "read_only"
        )
    }

    /// Evaluates whether `action` is allowed under `deny_actions > allow_actions > profile`.
    #[must_use]
    pub fn is_allowed(&self, action: &str) -> bool {
        let norm = normalize_tool_name(action);
        if !is_bs_run_action(&norm) {
            return false;
        }
        if self.deny_actions.contains(&norm) {
            return false;
        }
        if let Some(allow) = &self.allow_actions {
            return allow.contains(&norm);
        }
        !(self.is_read_only_profile() && matches!(norm.as_str(), "watch" | "analytics" | "local"))
    }

    /// Returns all canonical `bs_run` actions permitted by this policy in canonical order.
    #[must_use]
    pub fn allowed_actions(&self) -> Vec<String> {
        BS_RUN_ACTIONS
            .iter()
            .copied()
            .filter(|a| self.is_allowed(a))
            .map(str::to_string)
            .collect()
    }

    /// Returns a concise human-readable reason explaining why `action` was denied.
    #[must_use]
    pub fn denial_reason(&self, action: &str) -> String {
        let norm = normalize_tool_name(action);
        if self.deny_actions.contains(&norm) {
            format!("Action '{norm}' is explicitly blocked by BS_DENY_ACTIONS.")
        } else if self.allow_actions.is_some() {
            format!("Action '{norm}' is not included in BS_ALLOW_ACTIONS.")
        } else if self.is_read_only_profile()
            && matches!(norm.as_str(), "watch" | "analytics" | "local")
        {
            format!("Action '{norm}' is excluded by BS_POLICY_PROFILE='read-only'.")
        } else {
            format!("Action '{norm}' is denied by server policy.")
        }
    }

    /// Returns a compact JSON summary of the active policy for `action="status"`.
    #[must_use]
    pub fn summary(&self) -> Value {
        let mut denied: Vec<&str> = self.deny_actions.iter().map(String::as_str).collect();
        denied.sort_unstable();
        let allowed_count = self.allowed_actions().len();
        json!({
            "profile": if self.profile.is_empty() { "default" } else { self.profile.as_str() },
            "allowed_count": allowed_count,
            "has_allowlist": self.allow_actions.is_some(),
            "denied_actions": denied,
        })
    }
}

fn parse_action_csv(raw: &str) -> HashSet<String> {
    raw.split(',')
        .map(normalize_tool_name)
        .filter(|s| !s.is_empty())
        .collect()
}

/// The 7 lazy MCP reference guides exposed via `resources/list` and `bs://ref/{slug}`.
const REF_GUIDES: &[(&str, &str, &str, &str)] = &[
    (
        "quickstart",
        "Beast Search Quickstart",
        "Calling conventions for the unified bs_run tool, params_json, and help cards.",
        "# Beast Search v0.5.0 Quickstart\n\n\
         MCP exposes a single strict-safe flat tool: `bs_run` (53 read-only actions).\n\
         - Call `{\"action\":\"help\"}` for the grouped 53-action index.\n\
         - Call `{\"action\":\"help\",\"query\":\"<action>\"}` for params, 2 JSON examples & conflicts.\n\
         - Pass common fields (`query`, `url`, `urls`, `limit`, `format`, `text_only`, `budget_tokens`, `max_chars`, `wrap_untrusted`) directly, and action-specific options in `params_json`.\n\
         - Set unused nullable fields to `null`.",
    ),
    (
        "actions",
        "53 Canonical Actions",
        "Complete domain-grouped index of all 53 bs_run read-only actions (markets = #53).",
        "# 53 Canonical `bs_run` Actions\n\n\
         - **core (8)**: `search`, `search_batch`, `fetch`, `fetch_batch`, `extract`, `map`, `research`, `batch`\n\
         - **dev (8)**: `git`, `docs`, `pkg`, `dataset`, `apis`, `free`, `audit`, `skill_search`\n\
         - **design (4)**: `ui`, `fonts`, `colors`, `design`\n\
         - **social/media (9)**: `news`, `reddit`, `youtube`, `social`, `doomscroll`, `intent`, `communities`, `media`, `music`\n\
         - **research (10)**: `papers`, `patents`, `books`, `academia`, `jobs`, `startups`, `investors`, `sponsors`, `maps`, `visas`\n\
         - **commerce/trust (7)**: `shop`, `deals`, `watch`, `prospects`, `safety`, `legal`, `markets`\n\
         - **sec/sys (7)**: `osint`, `vuln`, `site_check`, `local`, `analytics`, `status`, `help`\n\n\
         Note: `batch.items.action` accepts 52 leaf actions (recursive `batch` is disallowed).",
    ),
    (
        "batch",
        "DAG Batch Guide",
        "Rules and limits for heterogeneous DAG execution via action='batch'.",
        "# `bs_run` DAG `batch` Guide\n\n\
         - Max 32 steps per request (`batch` array).\n\
         - 52 leaf actions permitted (recursive `action='batch'` is rejected).\n\
         - `max_concurrency` clamped `1..=16` (default `8`), total timeout `120000 ms`, `outputs_by_id <= 1 MiB`.\n\
         - Use `id`, `depends_on`, `$prev.<id>`, and `select` for DAG chaining and field projection.\n\
         - Pass `{compact, max_concurrency}` in `params_json`.\n\
         - Server-side action policy is enforced on every step inside `batch`.",
    ),
    (
        "errors",
        "Error Envelope v0.5.0",
        "Canonical nested error envelope fields, codes, and self-healing retry behavior.",
        "# Canonical Error Envelope (§4.3)\n\n\
         Tool errors set `isError: true` and emit `structuredContent` matching `schema/error_envelope_v050.json`:\n\
         `{\"error\": {\"code\", \"message\", \"retryable\", \"did_you_mean\"?, \"retry_example\"?, \"hint\", \"expected_schema\"?, \"field\"?}}`\n\n\
         - When `retryable: false`, stop blind retries and adjust arguments using `hint`, `did_you_mean`, and `expected_schema`.\n\
         - Key codes: `INVALID_ARGS`, `UNKNOWN_ACTION`, `ACTION_DENIED_BY_POLICY`, `LOCAL_ROOT_DENIED`, `SSRF_BLOCKED`, `SNAPSHOT_STALE`, `RATE_LIMITED`, `UPSTREAM_TIMEOUT`, `BLOCKED_CAPTCHA`, `NETWORK_ERROR`.",
    ),
    (
        "policy",
        "Action Policy & Security",
        "Startup policy filtering precedence and safety boundaries.",
        "# Action Policy & Security\n\n\
         Startup env vars filter the `bs_run` `action` enum AND enforce runtime checks (`ACTION_DENIED_BY_POLICY`):\n\
         Precedence: **`BS_DENY_ACTIONS` > `BS_ALLOW_ACTIONS` > `BS_POLICY_PROFILE`**.\n\
         - `BS_POLICY_PROFILE=read-only` excludes `watch`, `analytics`, and `local`.\n\
         - `local` additionally requires configured `allow_local_roots` (`LOCAL_ROOT_DENIED` otherwise).\n\
         - SSRF guards block private/loopback/metadata hosts across all network actions.\n\
         - Set `wrap_untrusted: true` to delimit external content against prompt injection.",
    ),
    (
        "pagination",
        "Pagination & Truncation",
        "Offset pagination, snapshot_hash stale detection, cursor footer preservation, and budgets.",
        "# Pagination, Snapshots & Truncation\n\n\
         - `fetch` chunks long pages at `40,000` chars and appends `[Characters X-Y of Z. Use offset=Y to continue]`.\n\
         - Pagination cursor footers are preserved verbatim outside response truncation.\n\
         - Cached pages compute a 64-bit `snapshot_hash`; mismatched hashes signal `SNAPSHOT_STALE`.\n\
         - `budget_tokens` is clamped `64..=32000` and `max_chars` is clamped `256..=120000`.\n\
         - Oversized outputs spill to a private temp file and include the spill path note.",
    ),
    (
        "aliases",
        "Alias & Normalization Map",
        "Canonical alias mappings accepted by bs_run and legacy tool shims.",
        "# Alias & Normalization Map\n\n\
         Hyphens normalize to underscores (`site-check` -> `site_check`). Aliases map automatically:\n\
         - `x`, `twitter`, `linkedin`, `insta`, `instagram`, `tiktok`, `fb`, `facebook` -> `social`\n\
         - `hunter` -> `osint`\n\
         - `mcp_search`, `skill` -> `skill_search`\n\
         - `files` -> `local`\n\
         - `cve`, `sec` -> `vuln`\n\
         - `seo` -> `audit`\n\n\
         `params_json` accepts either a JSON string or object and recovers gracefully from trailing commas.",
    ),
];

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
    policy: ActionPolicy,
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
    /// Constructs a new [`McpServer`], reading startup action policy from environment variables
    /// (`BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, `BS_DENY_ACTIONS`).
    #[allow(deprecated)]
    #[must_use]
    pub fn new(services: McpServices, config: McpConfig) -> Self {
        if config.mode != McpMode::Lean || !config.enabled_tools.is_empty() {
            warn_legacy_mode_once("--mode/--tools");
        }
        Self::with_policy(services, config, ActionPolicy::from_env())
    }

    /// Constructs a new [`McpServer`] with an explicit [`ActionPolicy`].
    #[must_use]
    pub fn with_policy(services: McpServices, config: McpConfig, policy: ActionPolicy) -> Self {
        Self {
            inner: Arc::new(McpServerInner {
                services,
                config,
                policy,
                cache: PageCache::new(),
                seen_urls: SessionDedup::new(),
                work_limiter: WorkLimiter::default(),
            }),
        }
    }

    /// Returns a reference to the active server-side [`ActionPolicy`].
    #[must_use]
    pub fn policy(&self) -> &ActionPolicy {
        &self.inner.policy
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

        if msg.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Some(JsonRpcOutcome {
                payload: json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {
                        "code": -32600,
                        "message": "Invalid Request: missing or invalid 'jsonrpc' field (expected \"2.0\")"
                    }
                }),
                is_null_id: false,
            });
        }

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
                let allowed = self.inner.policy.allowed_actions();
                json!({
                    "tools": [bs_run_tool_definition(&allowed)],
                    "ttlMs": DEFAULT_CACHE_TTL_MS,
                    "cacheScope": "public"
                })
            }
            "resources/list" => self.handle_resources_list(),
            "resources/templates/list" => self.handle_resources_templates_list(),
            "resources/read" => match self.handle_resources_read(&params) {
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

    #[optimize(size)]
    fn handle_resources_list(&self) -> Value {
        let resources: Vec<Value> = REF_GUIDES
            .iter()
            .map(|(slug, name, desc, _)| {
                json!({
                    "uri": format!("bs://ref/{slug}"),
                    "name": name,
                    "description": desc,
                    "mimeType": "text/markdown"
                })
            })
            .collect();
        json!({
            "resources": resources,
            "ttlMs": DEFAULT_CACHE_TTL_MS,
            "cacheScope": "public"
        })
    }

    #[optimize(size)]
    fn handle_resources_templates_list(&self) -> Value {
        json!({
            "resourceTemplates": [
                {
                    "uriTemplate": "bs://ref/{slug}",
                    "name": "Reference Guide",
                    "description": "Compact lazy-loaded Beast Search reference guide (7 guides).",
                    "mimeType": "text/markdown"
                },
                {
                    "uriTemplate": "bs://schema/{action}",
                    "name": "Action Schema",
                    "description": "Compact JSON schema for a single bs_run action.",
                    "mimeType": "application/json"
                }
            ],
            "ttlMs": DEFAULT_CACHE_TTL_MS,
            "cacheScope": "public"
        })
    }

    fn handle_resources_read(
        &self,
        params: &Map<String, Value>,
    ) -> Result<Value, (i32, &'static str)> {
        let Some(uri) = params.get("uri").and_then(Value::as_str).map(str::trim) else {
            return Err((-32602, "Invalid params: 'uri' must be a string"));
        };
        if let Some(slug) = uri.strip_prefix("bs://ref/") {
            let slug_norm = slug.trim().to_ascii_lowercase();
            if let Some((_, _, _, body)) = REF_GUIDES.iter().find(|(s, _, _, _)| *s == slug_norm) {
                return Ok(json!({
                    "contents": [{
                        "uri": uri,
                        "mimeType": "text/markdown",
                        "text": body
                    }]
                }));
            }
            return Err((-32002, "Resource not found"));
        }
        if let Some(action) = uri.strip_prefix("bs://schema/") {
            if let Some(schema) = compact_action_schema(action) {
                let text =
                    serde_json::to_string_pretty(&schema).unwrap_or_else(|_| schema.to_string());
                return Ok(json!({
                    "contents": [{
                        "uri": uri,
                        "mimeType": "application/json",
                        "text": text
                    }]
                }));
            }
            return Err((-32002, "Resource not found"));
        }
        Err((-32002, "Resource not found"))
    }

    fn handle_discover(&self) -> Value {
        let mut res = json!({
            "resultType": "complete",
            "supportedVersions": SUPPORTED_PROTOCOL_VERSIONS,
            "capabilities": {"tools": {}, "resources": {}},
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
            "capabilities": {"tools": {}, "resources": {}},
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

    #[allow(deprecated)]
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

        let norm_call = normalize_tool_name(name);
        if norm_call == "bs_run" {
            return Ok(self.handle_bs_run_call(&raw_arguments).await);
        }

        // Emit one-time deprecation warning only for known legacy tools, not arbitrary unknown names.
        if is_bs_run_action(&norm_call)
            || matches!(norm_call.as_str(), "search_tools" | "call_tool")
        {
            warn_legacy_mode_once(name);
        }
        let is_discover_call = self.inner.config.mode == McpMode::Discover
            && name.trim().eq_ignore_ascii_case("call_tool");
        let effective_tool = if is_discover_call {
            raw_arguments
                .get("name")
                .and_then(Value::as_str)
                .map(normalize_tool_name)
                .unwrap_or_else(|| norm_call.clone())
        } else {
            norm_call.clone()
        };

        if effective_tool != "search_tools"
            && is_bs_run_action(&effective_tool)
            && !self.inner.policy.is_allowed(&effective_tool)
        {
            return Ok(build_policy_denied_response(
                &effective_tool,
                &self.inner.policy.denial_reason(&effective_tool),
            ));
        }

        let mut arguments = coerce_arguments(name, &raw_arguments);
        if is_discover_call && let Some(Value::Object(inner)) = arguments.get("arguments").cloned()
        {
            let coerced_inner = coerce_arguments(&effective_tool, &inner);
            if let Err(conflict) = check_arg_conflicts(&effective_tool, &coerced_inner) {
                return Ok(build_tool_error_response(&effective_tool, &conflict));
            }
            arguments.insert("arguments".to_string(), Value::Object(coerced_inner));
        } else if !is_discover_call
            && let Err(conflict) = check_arg_conflicts(&effective_tool, &arguments)
        {
            return Ok(build_tool_error_response(&effective_tool, &conflict));
        }

        let effective_args =
            if is_discover_call && let Some(Value::Object(inner)) = arguments.get("arguments") {
                inner.clone()
            } else {
                arguments.clone()
            };
        let dedup_seen = effective_args
            .get("dedup_seen")
            .and_then(Value::as_bool)
            .unwrap_or(false);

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
                let deduped = if dedup_seen && effective_tool == "search" {
                    filter_seen_urls_in_search_text(&text, &self.inner.seen_urls)
                } else {
                    text
                };
                let compact_opts = self.effective_compact_opts(&effective_args);
                let wrap = self.resolve_wrap_untrusted(&effective_args, &effective_tool);
                let final_text =
                    format_tool_response_text(&effective_tool, &deduped, &compact_opts, wrap);
                Ok(json!({
                    "content": [{"type": "text", "text": final_text}]
                }))
            }
            Err(err_text) => {
                let dyn_ids = load_dynamic_byo_source_ids();
                let (unknown_field, suggestions) = suggest_unknown_arg_keys_with_dynamic_sources(
                    &effective_tool,
                    &effective_args,
                    &self.inner.config.allow_local_roots,
                    &dyn_ids,
                );
                Ok(build_tool_error_response_with_field(
                    &effective_tool,
                    &err_text,
                    unknown_field,
                    suggestions,
                ))
            }
        }
    }

    #[allow(deprecated)]
    async fn handle_bs_run_call(&self, raw_arguments: &Map<String, Value>) -> Value {
        let mut unwrapped = match unwrap_bs_run(raw_arguments) {
            Ok(u) => u,
            Err(err) => {
                return build_structured_error_response(
                    "bs_run",
                    "INVALID_ARGS",
                    err,
                    false,
                    Some("action".to_string()),
                    Vec::new(),
                    Some(r#"{"action":"help"}"#.to_string()),
                    "Pass a valid 'action' string and optional JSON object string in 'params_json'.".to_string(),
                    None,
                );
            }
        };

        let effective_action = unwrapped.action;
        if !is_bs_run_action(&effective_action) {
            let mut matches =
                bs_core::error_envelope::did_you_mean(&effective_action, BS_RUN_ACTIONS, 3, 3);
            if matches.is_empty() {
                let semantic = match effective_action.as_str() {
                    "arxiv" | "scholar" | "pubmed" | "openalex" => Some("papers"),
                    "npm" | "pypi" | "cargo" | "crates" | "package" => Some("pkg"),
                    "tweet" | "tweets" | "twitter" => Some("social"),
                    "gh" | "github" => Some("git"),
                    "seo" => Some("audit"),
                    "sources" | "source" | "byo" => Some("status"),
                    _ => None,
                };
                if let Some(s) = semantic {
                    matches.push(s.to_string());
                }
            }
            let hint = if let Some(first) = matches.first() {
                format!(
                    "Unknown action '{}'. Did you mean '{first}'? Call {{\"action\":\"help\"}} to list all 53 actions.",
                    unwrapped.raw_action
                )
            } else {
                "Unknown action. Call {\"action\":\"help\"} to list all 53 canonical bs_run actions.".to_string()
            };
            return build_structured_error_response(
                &effective_action,
                "UNKNOWN_ACTION",
                format!("Unknown bs_run action '{}'", unwrapped.raw_action),
                false,
                Some("action".to_string()),
                matches,
                Some(r#"{"action":"help"}"#.to_string()),
                hint,
                None,
            );
        }

        if !self.inner.policy.is_allowed(&effective_action) {
            return build_policy_denied_response(
                &effective_action,
                &self.inner.policy.denial_reason(&effective_action),
            );
        }

        if let Some((bad_key, matches)) = validate_unknown_bs_run_keys(
            &effective_action,
            raw_arguments,
            &unwrapped.args,
            &self.inner.config.allow_local_roots,
        ) {
            let hint = if let Some(first) = matches.first() {
                format!(
                    "Unknown argument '{bad_key}' for action '{effective_action}'. Did you mean '{first}'?"
                )
            } else {
                format!(
                    "Unknown argument '{bad_key}' for action '{effective_action}'. Call {{\"action\":\"help\",\"query\":\"{effective_action}\"}} for valid parameters."
                )
            };
            return build_structured_error_response(
                &effective_action,
                "INVALID_ARGS",
                format!("Unknown argument '{bad_key}' for action '{effective_action}'"),
                false,
                Some(bad_key),
                matches,
                None,
                hint,
                compact_action_schema(&effective_action),
            );
        }

        if let Err(conflict) = check_arg_conflicts(&effective_action, &unwrapped.args) {
            return build_tool_error_response(&effective_action, &conflict);
        }

        let dyn_ids = load_dynamic_byo_source_ids();
        if let Some((bad_field, bad_val, matches)) =
            validate_source_args(&effective_action, &unwrapped.args, &dyn_ids)
        {
            let hint = if let Some(first) = matches.first() {
                format!(
                    "Unsupported {effective_action} source '{bad_val}'. Did you mean '{first}'?"
                )
            } else {
                format!(
                    "Unsupported {effective_action} source '{bad_val}'. Call {{\"action\":\"help\",\"query\":\"{effective_action}\"}} for valid sources."
                )
            };
            return build_structured_error_response(
                &effective_action,
                "INVALID_ARGS",
                format!("unsupported {effective_action} source '{bad_val}'"),
                false,
                Some(bad_field),
                matches,
                None,
                hint,
                compact_action_schema(&effective_action),
            );
        }

        // Promote validated singular `source` to `sources` for actions whose handler only inspects `sources`.
        if matches!(effective_action.as_str(), "news" | "papers")
            && !unwrapped.args.contains_key("sources")
            && let Some(single) = unwrapped
                .args
                .get("source")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            unwrapped.args.insert(
                "sources".to_string(),
                Value::Array(vec![Value::String(single.to_string())]),
            );
        }

        // Fast offline handlers for `help` and `status`.
        if effective_action == "help" {
            let target = unwrapped
                .args
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("");
            return match action_help_card(target) {
                Ok(card) => json!({ "content": [{"type": "text", "text": card}] }),
                Err(err) => {
                    let norm_target = normalize_tool_name(target);
                    let matches =
                        bs_core::error_envelope::did_you_mean(&norm_target, BS_RUN_ACTIONS, 3, 3);
                    build_structured_error_response(
                        "help",
                        "UNKNOWN_ACTION",
                        err,
                        false,
                        Some("query".to_string()),
                        matches,
                        Some(r#"{"action":"help","query":"fetch"}"#.to_string()),
                        "Pass one of the 53 canonical action names in 'query', or omit 'query' for the index.".to_string(),
                        compact_action_schema("help"),
                    )
                }
            };
        }

        if effective_action == "status" {
            let (cached_pages, cached_bytes) = self.inner.cache.stats();
            let payload = json!({
                "tool": "bs_run",
                "version": env!("CARGO_PKG_VERSION"),
                "actions_total": BS_RUN_ACTIONS.len(),
                "policy": self.inner.policy.summary(),
                "cache_entries": cached_pages,
                "cache_bytes": cached_bytes,
                "local_enabled": !self.inner.config.allow_local_roots.is_empty(),
                "byo_sources": crate::tools::byo_sources_summary(),
            });
            return json!({
                "content": [{"type": "text", "text": payload.to_string()}]
            });
        }

        // Bug #1 fix: always evaluate `dedup_seen` against the unwrapped `effective_action`,
        // never against the raw outer tool name `"bs_run"`.
        let dedup_seen = unwrapped
            .args
            .get("dedup_seen")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let _permit = self.inner.work_limiter.acquire().await;
        let mut custom_source_meta: Option<Value> = None;
        let exec_result = if effective_action == "batch" {
            self.exec_bs_run_batch(&unwrapped.args).await
        } else if let Some(custom_id) =
            resolve_custom_source_target(&effective_action, &unwrapped.args)
        {
            let query = unwrapped
                .args
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("");
            let limit = unwrapped
                .args
                .get("limit")
                .and_then(Value::as_u64)
                .map(|n| (n as usize).clamp(1, 50))
                .unwrap_or(10);
            // Leave `wrap_untrusted` to `format_tool_response_text` below so output is wrapped at most once.
            match crate::tools::execute_custom_source_readonly_with_meta(
                &custom_id,
                query,
                limit,
                false,
                &self.inner.services,
                &self.inner.cache,
            )
            .await
            {
                Ok((out, cache_hit)) => {
                    custom_source_meta = Some(json!({
                        "source_id": custom_id,
                        "cache_hit": cache_hit,
                    }));
                    Ok(out)
                }
                Err(e) => Err(e),
            }
        } else {
            execute_leaf_tool(
                &effective_action,
                &unwrapped.args,
                &self.inner.services,
                &self.inner.cache,
                McpMode::Full,
                true,
                self.inner.config.no_fallbacks,
                true,
                &self.inner.config.allow_local_roots,
            )
            .await
        };

        match exec_result {
            Ok(text) => {
                let deduped = if dedup_seen && effective_action == "search" {
                    filter_seen_urls_in_search_text(&text, &self.inner.seen_urls)
                } else {
                    text
                };
                let compact_opts = self.effective_compact_opts(&unwrapped.args);
                let wrap = self.resolve_wrap_untrusted(&unwrapped.args, &effective_action);
                let final_text =
                    format_tool_response_text(&effective_action, &deduped, &compact_opts, wrap);
                let mut resp = json!({
                    "content": [{"type": "text", "text": final_text}]
                });
                if let Some(meta) = custom_source_meta
                    && let Some(obj) = resp.as_object_mut()
                {
                    obj.insert("structuredContent".to_string(), meta);
                }
                resp
            }
            Err(err_text) => {
                if let Some(reason) = err_text.strip_prefix("ACTION_DENIED_BY_POLICY:") {
                    return build_policy_denied_response(&effective_action, reason.trim());
                }
                let dyn_ids = load_dynamic_byo_source_ids();
                let (unknown_field, suggestions) = suggest_unknown_arg_keys_with_dynamic_sources(
                    &effective_action,
                    &unwrapped.args,
                    &self.inner.config.allow_local_roots,
                    &dyn_ids,
                );
                build_tool_error_response_with_field(
                    &effective_action,
                    &err_text,
                    unknown_field,
                    suggestions,
                )
            }
        }
    }

    async fn exec_bs_run_batch(&self, args: &Map<String, Value>) -> Result<String, String> {
        let mut batch_args = args.clone();
        let outer_wrap = self.resolve_wrap_untrusted(&batch_args, "batch");
        if !batch_args.contains_key("steps")
            && let Some(Value::Array(items)) = batch_args.remove("batch")
        {
            let mut translated = Vec::with_capacity(items.len());
            for (idx, item) in items.into_iter().enumerate() {
                let Some(obj) = item.as_object() else {
                    return Err(format!("batch[{idx}] must be an object"));
                };
                let unwrapped_step = unwrap_bs_run(obj)?;
                if unwrapped_step.action == "batch" {
                    return Err("recursive 'batch' step is disallowed inside batch".to_string());
                }
                if !is_bs_run_action(&unwrapped_step.action) {
                    return Err(format!(
                        "UNKNOWN_ACTION: batch[{idx}] action '{}' is invalid",
                        unwrapped_step.raw_action
                    ));
                }
                if !self.inner.policy.is_allowed(&unwrapped_step.action) {
                    return Err(format!(
                        "ACTION_DENIED_BY_POLICY: {}",
                        self.inner.policy.denial_reason(&unwrapped_step.action)
                    ));
                }
                let mut step_args = unwrapped_step.args;
                if outer_wrap {
                    step_args.remove("wrap_untrusted");
                }
                let step_id = step_args
                    .remove("id")
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default();
                let depends_on = step_args
                    .remove("depends_on")
                    .unwrap_or_else(|| Value::Array(Vec::new()));
                let select = step_args
                    .remove("select")
                    .unwrap_or_else(|| Value::Array(Vec::new()));
                let mut step = Map::new();
                if !step_id.is_empty() {
                    step.insert("id".to_string(), Value::String(step_id));
                }
                step.insert("tool".to_string(), Value::String(unwrapped_step.action));
                step.insert("args".to_string(), Value::Object(step_args));
                if depends_on.is_array() {
                    step.insert("depends_on".to_string(), depends_on);
                }
                if select.is_array() {
                    step.insert("select".to_string(), select);
                }
                translated.push(Value::Object(step));
            }
            batch_args.insert("steps".to_string(), Value::Array(translated));
        } else if let Some(Value::Array(steps)) = batch_args.get_mut("steps") {
            for (idx, step) in steps.iter_mut().enumerate() {
                if outer_wrap
                    && let Some(step_obj) = step.as_object_mut()
                    && let Some(step_args) = step_obj.get_mut("args").and_then(Value::as_object_mut)
                {
                    step_args.remove("wrap_untrusted");
                }
                let Some(tool) = step
                    .get("tool")
                    .or_else(|| step.get("action"))
                    .and_then(Value::as_str)
                else {
                    continue;
                };
                let norm_step = normalize_tool_name(tool);
                if norm_step == "batch" {
                    return Err(format!(
                        "recursive 'batch' step is disallowed at steps[{idx}]"
                    ));
                }
                if is_bs_run_action(&norm_step) && !self.inner.policy.is_allowed(&norm_step) {
                    return Err(format!(
                        "ACTION_DENIED_BY_POLICY: {}",
                        self.inner.policy.denial_reason(&norm_step)
                    ));
                }
            }
        }
        crate::tools_exec::run_batch_tool(
            &batch_args,
            &self.inner.services,
            &self.inner.cache,
            self.inner.config.no_fallbacks,
            &self.inner.config.allow_local_roots,
            &self.inner.policy,
        )
        .await
    }

    fn effective_compact_opts(&self, args: &Map<String, Value>) -> CompactOptions {
        let text_only = args
            .get("text_only")
            .and_then(Value::as_bool)
            .unwrap_or(self.inner.config.text_only);
        let max_chars = args
            .get("max_chars")
            .and_then(Value::as_u64)
            .map(|n| (n as usize).clamp(256, DEFAULT_MCP_MAX_CHARS))
            .or(self.inner.config.max_chars);
        let budget_tokens = args
            .get("budget_tokens")
            .and_then(Value::as_u64)
            .map(|n| (n as usize).clamp(64, 32_000))
            .or(self.inner.config.budget_tokens);
        CompactOptions {
            text_only,
            max_chars,
            budget_tokens,
            keep_urls: true,
        }
    }

    fn resolve_wrap_untrusted(&self, args: &Map<String, Value>, action: &str) -> bool {
        let requested = args
            .get("wrap_untrusted")
            .and_then(Value::as_bool)
            .unwrap_or(self.inner.config.wrap_untrusted);
        requested && is_external_untrusted_tool(action)
    }
}

fn load_dynamic_byo_source_ids() -> Vec<String> {
    bs_core::overlay::load_custom_sources_default()
        .items
        .into_iter()
        .filter(bs_core::overlay::CustomSourceSpec::is_enabled)
        .map(|s| s.id)
        .collect()
}

fn resolve_custom_source_target(action: &str, args: &Map<String, Value>) -> Option<String> {
    let specs = bs_core::overlay::load_custom_sources_default();
    let enabled: Vec<&bs_core::overlay::CustomSourceSpec> =
        specs.items.iter().filter(|s| s.is_enabled()).collect();

    if action == "sources" {
        let candidate = args
            .get("source")
            .or_else(|| args.get("id"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())?;
        return bs_core::overlay::find_custom_source(&specs.items, candidate)
            .map(|s| s.id.clone())
            .or_else(|| Some(candidate.to_string()));
    }
    if let Some(found) = bs_core::overlay::find_custom_source(&specs.items, action)
        && found.is_enabled()
    {
        return Some(found.id.clone());
    }
    if let Some(candidate) = args
        .get("custom_source")
        .or_else(|| args.get("source"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && let Some(found) = enabled
            .iter()
            .find(|s| s.id.eq_ignore_ascii_case(candidate))
    {
        return Some(found.id.clone());
    }
    if let Some(arr) = args.get("sources").and_then(Value::as_array) {
        for item in arr {
            if let Some(candidate) = item.as_str().map(str::trim).filter(|s| !s.is_empty())
                && let Some(found) = enabled
                    .iter()
                    .find(|s| s.id.eq_ignore_ascii_case(candidate))
            {
                return Some(found.id.clone());
            }
        }
    }
    None
}

const BS_RUN_META_KEYS: &[&str] = &[
    "action",
    "query",
    "url",
    "urls",
    "limit",
    "format",
    "text_only",
    "budget_tokens",
    "max_chars",
    "wrap_untrusted",
    "params_json",
    "batch",
    "dedup_seen",
    "source",
    "sources",
    "custom_source",
];

#[allow(deprecated)]
fn allowed_keys_for_bs_run_action(
    effective_action: &str,
    allow_local_roots: &[PathBuf],
) -> HashSet<String> {
    let mut allowed: HashSet<String> = BS_RUN_META_KEYS
        .iter()
        .copied()
        .map(str::to_string)
        .collect();
    let defs =
        crate::tools::tool_definitions_for_config(McpMode::Full, true, &[], allow_local_roots);
    if let Some(def) = defs.iter().find(|d| {
        d.get("name")
            .and_then(Value::as_str)
            .is_some_and(|n| n.eq_ignore_ascii_case(effective_action))
    }) && let Some(props) = def
        .get("inputSchema")
        .and_then(|s| s.get("properties"))
        .and_then(Value::as_object)
    {
        for key in props.keys() {
            allowed.insert(key.clone());
        }
    }
    if let Some(schema) = compact_action_schema(effective_action)
        && let Some(props) = schema.get("properties").and_then(Value::as_object)
    {
        for key in props.keys() {
            allowed.insert(key.clone());
        }
    }
    match effective_action {
        "batch" => {
            for k in [
                "steps",
                "compact",
                "max_concurrency",
                "id",
                "depends_on",
                "select",
            ] {
                allowed.insert(k.to_string());
            }
        }
        "reddit" => {
            for k in ["max_depth", "max_comments"] {
                allowed.insert(k.to_string());
            }
        }
        "watch" => {
            for k in [
                "mode",
                "subaction",
                "css",
                "css_selector",
                "json_path",
                "preset",
                "previous_snapshot",
                "current_snapshot",
            ] {
                allowed.insert(k.to_string());
            }
        }
        "extract" => {
            allowed.insert("preset".to_string());
        }
        "fonts" => {
            for k in [
                "action",
                "heading",
                "heading_family",
                "body",
                "body_family",
                "mono",
                "mono_family",
                "heading_px",
                "scale_sizes_px",
                "weights_used",
                "measure_chars",
                "fallback_stack",
                "uses_tabular_nums",
            ] {
                allowed.insert(k.to_string());
            }
        }
        "colors" => {
            for k in ["swatches", "industry", "target_ratio"] {
                allowed.insert(k.to_string());
            }
        }
        "design" => {
            for k in [
                "grade",
                "action",
                "export",
                "breakpoints",
                "patterns",
                "lint",
            ] {
                allowed.insert(k.to_string());
            }
        }
        "safety" => {
            allowed.insert("endpoint".to_string());
        }
        "osint" => {
            for k in ["first", "last"] {
                allowed.insert(k.to_string());
            }
        }
        "news" => {
            for k in ["window", "days", "since", "until"] {
                allowed.insert(k.to_string());
            }
        }
        "analytics" => {
            for k in ["mode", "subaction"] {
                allowed.insert(k.to_string());
            }
        }
        "markets" => {
            for k in ["country", "category", "offline"] {
                allowed.insert(k.to_string());
            }
        }
        _ => {}
    }
    allowed
}

fn validate_unknown_bs_run_keys(
    effective_action: &str,
    raw_arguments: &Map<String, Value>,
    unwrapped_args: &Map<String, Value>,
    allow_local_roots: &[PathBuf],
) -> Option<(String, Vec<String>)> {
    let allowed = allowed_keys_for_bs_run_action(effective_action, allow_local_roots);
    let mut candidates: Vec<&str> = allowed.iter().map(String::as_str).collect();
    candidates.sort_unstable();

    for key in unwrapped_args.keys() {
        if !allowed.contains(key) {
            let matches = bs_core::error_envelope::did_you_mean(key, &candidates, 2, 3);
            return Some((key.clone(), matches));
        }
    }
    for (key, val) in raw_arguments {
        if val.is_null() && !allowed.contains(key) {
            let matches = bs_core::error_envelope::did_you_mean(key, &candidates, 2, 3);
            return Some((key.clone(), matches));
        }
    }
    None
}

fn validate_source_args(
    effective_action: &str,
    args: &Map<String, Value>,
    dynamic_source_ids: &[String],
) -> Option<(String, String, Vec<String>)> {
    if !matches!(
        effective_action,
        "news" | "papers" | "books" | "media" | "dataset" | "research"
    ) {
        return None;
    }
    let static_sources = known_sources_for_tool(effective_action);
    let mut pool: Vec<&str> = static_sources.to_vec();
    for id in dynamic_source_ids {
        if !id.trim().is_empty() {
            pool.push(id.as_str());
        }
    }
    if let Some(s) = args.get("source").and_then(Value::as_str) {
        let trimmed = s.trim();
        if !trimmed.is_empty() && !pool.iter().any(|a| a.eq_ignore_ascii_case(trimmed)) {
            let matches = bs_core::error_envelope::did_you_mean(trimmed, &pool, 3, 3);
            return Some(("source".to_string(), trimmed.to_string(), matches));
        }
    }
    if let Some(arr) = args.get("sources").and_then(Value::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                let trimmed = s.trim();
                if !trimmed.is_empty() && !pool.iter().any(|a| a.eq_ignore_ascii_case(trimmed)) {
                    let matches = bs_core::error_envelope::did_you_mean(trimmed, &pool, 3, 3);
                    return Some(("sources".to_string(), trimmed.to_string(), matches));
                }
            }
        }
    }
    None
}

fn known_sources_for_tool(tool_norm: &str) -> &'static [&'static str] {
    match tool_norm {
        "news" => &[
            "hn",
            "hackernews",
            "hacker_news",
            "lobsters",
            "producthunt",
            "product_hunt",
            "ph",
            "devto",
            "dev.to",
            "hashnode",
            "google",
            "googlenews",
            "google_news",
            "gnews",
            "forexfactory",
            "forex_factory",
            "ff",
            "forex",
            "fx",
        ],
        "papers" => &[
            "arxiv",
            "openalex",
            "semanticscholar",
            "semantic_scholar",
            "s2",
            "europepmc",
            "europe_pmc",
            "pmc",
            "pubmed",
            "pmid",
            "ncbi",
            "biorxiv",
            "medrxiv",
            "clinicaltrials",
            "clinical_trials",
            "ctgov",
            "trials",
        ],
        "books" => &[
            "openlibrary",
            "ol",
            "archive",
            "ia",
            "doab",
            "openstax",
            "gutendex",
            "gutenberg",
            "google",
        ],
        "media" => &[
            "openverse",
            "wikimedia",
            "archive",
            "iconify",
            "nasa",
            "met",
            "artinstitute",
            "polyhaven",
        ],
        "dataset" => &[
            "huggingface",
            "hf",
            "zenodo",
            "openml",
            "worldbank",
            "owid",
            "datagov",
        ],
        "research" => &[
            "web",
            "arxiv",
            "openalex",
            "europepmc",
            "hn",
            "reddit",
            "github",
            "docs",
        ],
        "fonts" => &["google", "fontshare", "fontsource", "system"],
        _ => &[],
    }
}

#[allow(deprecated)]
fn suggest_unknown_arg_keys_with_dynamic_sources(
    tool_name: &str,
    args: &Map<String, Value>,
    allow_local_roots: &[PathBuf],
    dynamic_source_ids: &[String],
) -> (Option<String>, Vec<String>) {
    let norm = normalize_tool_name(tool_name);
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
    // Validate JSON Schema enum values for known string properties.
    for (key, val) in args {
        let Some(prop_schema) = props.get(key) else {
            continue;
        };
        if let Some(s) = val.as_str()
            && let Some(enum_vals) = prop_schema.get("enum").and_then(Value::as_array)
        {
            let allowed: Vec<&str> = enum_vals.iter().filter_map(Value::as_str).collect();
            if !allowed.is_empty() && !allowed.iter().any(|a| a.eq_ignore_ascii_case(s)) {
                let matches = bs_core::error_envelope::did_you_mean(s, &allowed, 2, 3);
                if !matches.is_empty() {
                    return (Some(key.clone()), matches);
                }
            }
        }
    }
    // Validate `source` / `sources` values including dynamic BYO source IDs.
    let static_sources = known_sources_for_tool(&norm);
    if !static_sources.is_empty() || !dynamic_source_ids.is_empty() {
        let mut pool: Vec<&str> = static_sources.to_vec();
        for id in dynamic_source_ids {
            if !id.trim().is_empty() {
                pool.push(id.as_str());
            }
        }
        if let Some(s) = args.get("source").and_then(Value::as_str)
            && !pool.iter().any(|a| a.eq_ignore_ascii_case(s.trim()))
        {
            let matches = bs_core::error_envelope::did_you_mean(s.trim(), &pool, 2, 3);
            if !matches.is_empty() {
                return (Some("source".to_string()), matches);
            }
        }
        if let Some(arr) = args.get("sources").and_then(Value::as_array) {
            for item in arr {
                if let Some(s) = item.as_str()
                    && !s.trim().is_empty()
                    && !pool.iter().any(|a| a.eq_ignore_ascii_case(s.trim()))
                {
                    let matches = bs_core::error_envelope::did_you_mean(s.trim(), &pool, 2, 3);
                    if !matches.is_empty() {
                        return (Some("sources".to_string()), matches);
                    }
                }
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

fn build_policy_denied_response(action: &str, reason: &str) -> Value {
    build_structured_error_response(
        action,
        "ACTION_DENIED_BY_POLICY",
        reason.to_string(),
        false,
        Some("action".to_string()),
        Vec::new(),
        Some(r#"{"action":"help"}"#.to_string()),
        "Update BS_POLICY_PROFILE / BS_ALLOW_ACTIONS / BS_DENY_ACTIONS (precedence: deny > allow > profile) to permit this action.".to_string(),
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_structured_error_response(
    tool_name: &str,
    code: &str,
    message: String,
    retryable: bool,
    field: Option<String>,
    did_you_mean: Vec<String>,
    retry_example: Option<String>,
    hint: String,
    expected_schema: Option<Value>,
) -> Value {
    let mut env = ErrorEnvelope::new(code, message.clone(), retryable, hint.clone());
    if !did_you_mean.is_empty() {
        env = env.with_did_you_mean(did_you_mean);
    }
    if let Some(ex) = retry_example {
        env = env.with_retry_example(ex);
    }
    if let Some(f) = field {
        env = env.with_field(f);
    }
    if let Some(schema) = expected_schema {
        env = env.with_expected_schema(schema);
    }
    let text = format!("Tool '{tool_name}' failed ({code}): {message}\nFix: {hint}");
    json!({
        "content": [{"type": "text", "text": text}],
        "structuredContent": env.to_json_value(),
        "isError": true
    })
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
        envelope = envelope.with_did_you_mean(did_you_mean);
    }
    if let Some(field) = unknown_field.or_else(|| infer_error_field(raw_error).map(str::to_string))
    {
        envelope = envelope.with_field(field);
    }
    // Attach compact expected_schema echo for the failing action on non-retryable validation errors.
    if !envelope.error.retryable
        && envelope.error.expected_schema.is_none()
        && let Some(schema) = compact_action_schema(tool_name)
    {
        envelope = envelope.with_expected_schema(schema);
    }
    json!({
        "content": [{"type": "text", "text": healed}],
        "structuredContent": envelope.to_json_value(),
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

    let mut env = if lower.contains("action_denied_by_policy") {
        ErrorEnvelope::new(
            "ACTION_DENIED_BY_POLICY",
            sanitize_error_detail(raw_error),
            false,
            hint,
        )
    } else if lower.contains("sensitive_path_denied") {
        ErrorEnvelope::new(
            "SENSITIVE_PATH_DENIED",
            sanitize_error_detail(raw_error),
            false,
            hint,
        )
    } else if lower.contains("local_root_denied") {
        ErrorEnvelope::new(
            "LOCAL_ROOT_DENIED",
            sanitize_error_detail(raw_error),
            false,
            hint,
        )
    } else if lower.contains("snapshot_stale") {
        ErrorEnvelope::new(
            "SNAPSHOT_STALE",
            sanitize_error_detail(raw_error),
            true,
            "Restart pagination from offset=0 to obtain a fresh snapshot_hash.",
        )
    } else if lower.contains("ssrf")
        || lower.contains("is not a public address")
        || lower.contains("non-public")
    {
        ErrorEnvelope::new(
            "SSRF_BLOCKED",
            sanitize_error_detail(raw_error),
            false,
            hint,
        )
    } else if lower.contains("unknown_action") {
        ErrorEnvelope::new(
            "UNKNOWN_ACTION",
            sanitize_error_detail(raw_error),
            false,
            hint,
        )
    } else if lower.contains("invalid limit")
        || lower.contains("negative")
        || lower.contains("exceeds maximum")
    {
        ErrorEnvelope::new(
            "INVALID_ARGS",
            format!(
                "Tool '{tool_name}' failed: {}",
                sanitize_error_detail(raw_error)
            ),
            false,
            hint,
        )
    } else if lower.contains("cannot both be true") || lower.contains("inverted date range") {
        ErrorEnvelope::new(
            "FLAG_CONFLICT",
            format!(
                "Tool '{tool_name}' failed: {}",
                sanitize_error_detail(raw_error)
            ),
            false,
            hint,
        )
    } else if lower.contains("captcha")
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
    } else if lower.contains("invalid_args")
        || lower.contains("invalid value")
        || lower.contains("invalid 'from' date")
        || lower.contains("invalid 'to' date")
        || lower.contains("unsupported ")
        || lower.contains("unknown ")
        || lower.contains("must be a ")
        || lower.contains("must be an ")
        || lower.contains("expected ")
    {
        ErrorEnvelope::new(
            "INVALID_ARGS",
            format!(
                "Tool '{tool_name}' failed: {}",
                sanitize_error_detail(raw_error)
            ),
            false,
            hint,
        )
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

/// Extracts a trailing pagination cursor footer line so it is preserved verbatim
/// outside body truncation.
fn split_pagination_footer(raw: &str) -> (&str, Option<&str>) {
    let trimmed_end = raw.trim_end();
    if let Some(pos) = trimmed_end.rfind("\n\n[") {
        let candidate = &trimmed_end[pos + 2..];
        if candidate.ends_with(']') && is_pagination_footer(candidate) {
            return (&trimmed_end[..pos], Some(candidate));
        }
    }
    if let Some(pos) = trimmed_end.rfind("\n[") {
        let candidate = &trimmed_end[pos + 1..];
        if candidate.ends_with(']') && is_pagination_footer(candidate) {
            return (&trimmed_end[..pos], Some(candidate));
        }
    }
    (raw, None)
}

fn is_pagination_footer(candidate: &str) -> bool {
    let lower = candidate.to_ascii_lowercase();
    (lower.contains("use offset=") && lower.contains("to continue"))
        || lower.starts_with("[next cursor:")
        || lower.starts_with("[cursor:")
        || lower.starts_with("[snapshot_hash:")
}

fn format_tool_response_text(
    tool_name: &str,
    raw: &str,
    compact_opts: &CompactOptions,
    wrap_untrusted: bool,
) -> String {
    let (body_raw, pagination_footer) = split_pagination_footer(raw);
    let formatted_body = format_body_within_cap(tool_name, body_raw, compact_opts, wrap_untrusted);
    if let Some(footer) = pagination_footer {
        format!("{formatted_body}\n\n{footer}")
    } else {
        formatted_body
    }
}

fn format_body_within_cap(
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

    let wrap_overhead = if wrap_untrusted {
        delimit_untrusted(tool_name, "").chars().count()
    } else {
        0
    };

    if compact_opts.is_noop()
        && char_cap.is_some_and(|limit| raw.chars().count().saturating_add(wrap_overhead) <= limit)
    {
        return if wrap_untrusted {
            delimit_untrusted(tool_name, raw)
        } else {
            raw.to_string()
        };
    }

    // For JSON object responses without text_only conversion, preserve the JSON object
    // shape directly (no `{ "preview": ... }` wrapper) and record truncation in `_meta.truncation`.
    let json_cap = char_cap.map(|limit| {
        if wrap_untrusted && limit > wrap_overhead.saturating_add(32) {
            limit - wrap_overhead
        } else {
            limit
        }
    });
    if !compact_opts.text_only
        && let Some(limit) = json_cap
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
    // Shrink largest array/string fields recursively until serialized JSON fits (no `{ "preview": ... }` wrap).
    for pass in 0..16 {
        let aggressive = pass >= 6;
        let mut shrunk = false;
        if let Some(obj) = val.as_object_mut() {
            for k in &keys {
                if let Some(entry) = obj.get_mut(k)
                    && shrink_json_value(entry, aggressive)
                {
                    shrunk = true;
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
        if !shrunk && aggressive {
            break;
        }
    }
    serde_json::to_string(&val).unwrap_or_else(|_| raw.to_string())
}

fn shrink_json_value(val: &mut Value, aggressive: bool) -> bool {
    let mut shrunk = false;
    match val {
        Value::Array(arr) => {
            if arr.len() > 1 {
                let keep = (arr.len() / 2).max(1);
                arr.truncate(keep);
                shrunk = true;
            } else if aggressive && !arr.is_empty() {
                arr.clear();
                shrunk = true;
            }
            for item in arr.iter_mut() {
                if shrink_json_value(item, aggressive) {
                    shrunk = true;
                }
            }
        }
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                if k == "_meta" {
                    continue;
                }
                if shrink_json_value(v, aggressive) {
                    shrunk = true;
                }
            }
        }
        Value::String(s) => {
            let min_len = if aggressive { 16 } else { 64 };
            let cur_len = s.chars().count();
            if cur_len > min_len {
                let keep = (cur_len / 2).max(min_len / 2);
                *s = bs_core::compact::truncate_with_ellipsis(s, keep);
                shrunk = true;
            }
        }
        _ => {}
    }
    shrunk
}

pub(crate) fn is_external_untrusted_tool(name: &str) -> bool {
    let norm = normalize_tool_name(name);
    !matches!(
        norm.as_str(),
        "search_tools" | "ui" | "fonts" | "colors" | "apis" | "free" | "help" | "status"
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

    #[allow(deprecated)]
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

    #[allow(deprecated)]
    fn make_server_with_policy(policy: ActionPolicy) -> McpServer {
        let stub = Arc::new(StubServices);
        McpServer::with_policy(
            McpServices {
                fetcher: stub.clone(),
                search: stub.clone(),
                extractor: stub,
                challenge_solver: None,
                cdp_bridge: None,
            },
            McpConfig::default(),
            policy,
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

    #[allow(deprecated)]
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
            assert_eq!(names, vec!["bs_run"], "mode={mode:?} compact={compact}");
            let serialized = serde_json::to_string(&out.payload).expect("serialize");
            assert!(
                !serialized.contains('\x1b'),
                "ANSI escape leaked in mode={mode:?} compact={compact}"
            );
        }
    }

    fn assert_no_disallowed_keywords(node: &Value) {
        match node {
            Value::Object(map) => {
                for forbidden in ["oneOf", "anyOf", "maxItems"] {
                    assert!(
                        !map.contains_key(forbidden),
                        "strict schema must not contain {forbidden}"
                    );
                }
                for v in map.values() {
                    assert_no_disallowed_keywords(v);
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    assert_no_disallowed_keywords(item);
                }
            }
            _ => {}
        }
    }

    #[tokio::test]
    async fn bs_run_tools_list_matches_v050_strict_schema() {
        let server = make_server_with_policy(ActionPolicy::default());
        let resp = server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
            .await
            .expect("tools/list");
        let tools = resp.payload["result"]["tools"].as_array().expect("tools");
        assert_eq!(tools.len(), 1);
        let tool = &tools[0];
        assert_eq!(tool["name"], json!("bs_run"));
        assert_eq!(tool["annotations"]["readOnlyHint"], json!(true));
        assert_eq!(tool["annotations"]["destructiveHint"], json!(false));
        assert_eq!(tool["annotations"]["idempotentHint"], json!(true));
        assert_eq!(tool["annotations"]["openWorldHint"], json!(true));

        let schema = &tool["inputSchema"];
        assert_eq!(schema["additionalProperties"], json!(false));
        let props = schema["properties"].as_object().expect("props");
        let req = schema["required"].as_array().expect("required");
        assert_eq!(req.len(), props.len(), "all properties must be required");
        for k in props.keys() {
            assert!(
                req.iter().any(|r| r.as_str() == Some(k.as_str())),
                "property {k} missing from required"
            );
        }

        let actions = props["action"]["enum"].as_array().expect("action enum");
        assert_eq!(actions.len(), 53);
        assert!(actions.iter().any(|v| v.as_str() == Some("markets")));
        assert!(!actions.iter().any(|v| v.as_str() == Some("bs_config")));

        let batch_items = &props["batch"]["items"];
        assert_eq!(batch_items["additionalProperties"], json!(false));
        let b_props = batch_items["properties"].as_object().expect("batch props");
        let b_req = batch_items["required"].as_array().expect("batch required");
        assert_eq!(b_req.len(), b_props.len());
        let b_actions = b_props["action"]["enum"]
            .as_array()
            .expect("batch action enum");
        assert_eq!(b_actions.len(), 52);
        assert!(!b_actions.iter().any(|v| v.as_str() == Some("batch")));

        assert_no_disallowed_keywords(schema);
    }

    #[tokio::test]
    async fn initialize_and_discover_advertise_resources_and_serve_guides_and_schemas() {
        let server = make_server_with_policy(ActionPolicy::default());
        let init = server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
            .await
            .expect("init");
        assert_eq!(
            init.payload["result"]["capabilities"],
            json!({"tools": {}, "resources": {}})
        );
        let disc = server
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"server/discover"}"#)
            .await
            .expect("discover");
        assert_eq!(
            disc.payload["result"]["capabilities"],
            json!({"tools": {}, "resources": {}})
        );

        let list = server
            .handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"resources/list"}"#)
            .await
            .expect("resources/list");
        let res = list.payload["result"]["resources"]
            .as_array()
            .expect("resources");
        assert_eq!(res.len(), 7);
        for item in res {
            assert!(item["uri"].as_str().unwrap().starts_with("bs://ref/"));
            assert_eq!(item["mimeType"], json!("text/markdown"));
        }

        let tmpl = server
            .handle_line(r#"{"jsonrpc":"2.0","id":4,"method":"resources/templates/list"}"#)
            .await
            .expect("templates");
        let templates = tmpl.payload["result"]["resourceTemplates"]
            .as_array()
            .expect("templates array");
        assert_eq!(templates.len(), 2);

        let read_ref = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":5,"method":"resources/read","params":{"uri":"bs://ref/quickstart"}}"#,
            )
            .await
            .expect("read ref");
        assert_eq!(
            read_ref.payload["result"]["contents"][0]["mimeType"],
            json!("text/markdown")
        );
        assert!(
            read_ref.payload["result"]["contents"][0]["text"]
                .as_str()
                .unwrap()
                .contains("bs_run")
        );

        let read_schema = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":6,"method":"resources/read","params":{"uri":"bs://schema/hunter"}}"#,
            )
            .await
            .expect("read schema");
        assert_eq!(
            read_schema.payload["result"]["contents"][0]["mimeType"],
            json!("application/json")
        );
        let parsed_schema: Value = serde_json::from_str(
            read_schema.payload["result"]["contents"][0]["text"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(parsed_schema["action"], json!("osint"));

        let missing = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":7,"method":"resources/read","params":{"uri":"bs://ref/nope"}}"#,
            )
            .await
            .expect("missing");
        assert_eq!(missing.payload["error"]["code"], json!(-32002));
    }

    #[tokio::test]
    async fn bs_run_help_returns_compact_card_for_action_and_alias() {
        let server = make_server_with_policy(ActionPolicy::default());
        let resp = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"help","query":"hunter"}}}"#,
            )
            .await
            .expect("help");
        assert!(resp.payload["result"].get("isError").is_none());
        let text = resp.payload["result"]["content"][0]["text"]
            .as_str()
            .expect("text");
        assert!(text.contains("action: osint"));
        assert!(text.contains("required:"));
        assert!(text.contains("optional:"));
        assert!(text.contains("conflicts:"));
        assert!(text.contains("1. {"));
        assert!(text.contains("2. {"));
        assert!(
            text.len() < 1_400,
            "help card too large: {} chars",
            text.len()
        );
    }

    #[tokio::test]
    async fn bs_run_bug1_dedup_seen_unwraps_effective_action() {
        let server = make_server_with_policy(ActionPolicy::default());
        let r1 = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"search","query":"rust","params_json":"{\"dedup_seen\":true,}"}}}"#,
            )
            .await
            .expect("r1");
        let t1 = r1.payload["result"]["content"][0]["text"]
            .as_str()
            .expect("t1");
        assert!(t1.contains("alpha.example.com"));
        assert!(t1.contains("beta.example.com"));
        assert_eq!(server.seen_urls().len(), 2);

        let r2 = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"search","query":"rust","params_json":{"dedup_seen":true}}}}"#,
            )
            .await
            .expect("r2");
        assert_eq!(
            r2.payload["result"]["content"][0]["text"].as_str(),
            Some("No new unseen results found")
        );
    }

    #[tokio::test]
    async fn bs_run_policy_filters_enum_and_enforces_precedence() {
        let ro_policy = ActionPolicy::from_spec(Some("read-only"), None, None);
        let ro_server = make_server_with_policy(ro_policy);
        let list = ro_server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
            .await
            .expect("list");
        let enum_vals: Vec<&str> = list.payload["result"]["tools"][0]["inputSchema"]["properties"]
            ["action"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(enum_vals.len(), 50);
        for blocked in ["watch", "analytics", "local"] {
            assert!(
                !enum_vals.contains(&blocked),
                "{blocked} should be excluded"
            );
        }
        let denied = ro_server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"watch","url":"https://example.com"}}}"#,
            )
            .await
            .expect("denied");
        assert_eq!(denied.payload["result"]["isError"], json!(true));
        assert_eq!(
            denied.payload["result"]["structuredContent"]["error"]["code"],
            json!("ACTION_DENIED_BY_POLICY")
        );

        // Precedence: deny_actions > allow_actions > profile.
        let prec_policy = ActionPolicy::from_spec(
            Some("read-only"),
            Some("search,watch,analytics"),
            Some("analytics"),
        );
        assert!(prec_policy.is_allowed("search"));
        assert!(prec_policy.is_allowed("watch"));
        assert!(!prec_policy.is_allowed("analytics"));
        assert!(!prec_policy.is_allowed("docs"));
    }

    #[tokio::test]
    async fn bs_run_validation_and_batch_guards_emit_expected_codes() {
        let server = make_server_with_policy(ActionPolicy::from_spec(None, None, Some("fetch")));
        let unknown = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"serach"}}}"#,
            )
            .await
            .expect("unknown");
        assert_eq!(
            unknown.payload["result"]["structuredContent"]["error"]["code"],
            json!("UNKNOWN_ACTION")
        );
        assert_eq!(
            unknown.payload["result"]["structuredContent"]["error"]["did_you_mean"][0],
            json!("search")
        );

        let neg_limit = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"search","query":"rust","limit":-1}}}"#,
            )
            .await
            .expect("neg limit");
        let err = &neg_limit.payload["result"]["structuredContent"]["error"];
        assert_eq!(err["code"], json!("INVALID_ARGS"));
        assert!(err["expected_schema"].is_object());

        let local_denied = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"local","query":"foo"}}}"#,
            )
            .await
            .expect("local denied");
        assert_eq!(
            local_denied.payload["result"]["structuredContent"]["error"]["code"],
            json!("LOCAL_ROOT_DENIED")
        );

        let batch_denied = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"batch","batch":[{"action":"fetch","url":"https://example.com"}]}}}"#,
            )
            .await
            .expect("batch denied");
        assert_eq!(
            batch_denied.payload["result"]["structuredContent"]["error"]["code"],
            json!("ACTION_DENIED_BY_POLICY")
        );
    }

    #[test]
    fn onboarding_hint_reflects_unified_bs_run_without_stale_lean_wording() {
        let hint = onboarding_hint();
        let text = hint.to_string();
        assert_eq!(hint["first_run"], json!(true));
        assert!(text.contains("bs_run"));
        assert!(text.contains("53 read-only actions"));
        assert!(text.contains("readOnlyHint: true"));
        assert!(!text.contains("Lean"));
        assert!(!text.contains("Customize mode"));
    }

    #[test]
    fn pagination_cursor_footer_preserved_outside_truncation() {
        let body = "alpha beta gamma delta\n".repeat(40);
        let footer = "[Characters 0-40000 of 80000. Use offset=40000 to continue]";
        let full = format!("{body}\n\n{footer}");
        let opts = CompactOptions {
            text_only: false,
            max_chars: Some(120),
            budget_tokens: None,
            keep_urls: true,
        };
        let rendered = format_tool_response_text("fetch", &full, &opts, false);
        assert!(
            rendered.ends_with(footer),
            "pagination footer lost: {rendered}"
        );
    }

    #[allow(deprecated)]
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

    #[allow(deprecated)]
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

    #[allow(deprecated)]
    #[tokio::test]
    async fn research_and_docs_schemas_expose_wave1_optional_params() {
        let defs = crate::tools::tool_definitions(McpMode::Full, false);
        let research = defs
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

        let docs = defs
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

    #[allow(deprecated)]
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

    #[allow(deprecated)]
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

    #[allow(deprecated)]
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

    #[tokio::test]
    async fn missing_jsonrpc_field_returns_invalid_request() {
        let server = make_server_with_policy(ActionPolicy::default());
        let resp = server
            .handle_line(r#"{"id":9001,"method":"ping"}"#)
            .await
            .expect("response");
        assert_eq!(resp.payload["error"]["code"], json!(-32600));
        assert_eq!(resp.payload["id"], json!(9001));

        let bad_ver = server
            .handle_line(r#"{"jsonrpc":"1.0","id":9002,"method":"ping"}"#)
            .await
            .expect("response");
        assert_eq!(bad_ver.payload["error"]["code"], json!(-32600));
        assert_eq!(bad_ver.payload["id"], json!(9002));
    }

    #[tokio::test]
    async fn bs_run_fetch_rejects_userinfo_ssrf_url() {
        let server = make_server_with_policy(ActionPolicy::default());
        for url in [
            "http://user:pass@example.com",
            "https://user:pass@example.com",
        ] {
            let line = json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": "bs_run",
                    "arguments": { "action": "fetch", "url": url }
                }
            })
            .to_string();
            let resp = server.handle_line(&line).await.expect("response");
            assert_eq!(resp.payload["result"]["isError"], json!(true));
            assert_eq!(
                resp.payload["result"]["structuredContent"]["error"]["code"],
                json!("SSRF_BLOCKED")
            );
            let serialized = resp.payload.to_string();
            assert!(
                !serialized.contains("pass"),
                "credential leaked in response"
            );
        }
    }

    #[tokio::test]
    async fn bs_run_rejects_unknown_top_level_and_params_json_keys_with_dym() {
        let server = make_server_with_policy(ActionPolicy::default());
        let top_level = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"search","query":"rust","limt":3}}}"#,
            )
            .await
            .expect("response");
        assert_eq!(top_level.payload["result"]["isError"], json!(true));
        let err1 = &top_level.payload["result"]["structuredContent"]["error"];
        assert_eq!(err1["code"], json!("INVALID_ARGS"));
        assert_eq!(err1["field"], json!("limt"));
        assert!(
            err1["did_you_mean"]
                .as_array()
                .expect("dym")
                .iter()
                .any(|v| v.as_str() == Some("limit"))
        );

        let params_json = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"search","query":"rust","params_json":"{\"limt\":3}"}}}"#,
            )
            .await
            .expect("response");
        assert_eq!(params_json.payload["result"]["isError"], json!(true));
        let err2 = &params_json.payload["result"]["structuredContent"]["error"];
        assert_eq!(err2["code"], json!("INVALID_ARGS"));
        assert_eq!(err2["field"], json!("limt"));
        assert!(
            err2["did_you_mean"]
                .as_array()
                .expect("dym")
                .iter()
                .any(|v| v.as_str() == Some("limit"))
        );
    }

    #[tokio::test]
    async fn bs_run_news_rejects_unknown_source_and_sources_with_dym() {
        let server = make_server_with_policy(ActionPolicy::default());
        let singular = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"news","query":"rust","params_json":"{\"source\":\"hackernewss\"}"}}}"#,
            )
            .await
            .expect("response");
        assert_eq!(singular.payload["result"]["isError"], json!(true));
        let err1 = &singular.payload["result"]["structuredContent"]["error"];
        assert_eq!(err1["code"], json!("INVALID_ARGS"));
        assert_eq!(err1["field"], json!("source"));
        assert!(
            err1["did_you_mean"]
                .as_array()
                .expect("dym")
                .iter()
                .any(|v| v.as_str() == Some("hackernews"))
        );

        let plural = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"news","query":"rust","params_json":"{\"sources\":[\"hackernewss\"]}"}}}"#,
            )
            .await
            .expect("response");
        assert_eq!(plural.payload["result"]["isError"], json!(true));
        let err2 = &plural.payload["result"]["structuredContent"]["error"];
        assert_eq!(err2["code"], json!("INVALID_ARGS"));
        assert_eq!(err2["field"], json!("sources"));
        assert!(
            err2["did_you_mean"]
                .as_array()
                .expect("dym")
                .iter()
                .any(|v| v.as_str() == Some("hackernews"))
        );

        let dyn_match = validate_source_args(
            "news",
            &serde_json::from_value(json!({"sources": ["hn-algolia-q"]})).unwrap(),
            &["hn-algolia-qa".to_string()],
        )
        .expect("must reject typoed BYO ID");
        assert_eq!(dyn_match.0, "sources");
        assert_eq!(dyn_match.1, "hn-algolia-q");
        assert!(dyn_match.2.iter().any(|s| s == "hn-algolia-qa"));
    }

    #[tokio::test]
    async fn unknown_tool_call_returns_error_without_legacy_panic() {
        let server = make_server_with_policy(ActionPolicy::default());
        let resp = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":99,"method":"tools/call","params":{"name":"nonexistent_tool","arguments":{}}}"#,
            )
            .await
            .expect("response");
        assert_eq!(resp.payload["result"]["isError"], json!(true));
    }

    #[tokio::test]
    async fn exec_bs_run_batch_propagates_explicit_policy_and_avoids_double_wrap() {
        let deny_policy = ActionPolicy::from_spec(None, None, Some("search"));
        let server = make_server_with_policy(deny_policy);
        let denied = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"batch","batch":[{"id":"s1","action":"search","query":"rust","url":null,"urls":null,"limit":1,"format":null,"text_only":null,"budget_tokens":null,"max_chars":null,"wrap_untrusted":null,"params_json":null,"depends_on":null,"select":null}]}}}"#,
            )
            .await
            .expect("response");
        assert_eq!(denied.payload["result"]["isError"], json!(true));
        assert_eq!(
            denied.payload["result"]["structuredContent"]["error"]["code"],
            json!("ACTION_DENIED_BY_POLICY")
        );

        let allow_server = make_server_with_policy(ActionPolicy::default());
        let wrapped = allow_server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bs_run","arguments":{"action":"batch","wrap_untrusted":true,"batch":[{"id":"s1","action":"search","query":"rust","url":null,"urls":null,"limit":1,"format":null,"text_only":null,"budget_tokens":null,"max_chars":null,"wrap_untrusted":true,"params_json":null,"depends_on":null,"select":null}]}}}"#,
            )
            .await
            .expect("response");
        let text = wrapped.payload["result"]["content"][0]["text"]
            .as_str()
            .expect("text");
        assert_eq!(
            text.matches("<<<UNTRUSTED_EXTERNAL_DATA source=").count(),
            1,
            "outer + inner wrap_untrusted must not double-wrap: {text}"
        );
        assert_eq!(text.matches("<<<END_UNTRUSTED_EXTERNAL_DATA>>>").count(), 1);
    }

    #[test]
    fn compact_json_object_in_place_recurses_and_empties_arrays() {
        let items: Vec<Value> = (0..12)
            .map(|i| {
                json!({
                    "title": format!("Item {i} with a reasonably long description payload"),
                    "nested": {
                        "tags": ["alpha", "beta", "gamma", "delta"],
                        "body": "x".repeat(180)
                    }
                })
            })
            .collect();
        let raw = serde_json::to_string(&json!({ "results": items })).unwrap();
        let compacted = compact_json_object_in_place(&raw, 300, None);
        let parsed: Value = serde_json::from_str(&compacted).expect("valid JSON");
        assert!(
            compacted.chars().count() <= 300,
            "expected compacted len <= 300, got {} ({compacted})",
            compacted.chars().count()
        );
        assert_eq!(parsed["_meta"]["truncation"]["truncated"], json!(true));
        let first_nested = &parsed["results"][0]["nested"];
        assert!(first_nested["tags"].as_array().unwrap().len() <= 1);
        assert!(first_nested["body"].as_str().unwrap().chars().count() < 180);

        let tight = compact_json_object_in_place(&raw, 120, None);
        let tight_parsed: Value = serde_json::from_str(&tight).expect("valid JSON");
        assert!(
            tight_parsed["results"].as_array().unwrap().is_empty(),
            "expected arrays shrunk to 0 under tight cap: {tight}"
        );
    }
}

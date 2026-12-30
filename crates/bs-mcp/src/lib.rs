#![forbid(unsafe_code)]
#![recursion_limit = "256"]
//! MCP stdio and Streamable HTTP server for Beast Search.
//!
//! Exposes the unified v0.5.0 strict-safe flat `bs_run` tool (53 canonical read-only
//! actions, `markets` = #53), lazy MCP resources (`bs://ref/{slug}`, `bs://schema/{action}`),
//! and server-side action policy filtering (`BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`,
//! `BS_DENY_ACTIONS`). Legacy `--mode` (`lean`, `discover`, `full`, `custom`) shims remain
//! deprecated until migration completes.

pub mod batch;
pub mod cache;
mod coerce;
pub mod discover;
mod domain_exec;
mod domain_ext_exec;
pub mod http;
pub mod protocol;
pub mod stdio;
pub mod tools;
mod tools_exec;

pub use batch::{
    BatchOutcome, BatchRequest, BatchStep, BatchStepResult, BatchStepStatus,
    DEFAULT_BATCH_CONCURRENCY, MAX_BATCH_STEPS, MAX_CONCURRENT_PER_HOST, parse_batch_request,
    project_json_output, run_batch, run_batch_with_roots,
};
pub use cache::{
    KEPT_PAGES, MAX_CACHE_BYTES, MAX_SEEN_URLS, PAGE_CHARACTERS, PAGE_TTL, PageCache, PageCacheKey,
    SessionDedup, WORK_CONCURRENCY, WorkLimiter, compute_snapshot_hash,
    filter_seen_urls_in_search_text, format_page_chunk, is_snapshot_fresh,
};
pub use coerce::normalize_tool_name;
pub use discover::{
    DEFAULT_DISCOVER_LIMIT, MAX_DISCOVER_LIMIT, compact_tool_definitions, compact_tool_schema,
    discover_tool_definitions, run_call_tool, run_search_tools,
};
pub use http::{
    HttpConfig, HttpState, MAX_BODY, SlidingWindowCounter, build_router, is_loopback_host,
    serve_http, validate_http_security,
};
pub use protocol::{
    ActionPolicy, DEFAULT_CACHE_TTL_MS, DEFAULT_PROTOCOL_VERSION, JsonRpcOutcome, McpConfig,
    McpServer, SUPPORTED_PROTOCOL_VERSIONS,
};
pub use stdio::{MAX_IN_FLIGHT_REQUESTS, MAX_STDIO_LINE_BYTES, serve_stdio, serve_stdio_rw};
#[allow(deprecated)]
pub use tools::{
    BS_RUN_ACTIONS, BS_RUN_BATCH_ACTIONS, CdpBridge, DEFAULT_LIMIT, MAX_BATCH_URLS, MAX_LIMIT,
    MAX_SNIPPET, McpMode, McpServices, action_help_card, bs_run_tool_definition,
    bs_run_tool_definition_all, compact_action_schema, execute_tool, execute_tool_with_config,
    execute_tool_with_filter, execute_tool_with_options, format_search_result, is_bs_run_action,
    parse_tools_list, tool_definitions, tool_definitions_filtered, tool_definitions_for_config,
    validate_cdp_url, warn_legacy_mode_once,
};

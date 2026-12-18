#![forbid(unsafe_code)]
//! MCP stdio and Streamable HTTP server for Beast Search.
//!
//! Exposes three modes over JSON-RPC 2.0:
//! - `--mode lean` (default): only `search` and `fetch` (`<= 1,100` chars schema)
//! - `--mode full`: adds `extract`, `fetch_batch`, `map`, `search_batch`, and `batch`, plus optional `--cdp-url` bridge
//! - `--mode custom --tools ...`: exposes only the configured tool allowlist

pub mod batch;
pub mod cache;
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
    run_batch, run_batch_with_roots,
};
pub use cache::{
    KEPT_PAGES, MAX_CACHE_BYTES, PAGE_CHARACTERS, PAGE_TTL, PageCache, PageCacheKey,
    WORK_CONCURRENCY, WorkLimiter, format_page_chunk,
};
pub use http::{
    HttpConfig, HttpState, MAX_BODY, SlidingWindowCounter, build_router, is_loopback_host,
    serve_http, validate_http_security,
};
pub use protocol::{DEFAULT_PROTOCOL_VERSION, JsonRpcOutcome, McpConfig, McpServer};
pub use stdio::{serve_stdio, serve_stdio_rw};
pub use tools::{
    CdpBridge, DEFAULT_LIMIT, MAX_BATCH_URLS, MAX_LIMIT, MAX_SNIPPET, McpMode, McpServices,
    execute_tool, execute_tool_with_config, execute_tool_with_filter, format_search_result,
    parse_tools_list, tool_definitions, tool_definitions_filtered, tool_definitions_for_config,
    validate_cdp_url,
};

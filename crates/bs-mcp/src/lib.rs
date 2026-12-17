#![forbid(unsafe_code)]
//! MCP stdio and Streamable HTTP server for Beast Search.
//!
//! Exposes two modes over JSON-RPC 2.0:
//! - `--mode lean` (default): only `search` and `fetch` (`<= 1,100` chars schema)
//! - `--mode full`: adds `extract` and `fetch_batch`, plus optional `--cdp-url` bridge

pub mod cache;
pub mod http;
pub mod protocol;
pub mod stdio;
pub mod tools;
mod tools_exec;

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
    execute_tool, format_search_result, tool_definitions, validate_cdp_url,
};

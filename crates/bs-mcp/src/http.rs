#![forbid(unsafe_code)]
//! Streamable HTTP MCP transport (`POST /mcp`) with Origin, DNS-rebinding,
//! Bearer token authentication, 1 MiB body cap, and sliding-window rate limiting.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, State};
use axum::http::header::{ALLOW, AUTHORIZATION, CONTENT_TYPE, HOST, ORIGIN, WWW_AUTHENTICATE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use bs_core::error::{BeastError, Result};
use tokio::net::TcpListener;
use url::Url;

use crate::protocol::McpServer;

/// Maximum POST `/mcp` request body size (`1 MiB`).
pub const MAX_BODY: usize = 1 << 20;

/// Configuration for the Streamable HTTP MCP transport.
#[derive(Debug, Clone)]
pub struct HttpConfig {
    /// Bind address (e.g. `"127.0.0.1"` or `"0.0.0.0"`).
    pub host: String,
    /// TCP port to listen on (use `0` for ephemeral test port).
    pub port: u16,
    /// Optional shared Bearer token (`--auth-token` or `BEAST_MCP_AUTH_TOKEN`).
    pub auth_token: Option<String>,
    /// Optional allowed `Host` values for DNS-rebinding protection.
    pub allowed_hosts: Vec<String>,
    /// Explicit opt-out permitting unauthenticated non-loopback binding.
    pub no_auth: bool,
    /// Maximum requests per sliding window per client IP (`0` disables).
    pub rate_limit_max: u32,
    /// Sliding window duration in seconds.
    pub rate_limit_window_secs: u64,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 8080,
            auth_token: None,
            allowed_hosts: Vec::new(),
            no_auth: false,
            rate_limit_max: 120,
            rate_limit_window_secs: 60,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ClientWindow {
    prev_count: u32,
    curr_count: u32,
    window_start_sec: u64,
}

/// Memory-bounded sliding-window counter rate limiter (16 bytes per client IP).
#[derive(Debug)]
pub struct SlidingWindowCounter {
    started: Instant,
    window_secs: u64,
    max_requests: u32,
    clients: Mutex<HashMap<IpAddr, ClientWindow>>,
}

impl SlidingWindowCounter {
    /// Creates a limiter permitting `max_requests` per `window_secs`.
    #[must_use]
    pub fn new(max_requests: u32, window_secs: u64) -> Self {
        Self {
            started: Instant::now(),
            window_secs: window_secs.max(1),
            max_requests,
            clients: Mutex::new(HashMap::new()),
        }
    }

    /// Checks and records one request for `ip`, returning `false` when rate-limited.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr};
    /// use bs_mcp::http::SlidingWindowCounter;
    ///
    /// let limiter = SlidingWindowCounter::new(2, 60);
    /// let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
    /// assert!(limiter.check_and_increment(ip));
    /// assert!(limiter.check_and_increment(ip));
    /// assert!(!limiter.check_and_increment(ip));
    /// ```
    pub fn check_and_increment(&self, ip: IpAddr) -> bool {
        if self.max_requests == 0 {
            return true;
        }
        let now_sec = self.started.elapsed().as_secs();
        let mut guard = self.clients.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() > 4096 && !guard.contains_key(&ip) {
            guard.retain(|_, w| now_sec.saturating_sub(w.window_start_sec) < self.window_secs * 2);
            if guard.len() > 4096 {
                guard.clear();
            }
        }

        let entry = guard.entry(ip).or_insert(ClientWindow {
            prev_count: 0,
            curr_count: 0,
            window_start_sec: now_sec,
        });

        let elapsed = now_sec.saturating_sub(entry.window_start_sec);
        if elapsed >= self.window_secs * 2 {
            entry.prev_count = 0;
            entry.curr_count = 0;
            entry.window_start_sec = now_sec;
        } else if elapsed >= self.window_secs {
            entry.prev_count = entry.curr_count;
            entry.curr_count = 0;
            entry.window_start_sec = now_sec;
        }

        let sub_elapsed = now_sec.saturating_sub(entry.window_start_sec) as f64;
        let weight = (1.0 - (sub_elapsed / self.window_secs as f64)).clamp(0.0, 1.0);
        let estimated = (entry.prev_count as f64) * weight + (entry.curr_count as f64);
        if estimated >= self.max_requests as f64 {
            return false;
        }
        entry.curr_count = entry.curr_count.saturating_add(1);
        true
    }
}

/// Shared state for the Axum HTTP router.
#[derive(Clone)]
pub struct HttpState {
    server: McpServer,
    auth_token: Option<String>,
    allowed_hosts: Vec<String>,
    limiter: Arc<SlidingWindowCounter>,
}

impl HttpState {
    /// Builds HTTP handler state from an [`McpServer`] and [`HttpConfig`].
    #[must_use]
    pub fn new(server: McpServer, config: &HttpConfig) -> Self {
        let allowed_hosts = if config.allowed_hosts.is_empty() && is_loopback_host(&config.host) {
            vec![
                "localhost".to_string(),
                "127.0.0.1".to_string(),
                "::1".to_string(),
            ]
        } else {
            config.allowed_hosts.clone()
        };
        Self {
            server,
            auth_token: config.auth_token.clone().filter(|t| !t.is_empty()),
            allowed_hosts,
            limiter: Arc::new(SlidingWindowCounter::new(
                config.rate_limit_max,
                config.rate_limit_window_secs,
            )),
        }
    }
}

/// Validates HTTP startup security invariants before binding a socket.
///
/// Refuses non-loopback bindings without authentication unless `config.no_auth` is `true`.
pub fn validate_http_security(config: &HttpConfig) -> Result<()> {
    let has_token = config
        .auth_token
        .as_deref()
        .is_some_and(|t| !t.trim().is_empty());
    if !has_token && !config.no_auth && !is_loopback_host(&config.host) {
        return Err(BeastError::Config(format!(
            "Refusing to serve MCP HTTP on non-loopback host '{}:{}' without authentication. \
             Pass --auth-token (or set BEAST_MCP_AUTH_TOKEN) or pass --no-auth.",
            config.host, config.port
        )));
    }
    Ok(())
}

/// Returns `true` when `host` resolves syntactically to a loopback interface.
#[must_use]
pub fn is_loopback_host(host: &str) -> bool {
    let trimmed = host.trim().trim_start_matches('[').trim_end_matches(']');
    if trimmed.eq_ignore_ascii_case("localhost") {
        return true;
    }
    trimmed.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Builds the Axum [`Router`] for Streamable HTTP MCP (`/mcp`).
pub fn build_router(state: HttpState) -> Router {
    Router::new()
        .route(
            "/mcp",
            post(handle_post)
                .get(handle_method_not_allowed)
                .delete(handle_method_not_allowed),
        )
        .layer(DefaultBodyLimit::max(MAX_BODY + 1))
        .with_state(state)
}

/// Serves Streamable HTTP MCP until the listener terminates or fails.
pub async fn serve_http(server: McpServer, config: HttpConfig) -> Result<()> {
    validate_http_security(&config)?;
    let addr = format!("{}:{}", config.host, config.port);
    let listener = TcpListener::bind(&addr)
        .await
        .map_err(|e| BeastError::Config(format!("failed to bind {addr}: {e}")))?;
    let local_addr = listener.local_addr()?;
    eprintln!("bs-mcp: listening on http://{local_addr}/mcp");
    let app = build_router(HttpState::new(server, &config));
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .map_err(BeastError::Io)
}

async fn handle_post(
    State(state): State<HttpState>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let addr = connect_info.map(|Extension(ci)| ci.0);
    if let Some(rejection) = check_request_security(&state, &headers, addr) {
        return rejection;
    }

    if body.is_empty() || body.len() > MAX_BODY {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let Ok(text) = std::str::from_utf8(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    match state.server.handle_line(text).await {
        None => StatusCode::ACCEPTED.into_response(),
        Some(outcome) => {
            let status = if outcome.is_null_id {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::OK
            };
            let encoded = serde_json::to_vec(&outcome.payload).unwrap_or_else(|_| b"{}".to_vec());
            (status, [(CONTENT_TYPE, "application/json")], encoded).into_response()
        }
    }
}

async fn handle_method_not_allowed(
    State(state): State<HttpState>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
) -> Response {
    let addr = connect_info.map(|Extension(ci)| ci.0);
    if let Some(rejection) = check_request_security(&state, &headers, addr) {
        return rejection;
    }
    (StatusCode::METHOD_NOT_ALLOWED, [(ALLOW, "POST")]).into_response()
}

fn check_request_security(
    state: &HttpState,
    headers: &HeaderMap,
    connect_info: Option<SocketAddr>,
) -> Option<Response> {
    if !state.allowed_hosts.is_empty() {
        let host_hdr = headers.get(HOST).and_then(|v| v.to_str().ok());
        if !host_hdr.is_some_and(|h| host_matches_allowed(h, &state.allowed_hosts)) {
            return Some(StatusCode::FORBIDDEN.into_response());
        }
    }

    if let Some(origin_val) = headers.get(ORIGIN) {
        let Ok(origin_str) = origin_val.to_str() else {
            return Some(StatusCode::FORBIDDEN.into_response());
        };
        if !origin_allowed(origin_str, &state.allowed_hosts) {
            return Some(StatusCode::FORBIDDEN.into_response());
        }
    }

    if let Some(expected) = &state.auth_token {
        let supplied = headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(extract_bearer);
        if !supplied.is_some_and(|tok| constant_time_eq(tok.as_bytes(), expected.as_bytes())) {
            return Some(
                (
                    StatusCode::UNAUTHORIZED,
                    [(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"))],
                )
                    .into_response(),
            );
        }
    }

    let client_ip = connect_info
        .map(|ci| ci.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    if !state.limiter.check_and_increment(client_ip) {
        return Some(StatusCode::TOO_MANY_REQUESTS.into_response());
    }

    None
}

fn origin_allowed(origin: &str, allowed_hosts: &[String]) -> bool {
    let Ok(url) = Url::parse(origin) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let clean_host = host.trim_start_matches('[').trim_end_matches(']');
    if allowed_hosts.is_empty() {
        return is_local_origin_host(clean_host);
    }
    let host_port = match url.port() {
        Some(p) => format!("{host}:{p}"),
        None => host.to_string(),
    };
    host_matches_allowed(&host_port, allowed_hosts) || host_matches_allowed(host, allowed_hosts)
}

fn is_local_origin_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

fn host_matches_allowed(header_val: &str, allowed: &[String]) -> bool {
    let candidate = header_val.trim();
    let candidate_host = strip_port(candidate);
    allowed.iter().any(|pattern| {
        let pat = pattern.trim();
        if pat.is_empty() {
            return false;
        }
        if has_port(pat) {
            candidate.eq_ignore_ascii_case(pat)
        } else {
            candidate_host.eq_ignore_ascii_case(strip_port(pat))
        }
    })
}

fn has_port(host_or_authority: &str) -> bool {
    if let Some(rest) = host_or_authority.strip_prefix('[') {
        rest.contains("]:")
    } else {
        host_or_authority.contains(':')
    }
}

fn strip_port(host_or_authority: &str) -> &str {
    if let Some(rest) = host_or_authority.strip_prefix('[')
        && let Some(end) = rest.find(']')
    {
        return &rest[..end];
    }
    host_or_authority
        .split_once(':')
        .map_or(host_or_authority, |(h, _)| h)
}

fn extract_bearer(auth_header: &str) -> Option<&str> {
    let (scheme, token) = auth_header.trim().split_once(' ')?;
    if scheme.eq_ignore_ascii_case("bearer") {
        Some(token.trim())
    } else {
        None
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().min(b.len()) {
        diff |= usize::from(a[i] ^ b[i]);
    }
    diff == 0
}

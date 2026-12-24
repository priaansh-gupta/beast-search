#![forbid(unsafe_code)]
//! Newline-delimited JSON-RPC 2.0 `stdio` MCP transport with early-EOF draining.

use std::io;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, BufWriter};
use tokio::sync::Mutex;
use tokio::task::JoinSet;

use crate::protocol::McpServer;

/// Serves MCP over `stdin`/`stdout` until `stdin` reaches EOF and all in-flight calls drain.
///
/// Logs are never written to `stdout`; only newline-delimited JSON-RPC 2.0 responses are
/// emitted on `stdout`.
pub async fn serve_stdio(server: McpServer) -> io::Result<()> {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();
    serve_stdio_rw(server, stdin, stdout).await
}

/// Serves MCP over arbitrary async `reader` and `writer` streams.
///
/// When `reader` reaches EOF, all previously spawned in-flight requests finish and flush
/// cleanly before returning.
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
/// use bs_mcp::stdio::serve_stdio_rw;
/// use bs_mcp::{McpConfig, McpServer, McpServices};
///
/// struct Stub;
/// #[async_trait]
/// impl Fetcher for Stub {
///     async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
///         unreachable!("{}", req.url)
///     }
/// }
/// #[async_trait]
/// impl SearchProvider for Stub {
///     fn name(&self) -> &'static str { "stub" }
///     async fn search(&self, _q: &str, _l: usize) -> Result<SearchResult> {
///         Ok(SearchResult::default())
///     }
/// }
/// impl Extractor for Stub {
///     fn extract_into(&self, _: &[u8], opts: &ExtractOptions, _: &mut String) -> Result<ExtractedPage> {
///         Ok(ExtractedPage { url: opts.base_url.clone(), title: String::new(), text: String::new(), link_count: 0 })
///     }
/// }
///
/// let stub = Arc::new(Stub);
/// let server = McpServer::new(
///     McpServices { fetcher: stub.clone(), search: stub.clone(), extractor: stub, challenge_solver: None, cdp_bridge: None },
///     McpConfig::default(),
/// );
/// let input = b"{\"jsonrpc\":\"2.0\",\"id\":0,\"method\":\"ping\"}\n";
/// let (mut read_end, write_end) = tokio::io::duplex(4096);
/// serve_stdio_rw(server, &input[..], write_end).await.unwrap();
/// let mut buf = String::new();
/// tokio::io::AsyncReadExt::read_to_string(&mut read_end, &mut buf).await.unwrap();
/// assert!(buf.contains("\"result\":{}"));
/// # });
/// ```
/// Maximum single JSON-RPC line accepted over `stdio` (`1 MiB`).
pub const MAX_STDIO_LINE_BYTES: usize = 1 << 20;

/// Maximum concurrent in-flight JSON-RPC tasks spawned by `serve_stdio_rw`.
pub const MAX_IN_FLIGHT_REQUESTS: usize = 64;

enum ReadLineOutcome {
    Line(String),
    TooLong,
    InvalidUtf8,
    Eof,
}

async fn read_bounded_line<R: AsyncRead + Unpin>(
    reader: &mut BufReader<R>,
    max_bytes: usize,
) -> io::Result<ReadLineOutcome> {
    let mut buf = Vec::new();
    let mut overflow = false;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            if buf.is_empty() && !overflow {
                return Ok(ReadLineOutcome::Eof);
            }
            break;
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            if !overflow {
                let remaining = max_bytes.saturating_sub(buf.len());
                if pos > remaining {
                    overflow = true;
                    buf.clear();
                } else {
                    buf.extend_from_slice(&available[..pos]);
                }
            }
            reader.consume(pos + 1);
            break;
        }
        let len = available.len();
        if !overflow {
            let remaining = max_bytes.saturating_sub(buf.len());
            if len > remaining {
                overflow = true;
                buf.clear();
            } else {
                buf.extend_from_slice(available);
            }
        }
        reader.consume(len);
    }
    if overflow {
        return Ok(ReadLineOutcome::TooLong);
    }
    if buf.last() == Some(&b'\r') {
        buf.pop();
    }
    match String::from_utf8(buf) {
        Ok(line) => Ok(ReadLineOutcome::Line(line)),
        Err(_) => Ok(ReadLineOutcome::InvalidUtf8),
    }
}

async fn write_json_line<W: AsyncWrite + Unpin>(writer: &Arc<Mutex<BufWriter<W>>>, payload: &str) {
    let mut guard = writer.lock().await;
    let max_payload_bytes = MAX_STDIO_LINE_BYTES.saturating_sub(1);
    if payload.len() > max_payload_bytes {
        let fallback = serde_json::json!({
            "jsonrpc": "2.0",
            "id": null,
            "error": {
                "code": -32603,
                "message": format!(
                    "Response payload exceeded stdio frame limit ({} bytes > {} bytes); truncated. Retry with smaller max_chars/budget_tokens.",
                    payload.len(),
                    max_payload_bytes
                )
            }
        });
        let encoded = fallback.to_string();
        let _ = guard.write_all(encoded.as_bytes()).await;
    } else {
        let _ = guard.write_all(payload.as_bytes()).await;
    }
    let _ = guard.write_all(b"\n").await;
    let _ = guard.flush().await;
}

pub async fn serve_stdio_rw<R, W>(server: McpServer, reader: R, writer: W) -> io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let mut reader = BufReader::new(reader);
    let writer = Arc::new(Mutex::new(BufWriter::new(writer)));
    let mut tasks = JoinSet::new();

    loop {
        let line = match read_bounded_line(&mut reader, MAX_STDIO_LINE_BYTES).await? {
            ReadLineOutcome::Eof => break,
            ReadLineOutcome::TooLong => {
                write_json_line(
                    &writer,
                    r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Request payload too large"}}"#,
                )
                .await;
                continue;
            }
            ReadLineOutcome::InvalidUtf8 => {
                write_json_line(
                    &writer,
                    r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#,
                )
                .await;
                continue;
            }
            ReadLineOutcome::Line(line) => line,
        };
        if line.trim().is_empty() {
            continue;
        }
        // Apply backpressure if a client bursts more than MAX_IN_FLIGHT_REQUESTS lines.
        if tasks.len() >= MAX_IN_FLIGHT_REQUESTS
            && let Some(res) = tasks.join_next().await
            && let Err(err) = res
        {
            eprintln!("bs-mcp stdio task error: {err}");
        }
        let srv = server.clone();
        let out = Arc::clone(&writer);
        tasks.spawn(async move {
            if let Some(outcome) = srv.handle_line(&line).await
                && let Ok(encoded) = serde_json::to_string(&outcome.payload)
            {
                write_json_line(&out, &encoded).await;
            }
        });
    }

    while let Some(res) = tasks.join_next().await {
        if let Err(err) = res {
            eprintln!("bs-mcp stdio task error: {err}");
        }
    }

    let mut guard = writer.lock().await;
    guard.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn write_json_line_guards_outbound_overflow() {
        let out = Arc::new(Mutex::new(BufWriter::new(Vec::<u8>::new())));
        let oversized = "x".repeat(MAX_STDIO_LINE_BYTES + 128);
        write_json_line(&out, &oversized).await;

        let bytes = out.lock().await.get_ref().clone();
        assert!(bytes.len() <= MAX_STDIO_LINE_BYTES);
        assert!(bytes.ends_with(b"\n"));
        let line = std::str::from_utf8(&bytes[..bytes.len() - 1]).expect("utf8");
        let parsed: serde_json::Value = serde_json::from_str(line).expect("valid json");
        assert_eq!(parsed["error"]["code"], serde_json::json!(-32603));
        assert!(
            parsed["error"]["message"]
                .as_str()
                .expect("msg")
                .contains("exceeded stdio frame limit")
        );
    }

    #[tokio::test]
    async fn write_json_line_passes_through_within_limit() {
        let out = Arc::new(Mutex::new(BufWriter::new(Vec::<u8>::new())));
        let payload = r#"{"jsonrpc":"2.0","id":1,"result":{}}"#;
        write_json_line(&out, payload).await;

        let bytes = out.lock().await.get_ref().clone();
        assert_eq!(bytes, format!("{payload}\n").into_bytes());
    }
}

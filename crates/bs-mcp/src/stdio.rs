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
pub async fn serve_stdio_rw<R, W>(server: McpServer, reader: R, writer: W) -> io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let mut lines = BufReader::new(reader).lines();
    let writer = Arc::new(Mutex::new(BufWriter::new(writer)));
    let mut tasks = JoinSet::new();

    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let srv = server.clone();
        let out = Arc::clone(&writer);
        tasks.spawn(async move {
            if let Some(outcome) = srv.handle_line(&line).await {
                if let Ok(mut encoded) = serde_json::to_string(&outcome.payload) {
                    encoded.push('\n');
                    let mut guard = out.lock().await;
                    let _ = guard.write_all(encoded.as_bytes()).await;
                    let _ = guard.flush().await;
                }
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

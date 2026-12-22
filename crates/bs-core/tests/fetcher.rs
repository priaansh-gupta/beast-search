#![forbid(unsafe_code)]
//! Offline integration tests for `BeastFetcher`: pinned DNS, charset, redirects,
//! streaming byte cutoff, and media-type validation.

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
};

use async_trait::async_trait;
use bs_core::{
    BeastError, BeastFetcher, DnsLookup, ExtractOptions, ExtractedPage, Extractor, FetchRequest,
    Fetcher, HttpMethod, PinnedResolver,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

struct TestDns {
    port: u16,
}

#[async_trait]
impl DnsLookup for TestDns {
    async fn lookup(&self, host: &str, port: u16) -> bs_core::Result<Vec<SocketAddr>> {
        if host == "site.test" {
            Ok(vec![SocketAddr::new(
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                if port == 0 { self.port } else { port },
            )])
        } else {
            Err(BeastError::DnsResolutionFailed {
                host: host.to_string(),
                reason: "unknown test host".to_string(),
            })
        }
    }
}

struct StubExtractor;

impl Extractor for StubExtractor {
    fn extract_into(
        &self,
        body: &[u8],
        options: &ExtractOptions,
        scratch: &mut String,
    ) -> bs_core::Result<ExtractedPage> {
        let html = bs_core::http_util::decode_text(body, options.charset.as_deref());
        let title = extract_between(&html, "<title>", "</title>").unwrap_or_default();
        let text = extract_between(&html, "<p>", "</p>").unwrap_or_default();
        scratch.clear();
        scratch.push_str(&text);
        Ok(ExtractedPage {
            url: options.base_url.clone(),
            title,
            text,
            link_count: bs_core::fallback::count_valid_links(body),
        })
    }
}

fn extract_between(haystack: &str, start: &str, end: &str) -> Option<String> {
    let s = haystack.find(start)? + start.len();
    let e = haystack[s..].find(end)? + s;
    Some(haystack[s..e].to_string())
}

async fn spawn_http_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let Ok(n) = stream.read(&mut buf).await else {
                    return;
                };
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let mut parts = first.split_whitespace();
                let method = parts.next().unwrap_or("GET");
                let path = parts.next().unwrap_or("/");

                match path {
                    "/page" => {
                        write_resp(
                            &mut stream,
                            200,
                            "text/html",
                            &[],
                            b"<title>Arrived</title><p>Arrived</p>",
                        )
                        .await;
                    }
                    "/latin1" => {
                        write_resp(
                            &mut stream,
                            200,
                            "text/html; charset=iso-8859-1",
                            &[],
                            b"<title>Caf\xe9</title><p>Caf\xe9</p>",
                        )
                        .await;
                    }
                    "/hop" => {
                        write_resp(&mut stream, 302, "text/html", &[("Location", "/page")], b"")
                            .await;
                    }
                    "/post-hop" if method == "POST" => {
                        write_resp(
                            &mut stream,
                            302,
                            "text/html",
                            &[("Location", "/expect-get")],
                            b"",
                        )
                        .await;
                    }
                    "/expect-get" => {
                        let body = if method == "GET" {
                            b"<p>Converted</p>".as_slice()
                        } else {
                            b"<p>StillPost</p>".as_slice()
                        };
                        write_resp(&mut stream, 200, "text/html", &[], body).await;
                    }
                    "/loop" => {
                        write_resp(&mut stream, 302, "text/html", &[("Location", "/loop")], b"")
                            .await;
                    }
                    "/away" => {
                        let loc = format!("http://127.0.0.2:{port}/page");
                        write_resp(&mut stream, 302, "text/html", &[("Location", &loc)], b"").await;
                    }
                    "/big" => {
                        let payload = vec![b'a'; 64 * 1024];
                        write_resp(&mut stream, 200, "text/plain", &[], &payload).await;
                    }
                    "/png" => {
                        write_resp(&mut stream, 200, "image/png", &[], b"\x89PNG").await;
                    }
                    "/bin" => {
                        write_resp(
                            &mut stream,
                            200,
                            "application/octet-stream",
                            &[],
                            b"PK\x03\x04binary",
                        )
                        .await;
                    }
                    "/md-ok" => {
                        let accept_ok = req
                            .lines()
                            .any(|l| l.to_ascii_lowercase().starts_with("accept: text/markdown"));
                        let body = if accept_ok {
                            b"# Hello\n<!-- secret -->\n<script>alert(1)</script>\n[x](javascript:evil())".as_slice()
                        } else {
                            b"missing accept".as_slice()
                        };
                        write_resp(&mut stream, 200, "text/markdown", &[], body).await;
                    }
                    "/md-spoof-html" => {
                        write_resp(
                            &mut stream,
                            200,
                            "text/markdown",
                            &[],
                            b"<!DOCTYPE html><html><title>Real</title><p>HTML</p></html>",
                        )
                        .await;
                    }
                    "/md-bot" => {
                        write_resp(
                            &mut stream,
                            200,
                            "text/markdown",
                            &[],
                            b"<title>Just a moment...</title>",
                        )
                        .await;
                    }
                    _ => {
                        write_resp(&mut stream, 404, "text/html", &[], b"<p>Not Found</p>").await;
                    }
                }
            });
        }
    });

    port
}

async fn write_resp(
    stream: &mut tokio::net::TcpStream,
    status: u16,
    content_type: &str,
    extra: &[(&str, &str)],
    body: &[u8],
) {
    let mut head = format!(
        "HTTP/1.1 {status} OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (k, v) in extra {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(body).await;
}

#[tokio::test]
async fn pinned_domain_charset_redirects_and_cutoff() {
    let port = spawn_http_server().await;
    let resolver = Arc::new(PinnedResolver::with_policy(
        Arc::new(TestDns { port }),
        Arc::new(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST)),
    ));
    let fetcher = BeastFetcher::builder()
        .resolver(resolver)
        .extractor(Arc::new(StubExtractor))
        .build()
        .expect("fetcher builds");
    let base = format!("http://site.test:{port}");

    let resp = fetcher
        .fetch(FetchRequest::get(format!("{base}/latin1")))
        .await
        .unwrap();
    assert_eq!(resp.charset.as_deref(), Some("windows-1252"));
    assert_eq!(resp.title.as_deref(), Some("Café"));
    assert_eq!(resp.text.as_deref(), Some("Café"));

    let hop = fetcher
        .fetch(FetchRequest::get(format!("{base}/hop")))
        .await
        .unwrap();
    assert_eq!(hop.url, format!("{base}/page"));
    assert_eq!(hop.text.as_deref(), Some("Arrived"));

    let mut post = FetchRequest::get(format!("{base}/post-hop"));
    post.method = HttpMethod::Post;
    post.body = Some(b"a=1".to_vec());
    assert_eq!(
        fetcher.fetch(post).await.unwrap().text.as_deref(),
        Some("Converted")
    );

    assert!(matches!(
        fetcher
            .fetch(FetchRequest::get(format!("{base}/loop")))
            .await
            .unwrap_err(),
        BeastError::TooManyRedirects
    ));

    let away_err = fetcher
        .fetch(FetchRequest::get(format!("{base}/away")))
        .await
        .unwrap_err();
    assert!(matches!(away_err, BeastError::NonPublicAddress(ref s) if s == "127.0.0.2"));

    let mut big = FetchRequest::get(format!("{base}/big"));
    big.max_bytes = 1024;
    assert_eq!(fetcher.fetch(big).await.unwrap().body.len(), 1024);

    let png_err = fetcher
        .fetch(FetchRequest::get(format!("{base}/png")))
        .await
        .unwrap_err();
    assert!(matches!(png_err, BeastError::UnsupportedMediaType(ref m) if m == "image/png"));

    let mut md_req = FetchRequest::get(format!("{base}/md-ok"));
    md_req.negotiate_markdown = true;
    let md_resp = fetcher.fetch(md_req).await.unwrap();
    let md_text = md_resp.text.as_deref().unwrap();
    assert!(md_text.contains("# Hello"));
    assert!(md_text.contains("[x](#)"));
    assert!(!md_text.contains("secret"));
    assert!(!md_text.contains("alert"));
    assert!(!md_text.contains("javascript:"));

    let mut spoof_req = FetchRequest::get(format!("{base}/md-spoof-html"));
    spoof_req.negotiate_markdown = true;
    let spoof_resp = fetcher.fetch(spoof_req).await.unwrap();
    assert_eq!(spoof_resp.title.as_deref(), Some("Real"));
    assert_eq!(spoof_resp.text.as_deref(), Some("HTML"));

    let mut bot_req = FetchRequest::get(format!("{base}/md-bot"));
    bot_req.negotiate_markdown = true;
    bot_req.solve_challenges = false;
    let bot_err = fetcher.fetch(bot_req).await.unwrap_err();
    assert!(matches!(bot_err, BeastError::Blocked { .. }));

    let bin_err = fetcher
        .fetch(FetchRequest::get(format!("{base}/bin")))
        .await
        .unwrap_err();
    assert!(
        matches!(bin_err, BeastError::UnsupportedMediaType(ref m) if m == "application/octet-stream")
    );

    let mut bin_ok = FetchRequest::get(format!("{base}/bin"));
    bin_ok.allow_binary = true;
    let bin_resp = fetcher.fetch(bin_ok).await.unwrap();
    assert_eq!(bin_resp.body.as_ref(), b"PK\x03\x04binary");
    assert!(bin_resp.text.is_none());
}

#[tokio::test]
async fn gzip_bomb_is_bounded_to_max_bytes() {
    use bs_core::http_util::read_reader_capped;
    use std::io::Write as _;

    // Build a 10 MiB payload of zeros compressed with gzip (~10 KiB on the wire).
    let raw = vec![0u8; 10 * 1024 * 1024];
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(&raw).expect("compress zeros");
    let gz_bytes = encoder.finish().expect("finish gzip");
    assert!(
        gz_bytes.len() < 64 * 1024,
        "expected tiny gzip bomb payload"
    );

    // Explicit bounded decoder rejects bombs strictly exceeding max_bytes.
    let decoder = flate2::read::GzDecoder::new(std::io::Cursor::new(&gz_bytes));
    let err = read_reader_capped(decoder, 1024).expect_err("gzip bomb must be rejected");
    assert!(matches!(err, BeastError::Transport(_)));

    // Verify end-to-end BeastFetcher with wreq auto-decompression stays capped at max_bytes.
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let port = addr.port();
    let payload = gz_bytes;
    let server = tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut req_buf = [0u8; 2048];
            let _ = sock.read(&mut req_buf).await;
            write_resp(
                &mut sock,
                200,
                "text/plain",
                &[("Content-Encoding", "gzip")],
                &payload,
            )
            .await;
        }
    });

    let resolver = Arc::new(PinnedResolver::with_policy(
        Arc::new(TestDns { port }),
        Arc::new(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST)),
    ));
    let fetcher = BeastFetcher::builder()
        .resolver(resolver)
        .coalescing(false)
        .build()
        .expect("build fetcher");
    let mut req = FetchRequest::get(format!("http://site.test:{port}/bomb"));
    req.max_bytes = 4096;
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    let resp = fetcher.fetch(req).await.expect("fetch completes capped");
    assert_eq!(resp.body.len(), 4096);
    let _ = server.await;
}

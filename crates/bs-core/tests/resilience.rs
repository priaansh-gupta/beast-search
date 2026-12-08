#![forbid(unsafe_code)]
//! Offline integration tests for timeouts, link-preview fallbacks, challenge replay,
//! singleflight coalescing, and per-host rate limiting.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use bs_core::{
    BeastError, BeastFetcher, ChallengeOutcome, ChallengeRequest, ChallengeSolver, DnsLookup,
    ExtractOptions, ExtractedPage, Extractor, FetchRequest, Fetcher, HostRateLimiter, HttpMethod,
    ImpersonateProfile, PinnedResolver,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

struct NoopDns;

#[async_trait]
impl DnsLookup for NoopDns {
    async fn lookup(&self, host: &str, _port: u16) -> bs_core::Result<Vec<SocketAddr>> {
        Err(BeastError::DnsResolutionFailed {
            host: host.to_string(),
            reason: "offline test".to_string(),
        })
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
        let text = extract_between(&html, "<p>", "</p>").unwrap_or_default();
        scratch.clear();
        scratch.push_str(&text);
        Ok(ExtractedPage {
            url: options.base_url.clone(),
            title: String::new(),
            text,
            link_count: bs_core::fallback::count_valid_links(body),
        })
    }
}

struct StubSolver;

#[async_trait]
impl ChallengeSolver for StubSolver {
    async fn solve(&self, request: ChallengeRequest) -> bs_core::Result<Option<ChallengeOutcome>> {
        if request.html.contains("BOT_CHALLENGE") {
            return Ok(Some(ChallengeOutcome {
                method: HttpMethod::Get,
                url: "/checked?solution=abab".to_string(),
                body: None,
                content_type: None,
                cookie: Some("passed=1".to_string()),
            }));
        }
        if request.html.contains("CROSS_ORIGIN") {
            return Ok(Some(ChallengeOutcome {
                method: HttpMethod::Get,
                url: "https://evil.example/steal".to_string(),
                body: None,
                content_type: None,
                cookie: None,
            }));
        }
        Ok(None)
    }
}

fn extract_between(haystack: &str, start: &str, end: &str) -> Option<String> {
    let s = haystack.find(start)? + start.len();
    let e = haystack[s..].find(end)? + s;
    Some(haystack[s..e].to_string())
}

async fn spawn_resilience_server() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_clone = Arc::clone(&hits);

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let hits = Arc::clone(&hits_clone);
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let Ok(n) = stream.read(&mut buf).await else {
                    return;
                };
                let req = String::from_utf8_lossy(&buf[..n]);
                let mut lines = req.lines();
                let first = lines.next().unwrap_or("");
                let target = first.split_whitespace().nth(1).unwrap_or("/");
                let (path, query) = target.split_once('?').unwrap_or((target, ""));

                let mut headers = HashMap::new();
                for line in lines {
                    if line.is_empty() {
                        break;
                    }
                    if let Some((k, v)) = line.split_once(':') {
                        headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                    }
                }
                let ua = headers.get("user-agent").map(String::as_str).unwrap_or("");
                let cookie = headers.get("cookie").map(String::as_str).unwrap_or("");

                match path {
                    "/page" => write_ok(&mut stream, 200, b"<p>Arrived</p>").await,
                    "/drip" => {
                        let hdr = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
                        let _ = stream.write_all(hdr.as_bytes()).await;
                        for _ in 0..40 {
                            if stream.write_all(b"b\r\n<p>Drop</p>\r\n").await.is_err() {
                                break;
                            }
                            tokio::time::sleep(Duration::from_millis(50)).await;
                        }
                    }
                    "/previews" => {
                        if ua.starts_with("Slackbot") {
                            write_ok(&mut stream, 200, b"<p>Welcome</p>").await;
                        } else {
                            write_ok(&mut stream, 403, b"<p>Denied</p>").await;
                        }
                    }
                    "/anubis" => {
                        let body = if ua.starts_with("Slackbot") {
                            b"<p>Welcome</p>".as_slice()
                        } else {
                            b"<script id=\"anubis_version\">1</script><p>Checking</p>".as_slice()
                        };
                        write_ok(&mut stream, 200, body).await;
                    }
                    "/cf" => {
                        let body = if ua.contains("facebookexternalhit") {
                            b"<p>CF-OK</p>".as_slice()
                        } else {
                            b"<title>Just a moment...</title><script>window._cf_chl_opt={}</script>"
                                .as_slice()
                        };
                        write_ok(&mut stream, 200, body).await;
                    }
                    "/splash" => {
                        let body = if ua.starts_with("Slackbot") {
                            b"<p>Welcome to the page</p>".as_slice()
                        } else {
                            b"<p>Checking</p><script></script>".as_slice()
                        };
                        write_ok(&mut stream, 200, body).await;
                    }
                    "/shell" => {
                        let mut body = String::from("<nav>");
                        for _ in 0..10 {
                            body.push_str("<a href=\"/page\">Page</a>");
                        }
                        body.push_str("</nav><p>Loading...</p><script></script>");
                        write_ok(&mut stream, 200, body.as_bytes()).await;
                    }
                    "/checked" => {
                        let body = if query.contains("solution=abab") && cookie.contains("passed=1")
                        {
                            b"<p>Welcome</p>".as_slice()
                        } else {
                            b"<script>/* BOT_CHALLENGE */</script>".as_slice()
                        };
                        write_ok(&mut stream, 200, body).await;
                    }
                    "/cross" => {
                        write_ok(&mut stream, 200, b"<script>/* CROSS_ORIGIN */</script>").await;
                    }
                    "/count" => {
                        let n = hits.fetch_add(1, Ordering::SeqCst) + 1;
                        tokio::time::sleep(Duration::from_millis(40)).await;
                        let body = format!("<p>hit-{n}</p>");
                        write_ok(&mut stream, 200, body.as_bytes()).await;
                    }
                    _ => write_ok(&mut stream, 404, b"<p>Missing</p>").await,
                }
            });
        }
    });

    (port, hits)
}

async fn write_ok(stream: &mut tokio::net::TcpStream, status: u16, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status} OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(body).await;
}

fn build_fetcher(limiter: Option<Arc<HostRateLimiter>>) -> BeastFetcher {
    let resolver = Arc::new(PinnedResolver::with_policy(
        Arc::new(NoopDns),
        Arc::new(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST)),
    ));
    let mut builder = BeastFetcher::builder()
        .resolver(resolver)
        .extractor(Arc::new(StubExtractor))
        .challenge_solver(Arc::new(StubSolver));
    if let Some(l) = limiter {
        builder = builder.rate_limiter(l);
    }
    builder.build().expect("fetcher builds")
}

#[tokio::test]
async fn timeout_fallbacks_challenge_coalesce_and_ratelimit() {
    let (port, hits) = spawn_resilience_server().await;
    let fetcher = build_fetcher(None);
    let base = format!("http://127.0.0.1:{port}");

    let mut drip = FetchRequest::get(format!("{base}/drip"));
    drip.timeout_ms = 250;
    assert!(matches!(
        fetcher.fetch(drip).await.unwrap_err(),
        BeastError::Timeout
    ));

    for (path, expected) in [
        ("/previews", "Welcome"),
        ("/anubis", "Welcome"),
        ("/cf", "CF-OK"),
        ("/splash", "Welcome to the page"),
        ("/shell", "Loading..."),
    ] {
        let mut req = FetchRequest::get(format!("{base}{path}"));
        req.impersonate = ImpersonateProfile::Safari;
        assert_eq!(
            fetcher.fetch(req).await.unwrap().text.as_deref(),
            Some(expected),
            "path={path}"
        );
    }

    let mut no_fb = FetchRequest::get(format!("{base}/previews"));
    no_fb.allow_fallbacks = false;
    assert!(matches!(
        fetcher.fetch(no_fb).await.unwrap_err(),
        BeastError::HttpStatus(403)
    ));

    let checked = fetcher
        .fetch(FetchRequest::get(format!("{base}/checked")))
        .await
        .unwrap();
    assert_eq!(checked.url, format!("{base}/checked"));
    assert_eq!(checked.text.as_deref(), Some("Welcome"));

    let mut cross_req = FetchRequest::get(format!("{base}/cross"));
    cross_req.allow_fallbacks = false;
    let cross = fetcher.fetch(cross_req).await.unwrap();
    assert_eq!(cross.text.as_deref(), Some(""));

    let mut futs = Vec::new();
    for _ in 0..5 {
        futs.push(fetcher.fetch(FetchRequest::get(format!("{base}/count"))));
    }
    for res in futures_util::future::join_all(futs).await {
        assert_eq!(res.unwrap().text.as_deref(), Some("hit-1"));
    }
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    let limited = build_fetcher(Some(Arc::new(HostRateLimiter::new(1.0, 20.0))));
    let started = std::time::Instant::now();
    for _ in 0..3 {
        let mut r = FetchRequest::get(format!("{base}/page"));
        r.headers.push(("x-no-coalesce".into(), "1".into()));
        limited.fetch(r).await.unwrap();
    }
    assert!(started.elapsed() >= Duration::from_millis(80));
}

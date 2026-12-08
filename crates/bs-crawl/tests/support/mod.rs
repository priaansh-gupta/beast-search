//! Shared mock and local-TCP fetchers for `bs-crawl` integration tests.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use bs_core::{
    error::{BeastError, Result},
    traits::{FetchRequest, FetchResponse, Fetcher},
};
use bytes::Bytes;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
};

pub type CallHook = Arc<dyn Fn(&str) + Send + Sync>;

pub struct MockResponseSpec {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub struct ScriptedFetcher {
    pages: HashMap<String, Vec<MockResponseSpec>>,
    calls: HashMap<String, AtomicUsize>,
    pub delay: Duration,
    pub on_call: Option<CallHook>,
}

impl ScriptedFetcher {
    pub fn new(pages: HashMap<String, Vec<MockResponseSpec>>) -> Self {
        let calls = pages
            .keys()
            .map(|k| (k.clone(), AtomicUsize::new(0)))
            .collect();
        Self {
            pages,
            calls,
            delay: Duration::ZERO,
            on_call: None,
        }
    }

    pub fn call_count(&self, url: &str) -> usize {
        self.calls.get(url).map_or(0, |c| c.load(Ordering::Relaxed))
    }
}

#[async_trait]
impl Fetcher for ScriptedFetcher {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        if let Some(cb) = &self.on_call {
            cb(&request.url);
        }
        let Some(specs) = self.pages.get(&request.url) else {
            return Err(BeastError::HttpStatus(404));
        };
        let idx = self
            .calls
            .get(&request.url)
            .map_or(0, |c| c.fetch_add(1, Ordering::Relaxed));
        let spec = &specs[idx.min(specs.len() - 1)];
        Ok(FetchResponse {
            url: request.url,
            status: spec.status,
            content_type: "text/html".to_string(),
            charset: Some("utf-8".to_string()),
            headers: spec.headers.clone(),
            body: Bytes::from(spec.body.clone()),
            title: None,
            text: None,
            elapsed_ms: 1,
        })
    }
}

#[allow(dead_code)]
pub struct LocalTcpFetcher;

#[async_trait]
impl Fetcher for LocalTcpFetcher {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
        let parsed =
            url::Url::parse(&request.url).map_err(|e| BeastError::InvalidUrl(e.to_string()))?;
        let host = parsed.host_str().unwrap_or("127.0.0.1");
        let port = parsed.port_or_known_default().unwrap_or(80);
        let mut path = parsed.path().to_string();
        if let Some(q) = parsed.query() {
            path.push('?');
            path.push_str(q);
        }

        let mut stream = TcpStream::connect((host, port)).await?;
        let req_bytes =
            format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
        stream.write_all(req_bytes.as_bytes()).await?;

        let mut reader = BufReader::new(stream);
        let mut status_line = String::new();
        reader.read_line(&mut status_line).await?;
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(500);

        let mut headers = Vec::new();
        let mut content_type = "text/html".to_string();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).await?;
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if let Some((k, v)) = trimmed.split_once(':') {
                let name = k.trim().to_string();
                let val = v.trim().to_string();
                if name.eq_ignore_ascii_case("content-type") {
                    content_type = val
                        .split(';')
                        .next()
                        .unwrap_or("text/html")
                        .trim()
                        .to_string();
                }
                headers.push((name, val));
            }
        }
        let mut body = Vec::new();
        tokio::io::AsyncReadExt::read_to_end(&mut reader, &mut body).await?;

        Ok(FetchResponse {
            url: request.url,
            status,
            content_type,
            charset: Some("utf-8".to_string()),
            headers,
            body: Bytes::from(body),
            title: None,
            text: None,
            elapsed_ms: 1,
        })
    }
}

pub fn page_spec(title: &str, links: &[String]) -> MockResponseSpec {
    let mut html = format!("<html><head><title>{title}</title></head><body><main><h1>{title}</h1>");
    for link in links {
        html.push_str(&format!("<a href=\"{link}\">{link}</a> "));
    }
    html.push_str("</main></body></html>");
    MockResponseSpec {
        status: 200,
        headers: Vec::new(),
        body: html.into_bytes(),
    }
}

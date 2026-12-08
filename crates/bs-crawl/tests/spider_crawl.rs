#![forbid(unsafe_code)]
//! Integration tests for `Spider` depth/max_pages bounds, `robots.txt` over TCP, and `< 100 MB` RSS.

mod support;

use std::{collections::HashMap, sync::Arc};

use bs_crawl::{CrawlItem, Spider, SpiderConfig};
use bs_extract::BeastExtractor;
use tempfile::TempDir;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

use support::{LocalTcpFetcher, MockResponseSpec, ScriptedFetcher, page_spec};

#[tokio::test]
async fn spider_enforces_max_depth_and_max_pages() {
    let mut pages = HashMap::new();
    pages.insert(
        "https://example.com/0".to_string(),
        vec![page_spec(
            "D0",
            &[
                "https://example.com/1".to_string(),
                "https://offsite.org/x".to_string(),
            ],
        )],
    );
    pages.insert(
        "https://example.com/1".to_string(),
        vec![page_spec("D1", &["https://example.com/2".to_string()])],
    );
    pages.insert(
        "https://example.com/2".to_string(),
        vec![page_spec("D2", &["https://example.com/3".to_string()])],
    );
    pages.insert(
        "https://example.com/3".to_string(),
        vec![page_spec("D3", &[])],
    );

    let fetcher = Arc::new(ScriptedFetcher::new(pages));
    let mut cfg = SpiderConfig::for_url("https://example.com/0");
    cfg.allowed_domains = vec!["example.com".to_string()];
    cfg.max_depth = 1;
    cfg.max_pages = 10;

    let spider = Spider::new(cfg, fetcher.clone(), Arc::new(BeastExtractor::new()));
    let stats = spider.run().await.unwrap();
    assert_eq!(stats.pages_crawled, 2);
    assert_eq!(stats.items_exported, 2);
    assert_eq!(stats.offsite_filtered, 1);
    assert_eq!(fetcher.call_count("https://example.com/2"), 0);

    let mut cfg2 = SpiderConfig::for_url("https://example.com/0");
    cfg2.allowed_domains = vec!["example.com".to_string()];
    cfg2.max_depth = 3;
    cfg2.max_pages = 2;
    let spider2 = Spider::new(cfg2, fetcher, Arc::new(BeastExtractor::new()));
    let stats2 = spider2.run().await.unwrap();
    assert_eq!(stats2.pages_crawled, 2);
}

#[tokio::test]
async fn spider_obeys_robots_txt_over_local_tcp_listener() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut reader = BufReader::new(&mut socket);
                let mut req_line = String::new();
                if reader.read_line(&mut req_line).await.is_err() {
                    return;
                }
                let path = req_line.split_whitespace().nth(1).unwrap_or("/");
                let (status, ct, body) = match path {
                    "/robots.txt" => (
                        "200 OK",
                        "text/plain",
                        "User-agent: *\nDisallow: /private/\nCrawl-delay: 0.02\n".to_string(),
                    ),
                    "/" => (
                        "200 OK",
                        "text/html",
                        "<html><title>Root</title><body><a href=\"/public\">Pub</a><a href=\"/private/secret\">Sec</a></body></html>".to_string(),
                    ),
                    "/public" => (
                        "200 OK",
                        "text/html",
                        "<html><title>Public</title><body><main><p>Open content</p></main></body></html>".to_string(),
                    ),
                    _ => ("404 Not Found", "text/plain", "nope".to_string()),
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let dir = TempDir::new().unwrap();
    let out_path = dir.path().join("tcp.jsonl");
    let mut cfg = SpiderConfig::for_url(format!("http://{addr}/"));
    cfg.robots_txt_obey = true;
    cfg.max_depth = 2;
    cfg.output_path = Some(out_path.clone());

    let spider = Spider::new(
        cfg,
        Arc::new(LocalTcpFetcher),
        Arc::new(BeastExtractor::new()),
    );
    let stats = spider.run().await.unwrap();
    server.abort();

    assert_eq!(stats.robots_disallowed, 1);
    assert_eq!(stats.items_exported, 2);
    let content = std::fs::read_to_string(&out_path).unwrap();
    let exported_urls: Vec<String> = content
        .lines()
        .map(|l| serde_json::from_str::<CrawlItem>(l).unwrap().url)
        .collect();
    assert!(exported_urls.iter().any(|u| u.ends_with("/public")));
    assert!(exported_urls.iter().all(|u| !u.contains("/private/secret")));
}

#[tokio::test]
async fn spider_stays_under_100mb_rss_on_600_page_crawl() {
    let dir = TempDir::new().unwrap();
    let crawldir = dir.path().join("state");
    let out_path = dir.path().join("bulk.jsonl");

    let count = 600usize;
    let payload_pad = "Beast Search bounded memory crawl verification paragraph. ".repeat(40);
    let mut pages = HashMap::new();
    let root_links: Vec<String> = (1..count)
        .map(|i| format!("https://bulk.example/item/{i}"))
        .collect();
    pages.insert(
        "https://bulk.example/item/0".to_string(),
        vec![page_spec("Root", &root_links)],
    );
    for i in 1..count {
        let html = format!(
            "<html><title>Item {i}</title><body><main><p>{payload_pad}</p></main></body></html>"
        );
        pages.insert(
            format!("https://bulk.example/item/{i}"),
            vec![MockResponseSpec {
                status: 200,
                headers: Vec::new(),
                body: html.into_bytes(),
            }],
        );
    }

    let mut cfg = SpiderConfig::for_url("https://bulk.example/item/0");
    cfg.crawldir = Some(crawldir);
    cfg.output_path = Some(out_path);
    cfg.max_pages = count;
    cfg.max_depth = 2;
    cfg.concurrent_requests = 4;
    cfg.concurrent_requests_per_domain = 4;
    cfg.max_in_memory_urls = 250;
    cfg.export_channel_capacity = 32;

    let spider = Spider::new(
        cfg,
        Arc::new(ScriptedFetcher::new(pages)),
        Arc::new(BeastExtractor::new()),
    );
    let stats = spider.run().await.unwrap();
    assert_eq!(stats.items_exported, count as u64);

    if let Some(bytes) = query_process_peak_working_set_bytes() {
        let mb = bytes as f64 / (1024.0 * 1024.0);
        eprintln!("bs-crawl 600-page integration test PeakWorkingSet64: {mb:.2} MB");
        assert!(
            bytes < 100 * 1024 * 1024,
            "PeakWorkingSet64 exceeded 100 MB budget: {mb:.2} MB"
        );
    }
}

fn query_process_peak_working_set_bytes() -> Option<u64> {
    let pid = std::process::id();
    #[cfg(windows)]
    {
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-Process -Id {pid}).PeakWorkingSet64"),
            ])
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u64>()
            .ok()
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

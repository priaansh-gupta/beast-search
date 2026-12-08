#![forbid(unsafe_code)]
//! Integration tests for AutoThrottle backoff/recovery and `redb` pause/resume idempotency.

mod support;

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use bs_crawl::{CrawlFormat, CrawlItem, Spider, SpiderConfig};
use bs_extract::BeastExtractor;
use tempfile::TempDir;
use tokio::sync::Notify;

use support::{MockResponseSpec, ScriptedFetcher, page_spec};

#[tokio::test]
async fn spider_autothrottle_recovers_after_429_and_503() {
    let mut pages = HashMap::new();
    pages.insert(
        "https://slow.example/start".to_string(),
        vec![
            MockResponseSpec {
                status: 429,
                headers: vec![("Retry-After".to_string(), "0.02".to_string())],
                body: b"rate limited".to_vec(),
            },
            MockResponseSpec {
                status: 503,
                headers: Vec::new(),
                body: b"<div id=\"anubis_version\">1</div>".to_vec(),
            },
            page_spec("Recovered", &[]),
        ],
    );

    let fetcher = Arc::new(ScriptedFetcher::new(pages));
    let mut cfg = SpiderConfig::for_url("https://slow.example/start");
    cfg.autothrottle_enabled = true;
    cfg.autothrottle_start_delay_ms = 20;
    cfg.autothrottle_max_delay_ms = 200;
    cfg.max_blocked_retries = 3;

    let spider = Spider::new(cfg, fetcher.clone(), Arc::new(BeastExtractor::new()));
    let stats = spider.run().await.unwrap();
    assert_eq!(stats.blocked_requests, 2);
    assert_eq!(stats.items_exported, 1);
    assert_eq!(fetcher.call_count("https://slow.example/start"), 3);
    assert!(
        stats
            .autothrottle_delays_ms
            .get("slow.example")
            .copied()
            .unwrap_or(0)
            > 0
    );
}

#[tokio::test]
async fn spider_pause_resume_redb_is_idempotent() {
    let dir = TempDir::new().unwrap();
    let crawldir = dir.path().join("state");
    let out_path = dir.path().join("corpus.jsonl");

    let total = 30usize;
    let mut pages = HashMap::new();
    let all_links: Vec<String> = (1..total)
        .map(|i| format!("https://resume.example/page/{i}"))
        .collect();
    pages.insert(
        "https://resume.example/page/0".to_string(),
        vec![page_spec("Page 0", &all_links)],
    );
    for i in 1..total {
        pages.insert(
            format!("https://resume.example/page/{i}"),
            vec![page_spec(&format!("Page {i}"), &[])],
        );
    }

    let pause_notify = Arc::new(Notify::new());
    let seen_calls = Arc::new(AtomicUsize::new(0));
    let mut fetcher = ScriptedFetcher::new(pages);
    fetcher.delay = Duration::from_millis(5);
    let notify_clone = Arc::clone(&pause_notify);
    let calls_clone = Arc::clone(&seen_calls);
    fetcher.on_call = Some(Arc::new(move |_| {
        if calls_clone.fetch_add(1, Ordering::Relaxed) + 1 == 8 {
            notify_clone.notify_one();
        }
    }));
    let fetcher = Arc::new(fetcher);

    let mut cfg = SpiderConfig::for_url("https://resume.example/page/0");
    cfg.crawldir = Some(crawldir);
    cfg.output_path = Some(out_path.clone());
    cfg.format = CrawlFormat::Jsonl;
    cfg.concurrent_requests = 2;
    cfg.max_depth = 2;

    let spider1 = Spider::new(
        cfg.clone(),
        fetcher.clone(),
        Arc::new(BeastExtractor::new()),
    );
    let stats1 = spider1
        .run_until(async move { pause_notify.notified().await })
        .await
        .unwrap();
    assert!(stats1.paused);
    assert!(stats1.items_exported > 0);
    assert!(stats1.items_exported < total as u64);

    let spider2 = Spider::new(cfg, fetcher, Arc::new(BeastExtractor::new()));
    let stats2 = spider2.run().await.unwrap();
    assert!(!stats2.paused);
    assert!(stats2.resumed_from_checkpoint);
    assert_eq!(stats1.items_exported + stats2.items_exported, total as u64);

    let raw = std::fs::read_to_string(&out_path).unwrap();
    let mut keys = HashSet::new();
    for line in raw.lines() {
        let item: CrawlItem = serde_json::from_str(line).unwrap();
        assert!(
            keys.insert(item.idempotency_key.clone()),
            "duplicate exported item {}",
            item.url
        );
    }
    assert_eq!(keys.len(), total);
}

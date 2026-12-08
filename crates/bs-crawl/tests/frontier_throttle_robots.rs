#![forbid(unsafe_code)]
//! Unit tests for bounded frontier, `redb` spill, `robots.txt`, AutoThrottle, and disk export.

use std::time::{Duration, SystemTime};

use bs_crawl::{
    CrawlFormat, CrawlItem,
    export::ExportHandle,
    frontier::{Frontier, canonicalize_url, url_hash, url_hash_hex},
    robots::RobotsRules,
    throttle::{AutoThrottle, parse_retry_after},
};
use tempfile::TempDir;

#[test]
fn canonicalize_url_normalizes_query_and_fragment() {
    let a = canonicalize_url("HTTPS://Example.COM:443/docs?b=2&a=1#sec", false).unwrap();
    let b = canonicalize_url("https://example.com/docs?a=1&b=2", false).unwrap();
    assert_eq!(a, b);
    assert_eq!(url_hash(&a), url_hash(&b));

    let kept = canonicalize_url("https://example.com/docs?b=2&a=1#sec", true).unwrap();
    assert!(kept.ends_with("#sec"));
    assert!(canonicalize_url("ftp://example.com/file", false).is_none());
}

#[tokio::test]
async fn frontier_caps_in_memory_queue_and_spills_to_redb() {
    let dir = TempDir::new().unwrap();
    let frontier = Frontier::open(100, false, Some(dir.path())).unwrap();
    assert!(!frontier.resumed());

    let batch = (0..250).map(|i| (format!("https://example.com/p/{i}"), 1, 0, false));
    let (enqueued, dups) = frontier.enqueue_batch(batch).await.unwrap();
    assert_eq!(enqueued, 250);
    assert_eq!(dups, 0);
    assert_eq!(frontier.in_memory_queue_len().await, 100);

    // Duplicate batch should be filtered by redb seen index.
    let dup_batch = (0..250).map(|i| (format!("https://example.com/p/{i}"), 1, 0, false));
    let (enq2, dups2) = frontier.enqueue_batch(dup_batch).await.unwrap();
    assert_eq!(enq2, 0);
    assert_eq!(dups2, 250);

    // Popping drains in-memory queue and seamlessly refills spilled entries from redb.
    let mut popped = 0;
    while let Some(entry) = frontier.pop_next().await.unwrap() {
        assert!(
            frontier
                .finish_entry(&entry.idempotency_key, true)
                .await
                .unwrap()
        );
        popped += 1;
    }
    assert_eq!(popped, 250);
    assert!(frontier.is_empty().await.unwrap());
}

#[tokio::test]
async fn frontier_in_memory_without_crawldir_never_exceeds_cap() {
    let frontier = Frontier::open(50, false, None).unwrap();
    let batch = (0..120).map(|i| (format!("https://example.com/{i}"), 0, 0, false));
    let (enqueued, _) = frontier.enqueue_batch(batch).await.unwrap();
    assert_eq!(enqueued, 50);
    assert_eq!(frontier.in_memory_queue_len().await, 50);
}

#[test]
fn robots_parser_handles_specificity_wildcards_and_delays() {
    let raw = "\u{feff}# global rules
User-agent: *
Disallow: /private/
Allow: /private/open
Disallow: /*.json$
Crawl-delay: 2
Request-rate: 2/5

User-agent: BeastSearchBot
Disallow: /admin/
Allow: /private/
Crawl-delay: 0.5
";

    let bot_rules = RobotsRules::parse(raw, "BeastSearchBot/0.1");
    assert!(bot_rules.is_allowed("/private/secret"));
    assert!(!bot_rules.is_allowed("/admin/panel"));
    assert_eq!(bot_rules.min_delay(), Some(Duration::from_millis(500)));

    let other_rules = RobotsRules::parse(raw, "OtherCrawler/1.0");
    assert!(!other_rules.is_allowed("/private/secret"));
    assert!(other_rules.is_allowed("/private/open"));
    assert!(!other_rules.is_allowed("/api/data.json"));
    assert!(other_rules.is_allowed("/api/data.json?v=1"));
    assert_eq!(other_rules.min_delay(), Some(Duration::from_millis(2500)));
}

#[test]
fn retry_after_parses_seconds_and_http_date() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let sec_hdrs = vec![("Retry-After".to_string(), "4.5".to_string())];
    assert_eq!(
        parse_retry_after(&sec_hdrs, now),
        Some(Duration::from_secs_f64(4.5))
    );

    // 2023-11-14 22:13:20 GMT == 1_700_000_000; + 30s == 22:13:50 GMT
    let date_hdrs = vec![(
        "retry-after".to_string(),
        "Tue, 14 Nov 2023 22:13:50 GMT".to_string(),
    )];
    assert_eq!(
        parse_retry_after(&date_hdrs, now),
        Some(Duration::from_secs(30))
    );
}

#[tokio::test]
async fn autothrottle_doubles_delay_on_block_and_honors_retry_after() {
    let throttle = AutoThrottle::new(
        true,
        Duration::from_millis(200),
        Duration::from_millis(5000),
        Duration::ZERO,
        1.0,
        true,
    );

    // First 429 doubles 200ms -> 400ms.
    let d1 = throttle
        .record(
            "example.com",
            Duration::from_millis(10),
            429,
            true,
            None,
            Duration::ZERO,
        )
        .await;
    assert_eq!(d1, Duration::from_millis(400));

    // Second 503 doubles 400ms -> 800ms.
    let d2 = throttle
        .record(
            "example.com",
            Duration::from_millis(10),
            503,
            true,
            None,
            Duration::ZERO,
        )
        .await;
    assert_eq!(d2, Duration::from_millis(800));

    // Explicit Retry-After overrides penalty (capped by max_delay).
    let d3 = throttle
        .record(
            "example.com",
            Duration::from_millis(10),
            429,
            true,
            Some(Duration::from_millis(2500)),
            Duration::ZERO,
        )
        .await;
    assert_eq!(d3, Duration::from_millis(2500));

    // Healthy fast response gradually decays delay.
    let d4 = throttle
        .record(
            "example.com",
            Duration::from_millis(20),
            200,
            false,
            None,
            Duration::ZERO,
        )
        .await;
    assert!(d4 < d3);
}

#[tokio::test]
async fn export_writer_streams_jsonl_csv_and_markdown() {
    let dir = TempDir::new().unwrap();
    let sample = CrawlItem {
        url: "https://example.com/a".to_string(),
        canonical_url: "https://example.com/a".to_string(),
        idempotency_key: url_hash_hex(&url_hash("https://example.com/a")),
        status: 200,
        depth: 0,
        title: "Hello, \"Beast\"".to_string(),
        content: "Line 1\nLine 2".to_string(),
        links_count: 2,
        fetched_at_ms: 12345,
    };

    // JSONL
    let jsonl_path = dir.path().join("out.jsonl");
    let exp = ExportHandle::spawn(Some(jsonl_path.clone()), CrawlFormat::Jsonl, 8, false).unwrap();
    exp.sender().send(sample.clone()).await.unwrap();
    assert_eq!(exp.finish().await.unwrap(), 1);
    let jsonl = std::fs::read_to_string(&jsonl_path).unwrap();
    let parsed: CrawlItem = serde_json::from_str(jsonl.trim()).unwrap();
    assert_eq!(parsed, sample);

    // CSV + append without duplicate header
    let csv_path = dir.path().join("out.csv");
    let exp1 = ExportHandle::spawn(Some(csv_path.clone()), CrawlFormat::Csv, 8, false).unwrap();
    exp1.sender().send(sample.clone()).await.unwrap();
    assert_eq!(exp1.finish().await.unwrap(), 1);

    let exp2 = ExportHandle::spawn(Some(csv_path.clone()), CrawlFormat::Csv, 8, true).unwrap();
    exp2.sender().send(sample.clone()).await.unwrap();
    assert_eq!(exp2.finish().await.unwrap(), 1);
    let csv_text = std::fs::read_to_string(&csv_path).unwrap();
    assert_eq!(csv_text.matches("url,canonical_url,").count(), 1);
    assert!(csv_text.contains("\"Hello, \"\"Beast\"\"\""));

    // Markdown
    let md_path = dir.path().join("out.md");
    let exp3 = ExportHandle::spawn(Some(md_path.clone()), CrawlFormat::Markdown, 8, false).unwrap();
    exp3.sender().send(sample).await.unwrap();
    assert_eq!(exp3.finish().await.unwrap(), 1);
    let md_text = std::fs::read_to_string(&md_path).unwrap();
    assert!(md_text.contains("## Hello, \"Beast\""));
    assert!(md_text.contains("- URL: https://example.com/a"));
}

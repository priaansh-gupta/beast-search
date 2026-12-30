#![forbid(unsafe_code)]
//! W42 Layer 0 edge-case matrix for `bs-crawl`.

use bs_crawl::clearurls::{ClearUrlsRuleset, MAX_RULESET_BYTES};
use bs_crawl::discover::{is_spa_shell, mine_form_endpoints, mine_js_endpoints};
use bs_crawl::frontier::{Frontier, canonicalize_url, url_hash, url_hash_hex};
use bs_crawl::simhash::{
    DEFAULT_SIMHASH_HAMMING_THRESHOLD, SimHashFilter, hamming_distance, is_near_duplicate,
    simhash64,
};
use bs_crawl::throttle::{detect_soft_429, parse_retry_after};
use tempfile::tempdir;

// --- clearurls ---

#[test]
fn clearurls_disables_redirections_and_force_redirection() {
    let raw = br#"{
        "providers": {
            "globalRules": {
                "urlPattern": ".*",
                "rules": ["utm_*", "fbclid"]
            },
            "redirector": {
                "urlPattern": "https?://example\\.com",
                "rules": ["ref"],
                "redirections": ["https://evil.example/?u=([^&]+)"],
                "forceRedirection": true
            }
        }
    }"#;
    let ruleset = ClearUrlsRuleset::from_runtime_json(raw).unwrap();
    let stats = ruleset.stats();
    assert!(stats.redirections_disabled);
    assert!(stats.redirections_ignored_count >= 2);
}

#[test]
fn clearurls_strips_global_tracking_params_and_preserves_functional_params() {
    let raw = br#"{
        "providers": {
            "globalRules": {
                "urlPattern": ".*",
                "rules": ["utm_*", "gclid", "fbclid"]
            }
        }
    }"#;
    let ruleset = ClearUrlsRuleset::from_runtime_json(raw).unwrap();
    let cleaned = ruleset
        .clean_url("https://example.com/item?id=42&utm_source=newsletter&fbclid=xyz&gclid=123");
    assert!(cleaned.contains("id=42"));
    assert!(!cleaned.contains("utm_source"));
    assert!(!cleaned.contains("fbclid"));
    assert!(!cleaned.contains("gclid"));
}

#[test]
fn clearurls_rejects_oversized_ruleset_payload() {
    let oversized = vec![b' '; MAX_RULESET_BYTES + 1];
    assert!(ClearUrlsRuleset::from_runtime_json(&oversized).is_err());
}

#[test]
fn clearurls_rejects_invalid_json_ruleset() {
    assert!(ClearUrlsRuleset::from_runtime_json(b"{not-json").is_err());
}

#[test]
fn clearurls_leaves_unmatched_url_without_query_unchanged() {
    let raw = br#"{"providers":{"globalRules":{"urlPattern":".*","rules":["utm_*"]}}}"#;
    let ruleset = ClearUrlsRuleset::from_runtime_json(raw).unwrap();
    let url = "https://example.com/clean/path";
    assert_eq!(ruleset.clean_url(url), url);
}

#[test]
fn clearurls_handles_empty_providers_object() {
    let ruleset = ClearUrlsRuleset::from_runtime_json(br#"{"providers":{}}"#).unwrap();
    assert_eq!(ruleset.stats().provider_count, 0);
    assert!(ruleset.stats().redirections_disabled);
}

// --- simhash ---

#[test]
fn simhash_empty_and_punctuation_only_return_zero() {
    assert_eq!(simhash64(""), 0);
    assert_eq!(simhash64("   --- !!! ... "), 0);
}

#[test]
fn simhash_identical_text_has_zero_hamming_distance() {
    let a = simhash64("Fast deterministic Rust web crawler");
    let b = simhash64("fast deterministic rust web crawler!");
    assert_eq!(hamming_distance(a, b), 0);
    assert!(is_near_duplicate(a, b, DEFAULT_SIMHASH_HAMMING_THRESHOLD));
}

#[test]
fn simhash_different_texts_have_positive_distance() {
    let a = simhash64("quantum mechanics wave function collapse");
    let b = simhash64("sourdough bread baking temperature crust");
    assert!(hamming_distance(a, b) > 0);
}

#[test]
fn simhash_hamming_distance_matches_bit_flips() {
    assert_eq!(hamming_distance(0b1010_u64, 0b0101_u64), 4);
    assert_eq!(hamming_distance(u64::MAX, 0), 64);
    assert!(is_near_duplicate(0b1111_u64, 0b1110_u64, 1));
    assert!(!is_near_duplicate(0b1111_u64, 0b0000_u64, 3));
}

#[test]
fn simhash_filter_evicts_oldest_when_at_capacity() {
    let mut filter = SimHashFilter::new(0, 2);
    let h1 = simhash64("alpha beta gamma");
    let h2 = simhash64("delta epsilon zeta");
    let h3 = simhash64("eta theta iota");
    assert!(!filter.check_and_insert_hash(h1));
    assert!(filter.check_and_insert_hash(h1));
    assert!(!filter.check_and_insert_hash(h2));
    assert!(!filter.check_and_insert_hash(h3));
    // Oldest entry (h1) was evicted at cap 2.
    assert!(!filter.check_and_insert_hash(h1));
}

#[test]
fn simhash_filter_clamps_zero_capacity_to_one() {
    let mut filter = SimHashFilter::new(0, 0);
    let h = simhash64("single entry");
    assert!(!filter.check_and_insert_hash(h));
    assert!(filter.check_and_insert_hash(h));
}

// --- frontier ---

#[test]
fn frontier_url_hash_is_deterministic_and_64_hex_chars() {
    let c = canonicalize_url("HTTPS://Example.COM/page#frag", false).unwrap();
    let h1 = url_hash(&c);
    let h2 = url_hash(&c);
    assert_eq!(h1, h2);
    assert_eq!(url_hash_hex(&h1).len(), 64);
}

#[tokio::test]
async fn frontier_peek_next_and_peek_stats_do_not_mutate_memory_queue() {
    let frontier = Frontier::open(100, false, None).unwrap();
    let (added, _dropped) = frontier
        .enqueue_batch([
            ("https://example.com/a".to_string(), 0, 0, false),
            ("https://example.com/b".to_string(), 0, 0, false),
        ])
        .await
        .unwrap();
    assert_eq!(added, 2);

    let stats_before = frontier.peek_stats().await.unwrap();
    assert_eq!(stats_before.queued, 2);
    assert_eq!(stats_before.inflight, 0);

    let peeked = frontier.peek_next().await.unwrap().expect("queued item");
    assert!(peeked.url.contains("example.com/a"));

    let stats_after = frontier.peek_stats().await.unwrap();
    assert_eq!(stats_after.queued, 2);
    assert_eq!(stats_after.inflight, 0);
}

#[tokio::test]
async fn frontier_redb_peek_persists_without_consuming() {
    let dir = tempdir().unwrap();
    let frontier = Frontier::open(100, false, Some(dir.path())).unwrap();
    frontier
        .enqueue_batch([("https://example.com/one".to_string(), 0, 0, false)])
        .await
        .unwrap();
    let first = frontier.peek_next().await.unwrap().unwrap();
    let second = frontier.peek_next().await.unwrap().unwrap();
    assert_eq!(first.url, second.url);
    assert!(!frontier.is_empty().await.unwrap());
}

#[tokio::test]
async fn frontier_deduplicates_duplicate_urls_in_batch() {
    let frontier = Frontier::open(100, false, None).unwrap();
    let (added, _dropped) = frontier
        .enqueue_batch([
            ("https://example.com/dup".to_string(), 0, 0, false),
            ("https://EXAMPLE.COM/dup#frag".to_string(), 0, 0, false),
        ])
        .await
        .unwrap();
    assert_eq!(added, 1);
    assert_eq!(frontier.in_memory_queue_len().await, 1);
}

// --- throttle & discover ---

#[test]
fn throttle_detects_soft_429_rate_limit_body() {
    assert!(detect_soft_429(200, b"Too many requests. Rate limit exceeded.", None).is_some());
    assert!(
        detect_soft_429(
            200,
            b"<html><body>Normal article content</body></html>",
            None
        )
        .is_none()
    );
}

#[test]
fn throttle_parse_retry_after_handles_seconds_and_invalid() {
    let now = std::time::SystemTime::now();
    let ok = vec![("Retry-After".to_string(), "120".to_string())];
    assert_eq!(parse_retry_after(&ok, now).map(|d| d.as_secs()), Some(120));
    let bad = vec![("Retry-After".to_string(), "not-a-date".to_string())];
    assert_eq!(parse_retry_after(&bad, now), None);
}

#[test]
fn discover_spa_shell_distinguishes_empty_root_from_article() {
    let spa =
        r#"<html><body><div id="root"></div><script src="/bundle.js"></script></body></html>"#;
    let article = format!(
        "<html><body><main><p>{}</p></main></body></html>",
        "Substantive prose paragraph for readers. ".repeat(15)
    );
    assert!(is_spa_shell(spa));
    assert!(!is_spa_shell(&article));
}

#[test]
fn discover_mine_js_and_form_endpoints() {
    let js = r#"fetch("/api/v1/items"); axios.get("/api/v2/status");"#;
    let endpoints = mine_js_endpoints(js);
    assert!(!endpoints.is_empty());

    let html = r#"<form method="POST" action="/submit"><input name="q"></form>"#;
    let forms = mine_form_endpoints(html);
    assert_eq!(forms.len(), 1);
}

#[test]
fn clearurls_strips_provider_specific_param_only_on_matching_host() {
    let raw = br#"{
        "providers": {
            "shop": {
                "urlPattern": "https?://shop\\.example\\.com",
                "rules": ["aff_id"]
            }
        }
    }"#;
    let ruleset = ClearUrlsRuleset::from_runtime_json(raw).unwrap();
    let other = ruleset.clean_url("https://other.example.org/p?aff_id=99");
    assert!(other.contains("aff_id=99"));
}

#[test]
fn clearurls_handles_malformed_url_without_panic() {
    let raw = br#"{"providers":{"globalRules":{"urlPattern":".*","rules":["utm_*"]}}}"#;
    let ruleset = ClearUrlsRuleset::from_runtime_json(raw).unwrap();
    let out = ruleset.clean_url("not a valid url");
    assert_eq!(out, "not a valid url");
}

#[test]
fn simhash_check_and_insert_text_ignores_empty_and_whitespace() {
    let mut filter = SimHashFilter::new(3, 10);
    assert!(!filter.check_and_insert(""));
    assert!(!filter.check_and_insert("   !!!   "));
}

#[test]
fn simhash_check_and_insert_detects_exact_duplicate_text() {
    let mut filter = SimHashFilter::new(3, 10);
    assert!(!filter.check_and_insert("Rust memory safety guarantees without GC"));
    assert!(filter.check_and_insert("Rust memory safety guarantees without GC"));
}

#[test]
fn frontier_canonicalize_rejects_non_http_schemes() {
    assert_eq!(canonicalize_url("mailto:a@b.com", false), None);
    assert_eq!(canonicalize_url("ftp://example.com/a", false), None);
    assert_eq!(canonicalize_url("", false), None);
}

#[test]
fn discover_mine_form_endpoints_ignores_html_without_forms() {
    assert!(mine_form_endpoints("<html><body><p>no forms</p></body></html>").is_empty());
    assert!(mine_js_endpoints("const x = 1 + 2;").is_empty());
}

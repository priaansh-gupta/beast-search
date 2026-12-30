#![forbid(unsafe_code)]
//! Deterministic offline Layer 4 fault-matrix tests for `bs-crawl`.
//!
//! Covers:
//! - `ClearURLs` non-ReDoS timings, disabled redirections, malformed/oversized rulesets,
//!   provider matching, `referralMarketing`, raw/complex regex rejection.
//! - `simhash` Hamming distance, near-dup boundaries, and `funnel_shl`/`funnel_shr` determinism.
//! - `frontier` lock-free peek non-mutation, dedup, canonicalization, trap skipping,
//!   `redb` persistence/reopen, and export idempotency.
//! - `bs_core::url_norm` trap rules, dot-only hosts, tracking-param matrix, percent-encoding,
//!   `UrlProvenance`, and UTF-8 boundary truncation.

use std::time::Instant;

use bs_core::url_norm::{
    MAX_BOUNDED_URL_LEN, UrlProvenance, canonicalize_url, host_key, is_crawl_trap,
    normalize_url_strip_tracking, same_host, strip_tracking_params_bounded,
};
use bs_crawl::clearurls::{ClearUrlsRuleset, MAX_RULESET_BYTES};
use bs_crawl::frontier::{Frontier, FrontierPeekStats, url_hash, url_hash_hex};
use bs_crawl::simhash::{
    DEFAULT_SIMHASH_HAMMING_THRESHOLD, SimHashFilter, hamming_distance, is_near_duplicate,
    simhash64,
};

const BASIC_RULESET: &[u8] = br#"{
    "providers": {
        "globalRules": {
            "rules": ["utm_.*", "fbclid", "mc_eid", "ref_src"],
            "referralMarketing": ["ref_tag", "aff_id"]
        },
        "example": {
            "urlPattern": "^https?://example\\.com",
            "rules": ["ex_track", "pk_.*"],
            "referralMarketing": ["partner_id"],
            "redirections": ["^https?://example\\.com/go\\?target=(.*)"],
            "forceRedirection": true
        },
        "shop.test": {
            "urlPattern": "^https?://(?:www\\.)?shop\\.test",
            "rules": ["camp_.*", "sid_x"],
            "redirections": ["^https?://shop\\.test/out\\?u=(.*)", "^https?://shop\\.test/r\\?url=(.*)"],
            "forceRedirection": false
        }
    }
}"#;

// ===========================================================================
// 1. ClearURLs: malformed / oversized / redirections / non-ReDoS / providers
// ===========================================================================

#[test]
fn clearurls_rejects_empty_payload() {
    assert!(ClearUrlsRuleset::from_runtime_json(b"").is_err());
}

#[test]
fn clearurls_rejects_whitespace_only_payload() {
    assert!(ClearUrlsRuleset::from_runtime_json(b"   \n\t  ").is_err());
}

#[test]
fn clearurls_rejects_truncated_json() {
    assert!(ClearUrlsRuleset::from_runtime_json(br#"{"providers": {"a": {"#).is_err());
}

#[test]
fn clearurls_rejects_array_root_json() {
    assert!(ClearUrlsRuleset::from_runtime_json(b"[]").is_err());
}

#[test]
fn clearurls_rejects_string_root_json() {
    assert!(ClearUrlsRuleset::from_runtime_json(br#""providers""#).is_err());
}

#[test]
fn clearurls_rejects_number_root_json() {
    assert!(ClearUrlsRuleset::from_runtime_json(b"42").is_err());
}

#[test]
fn clearurls_rejects_null_root_json() {
    assert!(ClearUrlsRuleset::from_runtime_json(b"null").is_err());
}

#[test]
fn clearurls_rejects_wrong_type_for_providers() {
    assert!(ClearUrlsRuleset::from_runtime_json(br#"{"providers": []}"#).is_err());
}

#[test]
fn clearurls_rejects_wrong_type_for_rules() {
    assert!(
        ClearUrlsRuleset::from_runtime_json(br#"{"providers": {"a": {"rules": "utm_source"}}}"#)
            .is_err()
    );
}

#[test]
fn clearurls_rejects_wrong_type_for_force_redirection() {
    assert!(
        ClearUrlsRuleset::from_runtime_json(
            br#"{"providers": {"a": {"forceRedirection": "yes"}}}"#
        )
        .is_err()
    );
}

#[test]
fn clearurls_rejects_invalid_utf8_bytes() {
    assert!(ClearUrlsRuleset::from_runtime_json(&[0x7b, 0xff, 0xfe, 0x7d]).is_err());
}

#[test]
fn clearurls_rejects_oversized_ruleset_plus_one() {
    let oversized = vec![b' '; MAX_RULESET_BYTES + 1];
    let err = ClearUrlsRuleset::from_runtime_json(&oversized).expect_err("must reject >4 MiB");
    assert!(err.to_string().contains("exceeds maximum"));
}

#[test]
fn clearurls_accepts_exact_max_ruleset_bytes_valid_json() {
    let prefix = br#"{"providers":{}}"#;
    let mut exact = Vec::with_capacity(MAX_RULESET_BYTES);
    exact.extend_from_slice(prefix);
    exact.resize(MAX_RULESET_BYTES, b' ');
    let rs = ClearUrlsRuleset::from_runtime_json(&exact).expect("exact cap must succeed");
    assert!(rs.redirections_disabled());
    assert_eq!(rs.stats().provider_count, 0);
}

#[test]
fn clearurls_empty_object_defaults_to_redirections_disabled() {
    let rs = ClearUrlsRuleset::from_runtime_json(b"{}").expect("empty object ok");
    assert!(rs.redirections_disabled());
    assert_eq!(rs.stats().provider_count, 0);
    assert_eq!(rs.stats().global_rule_count, 0);
    assert_eq!(rs.stats().provider_rule_count, 0);
    assert_eq!(rs.stats().redirections_ignored_count, 0);
}

#[test]
fn clearurls_counts_ignored_redirections_and_force_redirection_flag() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert!(rs.redirections_disabled());
    assert_eq!(rs.stats().provider_count, 3);
    // example: 1 redirection + forceRedirection=true (2); shop.test: 2 redirections (2)
    assert_eq!(rs.stats().redirections_ignored_count, 4);
}

#[test]
fn clearurls_never_unwraps_target_redirect_param() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let url = "https://example.com/go?target=https%3A%2F%2Fevil.invalid%2Fx&ex_track=1";
    assert_eq!(
        rs.clean_url(url),
        "https://example.com/go?target=https%3A%2F%2Fevil.invalid%2Fx"
    );
}

#[test]
fn clearurls_never_unwraps_u_or_url_redirect_params() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let url = "https://shop.test/out?u=https%3A%2F%2F127.0.0.1%2Fadmin&camp_id=9&url=http%3A%2F%2F169.254.169.254%2F";
    assert_eq!(
        rs.clean_url(url),
        "https://shop.test/out?u=https%3A%2F%2F127.0.0.1%2Fadmin&url=http%3A%2F%2F169.254.169.254%2F"
    );
}

#[test]
fn clearurls_ignores_nested_redirect_to_internal_ip() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let url = "https://example.com/go?redirect=https%3A%2F%2Fexample.com%2Fgo%3Ftarget%3Dhttp%253A%252F%252F10.0.0.1&utm_source=x";
    assert_eq!(
        rs.clean_url(url),
        "https://example.com/go?redirect=https%3A%2F%2Fexample.com%2Fgo%3Ftarget%3Dhttp%253A%252F%252F10.0.0.1"
    );
}

#[test]
fn clearurls_force_redirection_only_is_counted_and_disabled() {
    let raw = br#"{"providers":{"p":{"urlPattern":"^https://p\\.test","forceRedirection":true}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert!(rs.redirections_disabled());
    assert_eq!(rs.stats().redirections_ignored_count, 1);
}

#[test]
fn clearurls_strips_referral_marketing_global_and_provider() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let url = "https://example.com/item?id=5&ref_tag=hero&aff_id=99&partner_id=7";
    assert_eq!(rs.clean_url(url), "https://example.com/item?id=5");
}

#[test]
fn clearurls_provider_rules_do_not_bleed_to_unrelated_host() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let url = "https://other.org/item?ex_track=keep&pk_kwd=keep&utm_source=drop";
    assert_eq!(
        rs.clean_url(url),
        "https://other.org/item?ex_track=keep&pk_kwd=keep"
    );
}

#[test]
fn clearurls_provider_rules_apply_to_subdomain() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let url = "https://blog.example.com/post?ex_track=1&pk_source=mail&keep=yes";
    assert_eq!(rs.clean_url(url), "https://blog.example.com/post?keep=yes");
}

#[test]
fn clearurls_provider_rules_apply_with_www_prefix() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let url = "https://www.shop.test/p?camp_x=1&sid_x=2&sku=abc";
    assert_eq!(rs.clean_url(url), "https://www.shop.test/p?sku=abc");
}

#[test]
fn clearurls_global_rules_case_insensitive_provider_key() {
    let raw = br#"{"providers":{"GLOBALRULES":{"rules":["trk_id","ad_.*"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(rs.stats().global_rule_count, 2);
    assert_eq!(
        rs.clean_url("https://any.test/?TRK_ID=1&AD_GROUP=2&q=rust"),
        "https://any.test/?q=rust"
    );
}

#[test]
fn clearurls_ignores_unknown_raw_rules_and_exceptions_fields() {
    let raw = br#"{
        "providers": {
            "example": {
                "urlPattern": "^https?://example\\.com",
                "rules": ["x_track"],
                "rawRules": ["(a+)+$"],
                "exceptions": ["^https://example\\.com/login"]
            }
        }
    }"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("unknown fields ignored");
    assert_eq!(rs.stats().provider_rule_count, 1);
    assert_eq!(
        rs.clean_url("https://example.com/a?x_track=1&q=2"),
        "https://example.com/a?q=2"
    );
}

#[test]
fn clearurls_skips_complex_regex_rules_with_nested_quantifiers() {
    let raw = br#"{
        "providers": {
            "globalRules": {
                "rules": [
                    "(a+)+$",
                    "(?:foo|bar)+",
                    "([a-z]+)*",
                    "utm_id",
                    "^(?=lookahead)x$",
                    "foo[0-9]+"
                ]
            }
        }
    }"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(rs.stats().global_rule_count, 1);
    assert_eq!(
        rs.clean_url("https://example.com/?utm_id=1&foo123=keep"),
        "https://example.com/?foo123=keep"
    );
}

#[test]
fn clearurls_skips_rules_longer_than_64_bytes() {
    let long_rule = "a".repeat(65);
    let ok_rule = "b".repeat(64);
    let json =
        format!(r#"{{"providers":{{"globalRules":{{"rules":["{long_rule}","{ok_rule}"]}}}}}}"#);
    let rs = ClearUrlsRuleset::from_runtime_json(json.as_bytes()).expect("parse");
    assert_eq!(rs.stats().global_rule_count, 1);
}

#[test]
fn clearurls_deduplicates_global_prefixes() {
    let raw = br#"{"providers":{"globalRules":{"rules":["pk_.*","pk_*","PK_.*"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(
        rs.clean_url("https://example.com/?pk_kwd=1&pk_src=2&keep=3"),
        "https://example.com/?keep=3"
    );
}

#[test]
fn clearurls_strips_leading_question_amp_caret_and_trailing_dollar() {
    let raw = br#"{"providers":{"globalRules":{"rules":["?trk_a","&trk_b","^trk_c$"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(
        rs.clean_url("https://example.com/?trk_a=1&trk_b=2&trk_c=3&ok=4"),
        "https://example.com/?ok=4"
    );
}

#[test]
fn clearurls_empty_input_returns_empty_string() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert_eq!(rs.clean_url(""), "");
    assert_eq!(rs.clean_url("   \t\n "), "");
}

#[test]
fn clearurls_queryless_url_fast_path_preserves_fragment() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert_eq!(
        rs.clean_url("https://example.com/docs/intro#section-1"),
        "https://example.com/docs/intro#section-1"
    );
}

#[test]
fn clearurls_question_mark_only_in_fragment_takes_fast_path() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert_eq!(
        rs.clean_url("https://example.com/docs#what?utm_source=keep"),
        "https://example.com/docs#what?utm_source=keep"
    );
}

#[test]
fn clearurls_dot_only_host_returned_unmodified() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert_eq!(
        rs.clean_url("https://./p?utm_source=x"),
        "https://./p?utm_source=x"
    );
    assert_eq!(
        rs.clean_url("https://.../p?fbclid=1"),
        "https://.../p?fbclid=1"
    );
}

#[test]
fn clearurls_non_redos_repeated_char_pathological_query_is_fast() {
    let raw = br#"{"providers":{"globalRules":{"rules":["(a+)+b","a*","utm_.*"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    let evil = format!("https://example.com/?{}=1&keep=ok", "a".repeat(3000));
    let start = Instant::now();
    let out = rs.clean_url(&evil);
    assert!(
        start.elapsed().as_millis() < 500,
        "ClearURLs took too long on pathological input: {:?}",
        start.elapsed()
    );
    assert_eq!(out, "https://example.com/?keep=ok");
}

#[test]
fn clearurls_non_redos_many_params_is_linear() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let mut url = String::from("https://example.com/s?keep=1");
    for i in 0..300 {
        url.push_str(&format!("&pk_p{i}=v{i}"));
    }
    let start = Instant::now();
    let out = rs.clean_url(&url);
    assert!(
        start.elapsed().as_millis() < 500,
        "ClearURLs took too long on 300 params: {:?}",
        start.elapsed()
    );
    assert_eq!(out, "https://example.com/s?keep=1");
}

#[test]
fn clearurls_non_redos_queryless_oversized_url_is_truncated() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let huge = format!(
        "https://example.com/{}",
        "x".repeat(MAX_BOUNDED_URL_LEN * 2)
    );
    let start = Instant::now();
    let out = rs.clean_url(&huge);
    assert!(start.elapsed().as_millis() < 500);
    assert_eq!(out.chars().count(), MAX_BOUNDED_URL_LEN);
}

#[test]
fn clearurls_provider_url_pattern_fallback_extracts_domain_token() {
    let raw = br#"{
        "providers": {
            "My Custom Provider!": {
                "urlPattern": "^https?://(?:www\\.)?customdomain\\.org/.*",
                "rules": ["cid_track"]
            }
        }
    }"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(
        rs.clean_url("https://customdomain.org/p?cid_track=1&item=9"),
        "https://customdomain.org/p?item=9"
    );
}

#[test]
fn clearurls_preserves_encoded_fragment_and_remaining_param_order() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    let out = rs.clean_url("https://example.com/p?z=last&utm_medium=email&a=first#a%20b");
    assert_eq!(out, "https://example.com/p?z=last&a=first#a%20b");
}

// ===========================================================================
// 2. SimHash: Hamming distance, thresholds, funnel determinism, FIFO eviction
// ===========================================================================

#[test]
fn simhash_hamming_distance_identical_is_zero() {
    assert_eq!(hamming_distance(0, 0), 0);
    assert_eq!(hamming_distance(u64::MAX, u64::MAX), 0);
    assert_eq!(
        hamming_distance(0xdead_beef_cafe_babe, 0xdead_beef_cafe_babe),
        0
    );
}

#[test]
fn simhash_hamming_distance_all_bits_flipped_is_64() {
    assert_eq!(hamming_distance(0, u64::MAX), 64);
    assert_eq!(
        hamming_distance(0xaaaa_aaaa_aaaa_aaaa, 0x5555_5555_5555_5555),
        64
    );
}

#[test]
fn simhash_hamming_distance_single_bit_each_lane() {
    for bit in 0..64 {
        let mask = 1_u64 << bit;
        assert_eq!(hamming_distance(0, mask), 1);
        assert_eq!(hamming_distance(mask, 0), 1);
    }
}

#[test]
fn simhash_hamming_distance_is_symmetric() {
    let a = simhash64("rust async runtime tokio hyper");
    let b = simhash64("python asyncio aiohttp uvicorn");
    assert_eq!(hamming_distance(a, b), hamming_distance(b, a));
}

#[test]
fn simhash_hamming_distance_satisfies_triangle_inequality() {
    let a = simhash64("crawler frontier queue dedup bloom filter");
    let b = simhash64("crawler frontier queue dedup simhash filter");
    let c = simhash64("banana apple orange mango pineapple");
    assert!(hamming_distance(a, c) <= hamming_distance(a, b) + hamming_distance(b, c));
}

#[test]
fn simhash_is_near_duplicate_exact_boundary() {
    let a = 0_u64;
    let b = 0b0111_u64; // distance 3
    assert!(!is_near_duplicate(a, b, 2));
    assert!(is_near_duplicate(a, b, DEFAULT_SIMHASH_HAMMING_THRESHOLD));
    assert!(is_near_duplicate(a, b, 4));
}

#[test]
fn simhash_is_near_duplicate_max_threshold_64_matches_everything() {
    assert!(is_near_duplicate(0, u64::MAX, 64));
    assert!(!is_near_duplicate(0, u64::MAX, 63));
}

#[test]
fn simhash64_empty_and_punctuation_return_zero() {
    assert_eq!(simhash64(""), 0);
    assert_eq!(simhash64("   \t\r\n  "), 0);
    assert_eq!(simhash64("!@#$%^&*()_+-=[]{}|;':\",./<>?"), 0);
}

#[test]
fn simhash64_is_deterministic_across_repeated_calls() {
    let text = "Deterministic funnel_shl and funnel_shr bit mixing verification 2026.";
    let first = simhash64(text);
    for _ in 0..10 {
        assert_eq!(simhash64(text), first);
    }
    assert_ne!(first, 0);
}

#[test]
fn simhash64_case_folds_ascii_and_unicode() {
    let lower = simhash64("café naïve résumé über");
    let upper = simhash64("CAFÉ NAÏVE RÉSUMÉ ÜBER");
    assert_eq!(lower, upper);
}

#[test]
fn simhash64_handles_cjk_and_cyrillic_tokens() {
    let cjk = simhash64("東京 大阪 京都 検索 エンジン");
    let cyr = simhash64("Москва Санкт-Петербург поиск данных");
    assert_ne!(cjk, 0);
    assert_ne!(cyr, 0);
    assert_ne!(cjk, cyr);
}

#[test]
fn simhash64_single_token_differs_on_one_char_change() {
    let a = simhash64("alpha");
    let b = simhash64("alphb");
    assert_ne!(a, b);
    assert!(hamming_distance(a, b) >= 8);
}

#[test]
fn simhash_filter_clamps_zero_capacity_to_one() {
    let mut f = SimHashFilter::new(0, 0);
    assert_eq!(f.threshold(), 0);
    assert!(f.is_empty());
    assert!(!f.check_and_insert_hash(1));
    assert_eq!(f.len(), 1);
    assert!(!f.check_and_insert_hash(2));
    assert_eq!(f.len(), 1);
    assert!(!f.check_and_insert_hash(1));
    assert!(f.check_and_insert_hash(1));
}

#[test]
fn simhash_filter_duplicate_hit_does_not_evict_or_grow() {
    let mut f = SimHashFilter::new(0, 2);
    assert!(!f.check_and_insert_hash(10));
    assert!(!f.check_and_insert_hash(20));
    assert!(f.check_and_insert_hash(10));
    assert_eq!(f.len(), 2);
    assert!(f.check_and_insert_hash(20));
}

#[test]
fn simhash_filter_evicts_in_strict_fifo_order() {
    let mut f = SimHashFilter::new(0, 3);
    assert!(!f.check_and_insert_hash(1));
    assert!(!f.check_and_insert_hash(2));
    assert!(!f.check_and_insert_hash(3));
    assert!(!f.check_and_insert_hash(4)); // evicts 1
    assert!(!f.check_and_insert_hash(1)); // re-inserts 1, evicts 2
    assert!(f.check_and_insert_hash(3));
    assert!(f.check_and_insert_hash(4));
    assert!(f.check_and_insert_hash(1));
}

#[test]
fn simhash_filter_matches_within_threshold_without_inserting() {
    let mut f = SimHashFilter::new(2, 5);
    assert!(!f.check_and_insert_hash(0b0000));
    assert!(f.check_and_insert_hash(0b0011)); // distance 2 -> dup, not inserted
    assert_eq!(f.len(), 1);
    // Distance 3 from 0b0000 (even though distance 1 from 0b0011, which wasn't inserted!)
    assert!(!f.check_and_insert_hash(0b0111));
    assert_eq!(f.len(), 2);
}

#[test]
fn simhash_filter_tokenless_text_is_never_skipped_or_stored() {
    let mut f = SimHashFilter::with_default_threshold(4);
    assert!(!f.check_and_insert(""));
    assert!(!f.check_and_insert("... --- !!!"));
    assert!(!f.check_and_insert("\n\t\r"));
    assert!(f.is_empty());
}

// ===========================================================================
// 3. Frontier: lock-free peek, dedup, traps, redb durability, idempotency
// ===========================================================================

#[tokio::test]
async fn frontier_memory_peek_empty_returns_none_and_zero_stats() {
    let f = Frontier::open(10, false, None).expect("open");
    assert!(f.is_empty().await.expect("is_empty"));
    assert!(f.peek_next().await.expect("peek_next").is_none());
    assert_eq!(
        f.peek_stats().await.expect("peek_stats"),
        FrontierPeekStats::default()
    );
}

#[tokio::test]
async fn frontier_memory_peek_repeated_does_not_mutate_queue() {
    let f = Frontier::open(10, false, None).expect("open");
    f.enqueue_batch([
        ("https://example.com/a".to_string(), 0, 0, false),
        ("https://example.com/b".to_string(), 0, 0, false),
    ])
    .await
    .expect("enqueue");

    let p1 = f.peek_next().await.expect("p1").expect("some");
    let p2 = f.peek_next().await.expect("p2").expect("some");
    assert_eq!(p1, p2);
    assert_eq!(f.in_memory_queue_len().await, 2);
    assert_eq!(
        f.peek_stats().await.expect("stats"),
        FrontierPeekStats {
            queued: 2,
            seen: 2,
            inflight: 0,
            exported: 0,
        }
    );
}

#[tokio::test]
async fn frontier_memory_deduplicates_canonical_equivalents() {
    let f = Frontier::open(20, false, None).expect("open");
    let (enq, dups) = f
        .enqueue_batch([
            (
                "HTTPS://Example.COM:443/p?b=2&a=1#frag1".to_string(),
                0,
                0,
                false,
            ),
            (
                "https://example.com/p?a=1&b=2#frag2".to_string(),
                0,
                0,
                false,
            ),
            ("https://example.com:443/p?a=1&b=2".to_string(), 1, 0, false),
        ])
        .await
        .expect("enqueue");
    assert_eq!(enq, 1);
    assert_eq!(dups, 2);
}

#[tokio::test]
async fn frontier_memory_keep_fragments_distinguishes_fragments() {
    let f = Frontier::open(20, true, None).expect("open");
    let (enq, dups) = f
        .enqueue_batch([
            ("https://example.com/p#one".to_string(), 0, 0, false),
            ("https://example.com/p#two".to_string(), 0, 0, false),
        ])
        .await
        .expect("enqueue");
    assert_eq!(enq, 2);
    assert_eq!(dups, 0);
}

#[tokio::test]
async fn frontier_memory_dont_filter_bypasses_dedup_and_trap_check() {
    let f = Frontier::open(20, false, None).expect("open");
    let (enq1, _) = f
        .enqueue_batch([("https://example.com/a".to_string(), 0, 0, false)])
        .await
        .expect("e1");
    assert_eq!(enq1, 1);

    let (enq2, dups2) = f
        .enqueue_batch([
            ("https://example.com/a".to_string(), 0, 1, true),
            ("https://example.com/items?page=999".to_string(), 1, 0, true),
        ])
        .await
        .expect("e2");
    assert_eq!(enq2, 2);
    assert_eq!(dups2, 0);
}

#[tokio::test]
async fn frontier_memory_depth_zero_allows_trap_like_seed_url() {
    let f = Frontier::open(20, false, None).expect("open");
    let (enq, _) = f
        .enqueue_batch([(
            "https://example.com/items?page=999".to_string(),
            0,
            0,
            false,
        )])
        .await
        .expect("enqueue");
    assert_eq!(enq, 1);
}

#[tokio::test]
async fn frontier_memory_depth_one_skips_trap_and_invalid_urls() {
    let f = Frontier::open(20, false, None).expect("open");
    let (enq, _) = f
        .enqueue_batch([
            ("javascript:alert(1)".to_string(), 0, 0, false),
            ("file:///etc/passwd".to_string(), 0, 0, false),
            ("https://./dot".to_string(), 0, 0, false),
            ("https://example.com/a/b/a/b/a/b".to_string(), 1, 0, false),
            ("https://example.com/valid".to_string(), 1, 0, false),
        ])
        .await
        .expect("enqueue");
    assert_eq!(enq, 1);
}

#[tokio::test]
async fn frontier_memory_respects_max_in_memory_urls_cap() {
    let f = Frontier::open(3, false, None).expect("open");
    let batch: Vec<_> = (0..10)
        .map(|i| (format!("https://example.com/{i}"), 0, 0, false))
        .collect();
    let (enq, _) = f.enqueue_batch(batch).await.expect("enqueue");
    assert_eq!(enq, 3);
    assert_eq!(f.in_memory_queue_len().await, 3);
}

#[tokio::test]
async fn frontier_memory_finish_entry_tracks_inflight_and_export_idempotency() {
    let f = Frontier::open(10, false, None).expect("open");
    f.enqueue_batch([("https://example.com/x".to_string(), 0, 0, false)])
        .await
        .expect("enqueue");
    let item = f.pop_next().await.expect("pop").expect("some");
    assert_eq!(f.peek_stats().await.expect("s").inflight, 1);
    assert!(!f.is_exported(&item.idempotency_key).await.expect("exp"));

    assert!(
        f.finish_entry(&item.idempotency_key, true)
            .await
            .expect("f1")
    );
    assert!(f.is_exported(&item.idempotency_key).await.expect("exp2"));
    assert!(
        !f.finish_entry(&item.idempotency_key, true)
            .await
            .expect("f2")
    );
    assert_eq!(
        f.peek_stats().await.expect("s2"),
        FrontierPeekStats {
            queued: 0,
            seen: 1,
            inflight: 0,
            exported: 1,
        }
    );
}

#[tokio::test]
async fn frontier_memory_finish_entry_without_export_does_not_claim_key() {
    let f = Frontier::open(10, false, None).expect("open");
    f.enqueue_batch([("https://example.com/y".to_string(), 0, 0, false)])
        .await
        .expect("enqueue");
    let item = f.pop_next().await.expect("pop").expect("some");
    assert!(
        !f.finish_entry(&item.idempotency_key, false)
            .await
            .expect("f")
    );
    assert!(!f.is_exported(&item.idempotency_key).await.expect("exp"));
}

#[tokio::test]
async fn frontier_redb_peek_stats_track_lifecycle() {
    let dir = tempfile::tempdir().expect("tempdir");
    let f = Frontier::open(10, false, Some(dir.path())).expect("open redb");
    assert!(!f.resumed());
    f.enqueue_batch([
        ("https://example.com/1".to_string(), 0, 0, false),
        ("https://example.com/2".to_string(), 0, 0, false),
    ])
    .await
    .expect("enqueue");

    assert_eq!(
        f.peek_stats().await.expect("s0"),
        FrontierPeekStats {
            queued: 2,
            seen: 2,
            inflight: 0,
            exported: 0,
        }
    );
    let item = f.pop_next().await.expect("pop").expect("some");
    assert_eq!(
        f.peek_stats().await.expect("s1"),
        FrontierPeekStats {
            queued: 1,
            seen: 2,
            inflight: 1,
            exported: 0,
        }
    );
    assert!(
        f.finish_entry(&item.idempotency_key, true)
            .await
            .expect("fin")
    );
    assert_eq!(
        f.peek_stats().await.expect("s2"),
        FrontierPeekStats {
            queued: 1,
            seen: 2,
            inflight: 0,
            exported: 1,
        }
    );
}

#[tokio::test]
async fn frontier_redb_reopen_resumes_unexported_entries() {
    let dir = tempfile::tempdir().expect("tempdir");
    {
        let f = Frontier::open(10, false, Some(dir.path())).expect("open 1");
        f.enqueue_batch([("https://example.com/persist".to_string(), 0, 0, false)])
            .await
            .expect("enqueue");
        f.checkpoint(false).await.expect("checkpoint");
    }
    {
        let f = Frontier::open(10, false, Some(dir.path())).expect("open 2");
        assert!(f.resumed());
        let peeked = f.peek_next().await.expect("peek").expect("persisted");
        assert_eq!(peeked.url, "https://example.com/persist");
    }
}

#[tokio::test]
async fn frontier_redb_deduplicates_across_batches() {
    let dir = tempfile::tempdir().expect("tempdir");
    let f = Frontier::open(10, false, Some(dir.path())).expect("open redb");
    let (e1, d1) = f
        .enqueue_batch([("https://example.com/dup?b=2&a=1".to_string(), 0, 0, false)])
        .await
        .expect("b1");
    let (e2, d2) = f
        .enqueue_batch([("HTTP://example.com/dup?a=1&b=2".to_string(), 0, 0, false)])
        .await
        .expect("b2");
    assert_eq!((e1, d1), (1, 0));
    assert_eq!((e2, d2), (1, 0)); // http != https
    let (e3, d3) = f
        .enqueue_batch([("https://example.com/dup?a=1&b=2#h".to_string(), 0, 0, false)])
        .await
        .expect("b3");
    assert_eq!((e3, d3), (0, 1));
}

#[test]
fn url_hash_hex_is_64_lowercase_chars_and_deterministic() {
    let h1 = url_hash("https://example.com/");
    let h2 = url_hash("https://example.com/");
    assert_eq!(h1, h2);
    let hex = url_hash_hex(&h1);
    assert_eq!(hex.len(), 64);
    assert!(
        hex.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );
}

// ===========================================================================
// 4. url_norm: traps, dot-only hosts, tracking params, encoding, provenance
// ===========================================================================

#[test]
fn url_norm_rejects_dot_only_hosts_across_helpers() {
    for bad in [
        "https://./path",
        "https://.../a/b",
        "http://./",
        "https://./?utm_source=x",
    ] {
        assert_eq!(canonicalize_url(bad, false), None, "canonicalize {bad}");
        assert_eq!(normalize_url_strip_tracking(bad), None, "normalize {bad}");
        assert_eq!(host_key(bad), None, "host_key {bad}");
        assert!(is_crawl_trap(bad), "trap {bad}");
    }
}

#[test]
fn url_norm_rejects_non_http_schemes() {
    for bad in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "ftp://example.com/file",
        "data:text/html,<h1>hi</h1>",
        "mailto:test@example.com",
        "tel:+1234567890",
    ] {
        assert_eq!(canonicalize_url(bad, false), None, "canonicalize {bad}");
        assert_eq!(normalize_url_strip_tracking(bad), None, "normalize {bad}");
        assert!(is_crawl_trap(bad), "trap {bad}");
    }
}

#[test]
fn url_norm_removes_default_ports_and_lowercases_host() {
    assert_eq!(
        canonicalize_url("HTTP://EXAMPLE.COM:80/a", false).as_deref(),
        Some("http://example.com/a")
    );
    assert_eq!(
        canonicalize_url("HTTPS://EXAMPLE.COM:443/a", false).as_deref(),
        Some("https://example.com/a")
    );
    assert_eq!(
        canonicalize_url("https://EXAMPLE.COM:8443/a", false).as_deref(),
        Some("https://example.com:8443/a")
    );
}

#[test]
fn url_norm_same_host_handles_trailing_dot_and_ipv6() {
    assert!(same_host("https://EXAMPLE.com./a", "http://example.com/b"));
    assert!(same_host("http://[::1]:8080/a", "http://[::1]/b"));
    assert!(!same_host("https://a.example/", "https://b.example/"));
    assert!(!same_host("not-a-url", "https://example.com/"));
}

#[test]
fn url_norm_strips_all_builtin_tracking_params() {
    for param in [
        "utm_source=nl",
        "utm_medium=email",
        "utm_campaign=launch",
        "fbclid=abc",
        "gclid=def",
        "dclid=ghi",
        "gbraid=jkl",
        "wbraid=mno",
        "msclkid=pqr",
        "mc_cid=stu",
        "mc_eid=vwx",
        "igshid=yz",
        "ref_src=tw",
        "ref_url=home",
        "mkt_tok=123",
    ] {
        let raw = format!("https://example.com/post/?{param}&id=7#frag");
        assert_eq!(
            normalize_url_strip_tracking(&raw).as_deref(),
            Some("https://example.com/post?id=7"),
            "param {param} should be stripped"
        );
    }
}

#[test]
fn url_norm_preserves_root_slash_and_trims_non_root_trailing_slash() {
    assert_eq!(
        normalize_url_strip_tracking("https://example.com/").as_deref(),
        Some("https://example.com/")
    );
    assert_eq!(
        normalize_url_strip_tracking("https://example.com/docs///").as_deref(),
        Some("https://example.com/docs")
    );
}

#[test]
fn url_norm_trap_empty_and_overlong_urls() {
    assert!(is_crawl_trap(""));
    assert!(is_crawl_trap("   "));
    assert!(is_crawl_trap(&format!(
        "https://example.com/{}",
        "a".repeat(2050)
    )));
}

#[test]
fn url_norm_trap_path_depth_limit() {
    let ok = format!(
        "https://example.com/{}",
        (1..=12)
            .map(|i| format!("s{i}"))
            .collect::<Vec<_>>()
            .join("/")
    );
    let deep = format!(
        "https://example.com/{}",
        (1..=13)
            .map(|i| format!("s{i}"))
            .collect::<Vec<_>>()
            .join("/")
    );
    assert!(!is_crawl_trap(&ok));
    assert!(is_crawl_trap(&deep));
}

#[test]
fn url_norm_trap_query_param_count_limit() {
    let ok = format!(
        "https://example.com/s?{}",
        (1..=12)
            .map(|i| format!("k{i}=v{i}"))
            .collect::<Vec<_>>()
            .join("&")
    );
    let too_many = format!(
        "https://example.com/s?{}",
        (1..=13)
            .map(|i| format!("k{i}=v{i}"))
            .collect::<Vec<_>>()
            .join("&")
    );
    assert!(!is_crawl_trap(&ok));
    assert!(is_crawl_trap(&too_many));
}

#[test]
fn url_norm_trap_session_id_variants() {
    for url in [
        "https://example.com/home;jsessionid=ABC",
        "https://example.com/home;phpsessid=XYZ",
        "https://example.com/?jsessionid=1",
        "https://example.com/?PHPSESSID=1",
        "https://example.com/?aspsessionid=1",
        "https://example.com/?sessionid=1",
        "https://example.com/?session_id=1",
        "https://example.com/?sessid=1",
        "https://example.com/?sid=1",
        "https://example.com/?cfid=1",
        "https://example.com/?cftoken=1",
    ] {
        assert!(is_crawl_trap(url), "expected session trap: {url}");
    }
}

#[test]
fn url_norm_trap_action_params() {
    for url in [
        "https://example.com/post?replytocom=12",
        "https://example.com/item?add-to-cart=9",
        "https://example.com/item?add_to_cart=9",
        "https://example.com/doc?print=1",
        "https://example.com/doc?share=tw",
        "https://example.com/wiki?oldid=5",
        "https://example.com/wiki?diff=prev",
        "https://example.com/wiki?action=edit",
        "https://example.com/wiki?action=history",
        "https://example.com/wiki?action=diff",
        "https://example.com/wiki?action=raw",
    ] {
        assert!(is_crawl_trap(url), "expected action trap: {url}");
    }
}

#[test]
fn url_norm_trap_pagination_boundaries() {
    assert!(!is_crawl_trap("https://example.com/items?page=50"));
    assert!(is_crawl_trap("https://example.com/items?page=51"));
    assert!(!is_crawl_trap("https://example.com/items/page/50"));
    assert!(is_crawl_trap("https://example.com/items/page/51"));
    assert!(!is_crawl_trap("https://example.com/items?offset=999"));
    assert!(is_crawl_trap("https://example.com/items?offset=1000"));
    assert!(is_crawl_trap("https://example.com/items/offset/1000"));
    assert!(is_crawl_trap("https://example.com/items?start=1000"));
    assert!(is_crawl_trap("https://example.com/items?skip=1000"));
}

#[test]
fn url_norm_trap_repeated_segments() {
    assert!(is_crawl_trap("https://example.com/ab/ab/ab"));
    assert!(is_crawl_trap("https://example.com/a/b/a/b"));
    assert!(is_crawl_trap("https://example.com/a/b/c/a/b/c"));
    assert!(is_crawl_trap("https://example.com/foo/bar/foo/baz/foo"));
}

#[test]
fn url_norm_trap_calendar_and_facets() {
    assert!(!is_crawl_trap("https://example.com/2026/05/12/release"));
    assert!(!is_crawl_trap("https://example.com/archive?year=2026"));
    assert!(is_crawl_trap("https://example.com/calendar?month=2026-01"));
    assert!(is_crawl_trap("https://example.com/cal?day=15"));
    assert!(is_crawl_trap(
        "https://example.com/events?year=2026&month=05"
    ));
    assert!(is_crawl_trap(
        "https://example.com/s?filter=a&sort=b&color=c&size=d"
    ));
    assert!(is_crawl_trap(
        "https://example.com/s?filter_a=1&filter_b=2&attribute_c=3&p_n_d=4"
    ));
    assert!(is_crawl_trap("https://example.com/s?tag=a&tag=b&tag=c"));
}

#[test]
fn url_norm_strip_tracking_bounded_utf8_safe_truncation() {
    let url = format!("https://example.com/p?q={}", "é".repeat(3000));
    let out = strip_tracking_params_bounded(&url, &[]);
    assert!(out.len() <= MAX_BOUNDED_URL_LEN);
    assert!(std::str::from_utf8(out.as_bytes()).is_ok());
}

#[test]
fn url_norm_strip_tracking_bounded_preserves_percent_encoded_values() {
    let url = "https://example.com/search?q=hello%20world%26more&utm_source=x&pk_a=1";
    assert_eq!(
        strip_tracking_params_bounded(url, &["pk_*"]),
        "https://example.com/search?q=hello+world%26more"
    );
}

#[test]
fn url_norm_provenance_merge_and_fallback_rules() {
    let mut a = UrlProvenance::new(false, "hn");
    let b = UrlProvenance::new(true, "rss");
    assert!(!a.can_dedup_with(&b));
    assert_eq!(
        b.dedup_key("https://feed.test/", "item-1"),
        Some("fallback:item-1".to_string())
    );
    assert_eq!(b.dedup_key("https://feed.test/", ""), None);
    a.merge_from(&b);
    assert!(a.url_is_fallback);
    a.merge_source("  ");
    a.merge_source("hn");
    assert_eq!(a.merged_sources, vec!["hn", "rss"]);
}

// ===========================================================================
// 5. throttle: soft-429 detection & Retry-After parsing fault matrix
// ===========================================================================

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bs_crawl::discover::{is_spa_shell, mine_form_endpoints, mine_js_endpoints};
use bs_crawl::throttle::{SoftBlockReason, detect_soft_429, parse_retry_after};

#[test]
fn throttle_soft_429_ignores_non_200_statuses() {
    for status in [0, 201, 204, 301, 403, 404, 429, 500, 503] {
        assert_eq!(
            detect_soft_429(status, b"too many requests", Some(10_000)),
            None
        );
    }
}

#[test]
fn throttle_soft_429_ignores_empty_body() {
    assert_eq!(detect_soft_429(200, b"", Some(10_000)), None);
    assert_eq!(detect_soft_429(200, b"", None), None);
}

#[test]
fn throttle_soft_429_body_size_collapse_triggers_at_10x_ratio() {
    let body = vec![b'x'; 500];
    assert_eq!(
        detect_soft_429(200, &body, Some(5_000)),
        Some(SoftBlockReason::BodySizeCollapse)
    );
    assert_eq!(detect_soft_429(200, &body, Some(4_999)), None);
}

#[test]
fn throttle_soft_429_no_collapse_when_baseline_below_min() {
    let body = b"ok";
    assert_eq!(detect_soft_429(200, body, Some(2_047)), None);
}

#[test]
fn throttle_soft_429_no_collapse_when_body_at_or_above_1024_bytes() {
    let body = vec![b'a'; 1_024];
    assert_eq!(detect_soft_429(200, &body, Some(50_000)), None);
}

#[test]
fn throttle_soft_429_detects_rate_limit_phrases() {
    for phrase in [
        "Too Many Requests",
        "Rate Limit Exceeded",
        "rate-limit exceeded",
        "Please verify you are a human",
        "Verify you are human",
        "Attention Required! | Cloudflare",
        "Just a moment...",
        "Checking your browser before accessing",
        "Unusual traffic from your computer",
        "Enable JavaScript and cookies to continue",
        "Pardon our interruption",
        "Access Denied",
    ] {
        let hit = detect_soft_429(200, phrase.as_bytes(), None);
        assert!(
            matches!(hit, Some(SoftBlockReason::InterstitialPhrase(_))),
            "expected interstitial match for: {phrase}"
        );
    }
}

#[test]
fn throttle_soft_429_skips_phrase_scan_for_large_article_body() {
    let mut article = "hello world ".repeat(3_000); // > 32 KiB
    article.push_str("too many requests");
    assert_eq!(detect_soft_429(200, article.as_bytes(), None), None);
}

#[test]
fn throttle_retry_after_parses_delta_seconds_and_clamps() {
    let now = SystemTime::now();
    assert_eq!(
        parse_retry_after(&[("Retry-After".into(), "5".into())], now),
        Some(Duration::from_secs(5))
    );
    assert_eq!(
        parse_retry_after(&[("retry-after".into(), "0".into())], now),
        Some(Duration::from_secs(0))
    );
    assert_eq!(
        parse_retry_after(&[("RETRY-AFTER".into(), "-10".into())], now),
        Some(Duration::from_secs(0))
    );
    assert_eq!(
        parse_retry_after(&[("Retry-After".into(), "99999999".into())], now),
        Some(Duration::from_secs(86_400))
    );
}

#[test]
fn throttle_retry_after_rejects_nan_inf_empty_and_missing() {
    let now = SystemTime::now();
    assert_eq!(parse_retry_after(&[], now), None);
    assert_eq!(
        parse_retry_after(&[("Retry-After".into(), "  ".into())], now),
        None
    );
    assert_eq!(
        parse_retry_after(&[("Retry-After".into(), "NaN".into())], now),
        None
    );
    assert_eq!(
        parse_retry_after(&[("Retry-After".into(), "inf".into())], now),
        None
    );
    assert_eq!(
        parse_retry_after(&[("Retry-After".into(), "not-a-date".into())], now),
        None
    );
}

#[test]
fn throttle_retry_after_parses_imf_fixdate_in_past_as_zero() {
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let headers = vec![(
        "Retry-After".to_string(),
        "Sun, 06 Nov 1994 08:49:37 GMT".to_string(),
    )];
    assert_eq!(
        parse_retry_after(&headers, now),
        Some(Duration::from_secs(0))
    );
}

#[test]
fn throttle_retry_after_parses_rfc850_date_format() {
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let headers = vec![(
        "Retry-After".to_string(),
        "Sunday, 06-Nov-94 08:49:37 GMT".to_string(),
    )];
    assert_eq!(
        parse_retry_after(&headers, now),
        Some(Duration::from_secs(0))
    );
}

#[test]
fn throttle_retry_after_parses_asctime_format() {
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let headers = vec![(
        "Retry-After".to_string(),
        "Sun Nov  6 08:49:37 1994".to_string(),
    )];
    assert_eq!(
        parse_retry_after(&headers, now),
        Some(Duration::from_secs(0))
    );
}

// ===========================================================================
// 6. discover: JS endpoint mining, form extraction, SPA shell detection
// ===========================================================================

#[test]
fn discover_mine_js_endpoints_extracts_quoted_api_routes_and_dedups() {
    let js = r#"
        fetch("/api/v1/users");
        axios.get('/api/v1/users');
        const g = `/graphql/query`;
        const rel = "//cdn.example.com/skip.js";
        const tpl = `/api/${id}`;
    "#;
    let found = mine_js_endpoints(js);
    assert!(found.contains(&"/api/v1/users".to_string()));
    assert!(found.contains(&"/graphql/query".to_string()));
    assert!(!found.iter().any(|e| e.starts_with("//")));
    assert!(!found.iter().any(|e| e.contains("${")));
    assert_eq!(found.iter().filter(|e| *e == "/api/v1/users").count(), 1);
}

#[test]
fn discover_mine_js_endpoints_ignores_unterminated_quotes_and_escaped_quotes() {
    let js = r#"const a = "/api/ok\"x"; const b = "/api/unterminated"#;
    let found = mine_js_endpoints(js);
    assert!(!found.contains(&"/api/unterminated".to_string()));
}

#[test]
fn discover_mine_js_endpoints_empty_input_returns_empty() {
    assert!(mine_js_endpoints("").is_empty());
}

#[test]
fn discover_mine_js_endpoints_rejects_markup_and_whitespace_strings() {
    let js = r#"const a = "/not valid"; const b = "/bad<script>"; const c = "/ok/route";"#;
    let found = mine_js_endpoints(js);
    assert!(found.contains(&"/ok/route".to_string()));
    assert!(!found.contains(&"/not valid".to_string()));
    assert!(!found.contains(&"/bad<script>".to_string()));
}

#[test]
fn discover_mine_form_endpoints_extracts_action_and_default_get_method() {
    let html = r#"
        <form action="/search"><input name="q"></form>
        <form method="post" action="/login"><input name="u"></form>
    "#;
    let forms = mine_form_endpoints(html);
    assert_eq!(forms.len(), 2);
    assert_eq!(forms[0].action, "/search");
    assert_eq!(forms[0].method, "GET");
    assert_eq!(forms[1].action, "/login");
    assert_eq!(forms[1].method, "POST");
}

#[test]
fn discover_mine_form_endpoints_empty_html_returns_empty() {
    assert!(mine_form_endpoints("").is_empty());
    assert!(mine_form_endpoints("<p>no forms</p>").is_empty());
}

#[test]
fn discover_is_spa_shell_detects_empty_root_shell() {
    let spa = format!(
        r#"<html><head><script src="/app.js"></script>{}</head><body><div id="root"></div></body></html>"#,
        "<meta name='x' content='y'>".repeat(30)
    );
    assert!(is_spa_shell(&spa));
}

#[test]
fn discover_is_spa_shell_returns_false_for_content_rich_page() {
    let html =
        "<html><body><article>".to_owned() + &"word ".repeat(200) + "</article></body></html>";
    assert!(!is_spa_shell(&html));
}

// ===========================================================================
// 7. Extra ClearURLs & url_norm boundary cases
// ===========================================================================

#[test]
fn clearurls_handles_multiple_global_prefixes_simultaneously() {
    let raw = br#"{"providers":{"globalRules":{"rules":["pk_.*","mtm_.*","hsa_.*","yclid"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    let url = "https://example.com/a?pk_1=x&mtm_2=y&hsa_3=z&yclid=9&keep=ok";
    assert_eq!(rs.clean_url(url), "https://example.com/a?keep=ok");
}

#[test]
fn clearurls_handles_empty_providers_map_gracefully() {
    let raw = br#"{"providers":{}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(
        rs.clean_url("https://example.com/?utm_source=x&id=1"),
        "https://example.com/?id=1"
    );
}

#[test]
fn clearurls_preserves_query_when_only_non_matching_params_present() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert_eq!(
        rs.clean_url("https://example.com/search?q=rust&page=2&lang=en"),
        "https://example.com/search?q=rust&page=2&lang=en"
    );
}

#[test]
fn clearurls_strips_query_separator_when_all_params_removed() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert_eq!(
        rs.clean_url("https://example.com/post?utm_source=a&fbclid=b&ref_tag=c"),
        "https://example.com/post"
    );
}

#[test]
fn clearurls_ignores_wildcard_only_rule() {
    let raw = br#"{"providers":{"globalRules":{"rules":["*",".*","keep_rule"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(rs.stats().global_rule_count, 1);
    assert_eq!(
        rs.clean_url("https://example.com/?anything=1&keep_rule=2"),
        "https://example.com/?anything=1"
    );
}

#[test]
fn clearurls_handles_provider_with_empty_rules_and_only_redirections() {
    let raw = br#"{"providers":{"redir":{"urlPattern":"^https://r\\.test","redirections":["^https://r\\.test/\\?u=(.*)"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(rs.stats().provider_rule_count, 0);
    assert_eq!(rs.stats().redirections_ignored_count, 1);
    assert_eq!(
        rs.clean_url("https://r.test/?u=https%3A%2F%2Fevil.test"),
        "https://r.test/?u=https%3A%2F%2Fevil.test"
    );
}

#[test]
fn clearurls_handles_ipv6_url_without_panic() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert_eq!(
        rs.clean_url("http://[2001:db8::1]:8080/p?utm_source=x&ok=1"),
        "http://[2001:db8::1]:8080/p?ok=1"
    );
}

#[test]
fn url_norm_canonicalize_sorts_duplicate_query_keys_by_value() {
    assert_eq!(
        canonicalize_url("https://example.com/s?tag=z&tag=a&tag=m", false).as_deref(),
        Some("https://example.com/s?tag=a&tag=m&tag=z")
    );
}

#[test]
fn url_norm_canonicalize_preserves_fragment_when_requested() {
    assert_eq!(
        canonicalize_url("https://example.com/doc?b=2&a=1#sec", true).as_deref(),
        Some("https://example.com/doc?a=1&b=2#sec")
    );
}

#[test]
fn url_norm_canonicalize_strips_fragment_when_false() {
    assert_eq!(
        canonicalize_url("https://example.com/doc?b=2&a=1#sec", false).as_deref(),
        Some("https://example.com/doc?a=1&b=2")
    );
}

#[test]
fn url_norm_host_key_strips_brackets_and_trailing_dot() {
    assert_eq!(
        host_key("https://[2001:DB8::1]:443/").as_deref(),
        Some("2001:db8::1")
    );
    assert_eq!(
        host_key("https://EXAMPLE.ORG./path").as_deref(),
        Some("example.org")
    );
    assert_eq!(host_key("not a url"), None);
}

#[test]
fn url_norm_strip_tracking_bounded_non_http_returns_trimmed() {
    assert_eq!(
        strip_tracking_params_bounded("  ftp://example.com/a?utm_source=x  ", &["pk_*"]),
        "ftp://example.com/a?utm_source=x"
    );
}

#[test]
fn url_norm_strip_tracking_bounded_empty_input() {
    assert_eq!(strip_tracking_params_bounded("", &["utm_*"]), "");
    assert_eq!(strip_tracking_params_bounded("   ", &[]), "");
}

#[test]
fn url_norm_strip_tracking_bounded_case_insensitive_extra_keys() {
    assert_eq!(
        strip_tracking_params_bounded(
            "https://example.com/?FOO=1&BAR_baz=2&keep=3",
            &["foo", "bar_*"]
        ),
        "https://example.com/?keep=3"
    );
}

#[test]
fn url_norm_trap_single_char_repeated_segments_allowed() {
    assert!(!is_crawl_trap("https://example.com/a/b/c/d"));
}

#[test]
fn url_norm_trap_malformed_url_is_true() {
    assert!(is_crawl_trap("http://[invalid"));
    assert!(is_crawl_trap("://missing-scheme"));
}

#[test]
fn url_norm_provenance_permalink_dedup_normalizes_tracking() {
    let a = UrlProvenance::new(false, "feed-a");
    let b = UrlProvenance::new(false, "feed-b");
    assert_eq!(
        a.dedup_key("https://Example.com/post/?utm_source=hn#top", "1"),
        b.dedup_key("https://example.com/post", "2")
    );
}

#[test]
fn url_norm_provenance_fallback_cannot_dedup_with_self() {
    let fb = UrlProvenance::new(true, "rss");
    assert!(!fb.can_dedup_with(&fb));
}

#[test]
fn simhash_default_threshold_is_three() {
    let f = SimHashFilter::with_default_threshold(8);
    assert_eq!(f.threshold(), 3);
}

#[test]
fn simhash_large_document_does_not_overflow_weights() {
    let huge = "rust async crawler frontier dedup simhash ".repeat(2_000);
    let h = simhash64(&huge);
    assert_ne!(h, 0);
    assert_eq!(h, simhash64("rust async crawler frontier dedup simhash"));
}

#[test]
fn simhash_digits_are_tokenized_as_alphanumeric() {
    let a = simhash64("error 404 not found");
    let b = simhash64("error 500 not found");
    assert_ne!(a, 0);
    assert_ne!(b, 0);
    assert_ne!(a, b);
}

#[test]
fn frontier_url_hash_distinguishes_query_order_after_canonicalization() {
    let c1 = canonicalize_url("https://example.com/?b=2&a=1", false).expect("c1");
    let c2 = canonicalize_url("https://example.com/?a=1&b=2", false).expect("c2");
    assert_eq!(url_hash(&c1), url_hash(&c2));
}

#[tokio::test]
async fn frontier_memory_zero_capacity_clamps_to_one() {
    let f = Frontier::open(0, false, None).expect("open");
    let (enq, _) = f
        .enqueue_batch([
            ("https://example.com/1".to_string(), 0, 0, false),
            ("https://example.com/2".to_string(), 0, 0, false),
        ])
        .await
        .expect("enqueue");
    assert_eq!(enq, 1);
    assert_eq!(f.in_memory_queue_len().await, 1);
}

#[tokio::test]
async fn frontier_memory_empty_batch_returns_zero_zero() {
    let f = Frontier::open(10, false, None).expect("open");
    let res = f
        .enqueue_batch(std::iter::empty::<(String, usize, usize, bool)>())
        .await
        .expect("enqueue");
    assert_eq!(res, (0, 0));
}

#[tokio::test]
async fn frontier_memory_pop_empty_returns_none() {
    let f = Frontier::open(10, false, None).expect("open");
    assert!(f.pop_next().await.expect("pop").is_none());
}

#[tokio::test]
async fn frontier_redb_empty_checkpoint_does_not_panic() {
    let dir = tempfile::tempdir().expect("tempdir");
    let f = Frontier::open(10, false, Some(dir.path())).expect("open");
    f.checkpoint(true).await.expect("checkpoint");
    assert!(f.is_empty().await.expect("empty"));
}

// ===========================================================================
// 8. Additional focused ClearURLs, url_norm, simhash, throttle & discover faults
// ===========================================================================

#[test]
fn clearurls_redirection_disabled_even_when_multiple_providers_enable_force() {
    let raw = br#"{
        "providers": {
            "a": {"rules": ["x1"], "forceRedirection": true, "redirections": ["^https://a\\.test/(.*)"]},
            "b": {"rules": ["x2"], "forceRedirection": true, "redirections": ["^https://b\\.test/(.*)"]}
        }
    }"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert!(rs.redirections_disabled());
    assert_eq!(rs.stats().redirections_ignored_count, 4);
}

#[test]
fn clearurls_global_rule_strips_uppercase_param_name() {
    let raw = br#"{"providers":{"globalRules":{"rules":["mc_eid"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(
        rs.clean_url("https://example.com/?MC_EID=abc&keep=1"),
        "https://example.com/?keep=1"
    );
}

#[test]
fn clearurls_provider_key_with_dots_matches_exact_host() {
    let raw = br#"{"providers":{"news.example.org":{"rules":["n_track"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(
        rs.clean_url("https://news.example.org/a?n_track=1&id=2"),
        "https://news.example.org/a?id=2"
    );
}

#[test]
fn clearurls_non_http_scheme_with_query_stays_intact() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert_eq!(
        rs.clean_url("ftp://example.com/file?utm_source=x"),
        "ftp://example.com/file?utm_source=x"
    );
}

#[test]
fn clearurls_whitespace_around_url_is_trimmed() {
    let rs = ClearUrlsRuleset::from_runtime_json(BASIC_RULESET).expect("parse");
    assert_eq!(
        rs.clean_url("   https://example.com/p?utm_source=x&ok=1   "),
        "https://example.com/p?ok=1"
    );
}

#[test]
fn clearurls_rule_with_caret_and_dollar_anchors_matches_exact_param() {
    let raw = br#"{"providers":{"globalRules":{"rules":["^exact_only$"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(
        rs.clean_url("https://example.com/?exact_only=1&exact_only_more=2"),
        "https://example.com/?exact_only_more=2"
    );
}

#[test]
fn clearurls_rule_containing_backreference_is_safely_rejected() {
    let raw = br#"{"providers":{"globalRules":{"rules":["(foo)\\1","ok_key"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(rs.stats().global_rule_count, 1);
}

#[test]
fn clearurls_rule_containing_character_class_is_safely_rejected() {
    let raw = br#"{"providers":{"globalRules":{"rules":["utm_[a-z]+","safe_key"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(rs.stats().global_rule_count, 1);
}

#[test]
fn clearurls_empty_rule_string_is_ignored() {
    let raw = br#"{"providers":{"globalRules":{"rules":["","   ","keep_me"]}}}"#;
    let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse");
    assert_eq!(rs.stats().global_rule_count, 1);
}

#[test]
fn url_norm_canonicalize_empty_query_removed() {
    assert_eq!(
        canonicalize_url("https://example.com/path?", false).as_deref(),
        Some("https://example.com/path")
    );
}

#[test]
fn url_norm_normalize_removes_query_when_only_tracking_params() {
    assert_eq!(
        normalize_url_strip_tracking("https://example.com/a?utm_source=x&gclid=y").as_deref(),
        Some("https://example.com/a")
    );
}

#[test]
fn url_norm_trap_single_calendar_param_with_calendar_path_is_trap() {
    assert!(is_crawl_trap("https://example.com/calendar/2026?day=12"));
}

#[test]
fn url_norm_trap_two_calendar_params_without_calendar_path_is_trap() {
    assert!(is_crawl_trap("https://example.com/events?month=05&day=12"));
}

#[test]
fn url_norm_trap_three_duplicate_facet_keys_is_trap() {
    assert!(is_crawl_trap(
        "https://example.com/s?color=red&color=blue&color=green"
    ));
}

#[test]
fn url_norm_trap_two_duplicate_facet_keys_is_allowed() {
    assert!(!is_crawl_trap("https://example.com/s?color=red&color=blue"));
}

#[test]
fn url_norm_trap_three_distinct_facets_is_allowed() {
    assert!(!is_crawl_trap(
        "https://example.com/s?color=red&size=m&brand=acme"
    ));
}

#[test]
fn url_norm_trap_four_distinct_facets_is_trap() {
    assert!(is_crawl_trap(
        "https://example.com/s?color=red&size=m&brand=acme&sort=asc"
    ));
}

#[test]
fn url_norm_trap_non_numeric_page_param_is_allowed() {
    assert!(!is_crawl_trap("https://example.com/docs?page=overview"));
}

#[test]
fn url_norm_trap_action_view_is_allowed() {
    assert!(!is_crawl_trap("https://example.com/wiki?action=view"));
}

#[test]
fn url_norm_strip_tracking_bounded_trims_leading_amp_and_question_in_rules() {
    assert_eq!(
        strip_tracking_params_bounded("https://example.com/?a=1&b=2&c=3", &["?a", "&b"]),
        "https://example.com/?c=3"
    );
}

#[test]
fn url_norm_strip_tracking_bounded_ignores_empty_extra_key() {
    assert_eq!(
        strip_tracking_params_bounded("https://example.com/?keep=1", &["", "  ", "*"]),
        "https://example.com/?keep=1"
    );
}

#[test]
fn simhash_filter_exact_match_zero_threshold_rejects_one_bit_diff() {
    let mut f = SimHashFilter::new(0, 10);
    assert!(!f.check_and_insert_hash(0b1000));
    assert!(!f.check_and_insert_hash(0b1001));
    assert_eq!(f.len(), 2);
}

#[test]
fn simhash_filter_default_constructor_works_with_text() {
    let mut f = SimHashFilter::with_default_threshold(16);
    let doc = "bounded memory async web crawler rust safe code";
    assert!(!f.check_and_insert(doc));
    assert!(f.check_and_insert(doc));
}

#[test]
fn simhash64_punctuation_differences_do_not_change_hash() {
    let a = simhash64("hello, world! (test)");
    let b = simhash64("hello   world   test");
    assert_eq!(a, b);
}

#[test]
fn throttle_retry_after_parses_fractional_delta_seconds() {
    let now = SystemTime::now();
    let dur = parse_retry_after(&[("Retry-After".into(), "1.5".into())], now).expect("some");
    assert_eq!(dur, Duration::from_millis(1500));
}

#[test]
fn throttle_retry_after_parses_future_http_date_delta() {
    let now = UNIX_EPOCH + Duration::from_secs(784_111_777 - 10);
    let headers = vec![(
        "Retry-After".to_string(),
        "Sun, 06 Nov 1994 08:49:37 GMT".to_string(),
    )];
    let dur = parse_retry_after(&headers, now).expect("some");
    assert_eq!(dur, Duration::from_secs(10));
}

#[test]
fn throttle_soft_429_case_insensitive_phrase_detection() {
    assert!(matches!(
        detect_soft_429(200, b"JUST A MOMENT...", None),
        Some(SoftBlockReason::InterstitialPhrase(_))
    ));
}

#[test]
fn discover_mine_js_endpoints_ignores_static_asset_extensions() {
    let js = r#"const a = "/static/logo.png"; const b = "/api/items";"#;
    let found = mine_js_endpoints(js);
    assert!(found.contains(&"/api/items".to_string()));
    assert!(!found.contains(&"/static/logo.png".to_string()));
}

#[test]
fn discover_mine_form_endpoints_handles_uppercase_method_attr() {
    let html = r#"<form ACTION="/submit" METHOD="delete"></form>"#;
    let forms = mine_form_endpoints(html);
    assert_eq!(forms.len(), 1);
    assert_eq!(forms[0].action, "/submit");
    assert_eq!(forms[0].method, "DELETE");
}

#[test]
fn discover_is_spa_shell_handles_empty_html_and_text() {
    assert!(!is_spa_shell(""));
}

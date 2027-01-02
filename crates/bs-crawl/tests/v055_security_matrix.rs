#![forbid(unsafe_code)]
//! v0.5.5 comprehensive macro-expanded security matrix tests for `clearurls`, `robots`, and `throttle`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bs_crawl::clearurls::{ClearUrlsRuleset, MAX_RULESET_BYTES};
use bs_crawl::robots::RobotsRules;
use bs_crawl::throttle::parse_retry_after;

// ===========================================================================
// 1. clearurls
// ===========================================================================

fn google_ruleset() -> ClearUrlsRuleset {
    ClearUrlsRuleset::from_runtime_json(
        br#"{
            "providers": {
                "globalRules": {
                    "rules": ["utm_.*", "fbclid"],
                    "referralMarketing": ["ref"]
                },
                "google": {
                    "urlPattern": "^https?://.*google\\.com",
                    "rules": ["ved", "ei"],
                    "redirections": ["https?://www\\.google\\.com/url\\?q=([^&]+)"],
                    "forceRedirection": true
                }
            }
        }"#,
    )
    .expect("valid ruleset")
}

macro_rules! clearurls_dot_boundary_cases {
    ($($name:ident => ($url:expr, $should_strip_ved:expr);)+) => {
        $(
            #[test]
            fn $name() {
                let rs = google_ruleset();
                let cleaned = rs.clean_url($url);
                let has_ved = cleaned.contains("ved=");
                assert_eq!(has_ved, !$should_strip_ved, "url={:?} cleaned={:?}", $url, cleaned);
                assert!(cleaned.contains("q=rust"), "should preserve functional param q=rust: {cleaned}");
            }
        )+
    };
}

clearurls_dot_boundary_cases! {
    cu_exact_google => ("https://google.com/search?q=rust&ved=123", true);
    cu_sub_www_google => ("https://www.google.com/search?q=rust&ved=123", true);
    cu_deep_sub_google => ("https://a.b.google.com/search?q=rust&ved=123", true);
    cu_middle_google_uk => ("https://mail.google.co.uk/search?q=rust&ved=123", true);
    cu_upper_host_google => ("https://WWW.GOOGLE.COM/search?q=rust&ved=123", true);
    cu_evil_prefix_google => ("https://evilgoogle.com/search?q=rust&ved=123", false);
    cu_evil_suffix_google => ("https://googleevil.com/search?q=rust&ved=123", false);
    cu_evil_both_google => ("https://xgoogleevil.com/search?q=rust&ved=123", false);
    cu_other_domain => ("https://example.com/search?q=rust&ved=123", false);
    cu_sub_other_domain => ("https://not-google.example.com/search?q=rust&ved=123", false);
}

#[test]
fn cu_global_rules_and_referral_marketing_strip() {
    let rs = google_ruleset();
    let cleaned =
        rs.clean_url("https://example.com/page?id=7&utm_source=x&utm_medium=y&fbclid=z&ref=abc");
    assert!(cleaned.contains("id=7"));
    assert!(!cleaned.contains("utm_source="));
    assert!(!cleaned.contains("utm_medium="));
    assert!(!cleaned.contains("fbclid="));
    assert!(!cleaned.contains("ref="));
}

#[test]
fn cu_redirections_strictly_disabled_and_counted() {
    let rs = google_ruleset();
    assert!(rs.redirections_disabled());
    assert!(rs.stats().redirections_disabled);
    assert_eq!(rs.stats().redirections_ignored_count, 2); // 1 redirection + forceRedirection: true
    assert_eq!(rs.stats().provider_count, 2);

    let redirect_url = "https://www.google.com/url?q=https://evil.example/payload&ved=123";
    let cleaned = rs.clean_url(redirect_url);
    assert!(
        cleaned.starts_with("https://www.google.com/url?"),
        "must never unwrap redirect: {cleaned}"
    );
    assert!(!cleaned.contains("ved="));
}

#[test]
fn cu_queryless_fast_path_empty_and_fragment_question_mark() {
    let rs = google_ruleset();
    assert_eq!(rs.clean_url("   "), "");
    assert_eq!(
        rs.clean_url("  https://example.com/no-query#frag?utm_source=keep  "),
        "https://example.com/no-query#frag?utm_source=keep"
    );
}

macro_rules! cu_truncation_utf8_cases {
    ($($name:ident => ($prefix_len:expr, $ch:expr);)+) => {
        $(
            #[test]
            fn $name() {
                let rs = google_ruleset();
                let mut url = String::from("https://example.com/");
                while url.len() < $prefix_len {
                    url.push('a');
                }
                for _ in 0..20 {
                    url.push($ch);
                }
                assert!(url.len() > 4096);
                let out = rs.clean_url(&url);
                assert!(out.len() <= 4096, "len={} > 4096", out.len());
                assert!(std::str::from_utf8(out.as_bytes()).is_ok());
                assert!(out.starts_with("https://example.com/"));
            }
        )+
    };
}

cu_truncation_utf8_cases! {
    cu_trunc_ascii => (4096, 'z');
    cu_trunc_2byte_at_4095 => (4095, 'é');
    cu_trunc_3byte_at_4094 => (4094, '中');
    cu_trunc_3byte_at_4095 => (4095, '中');
    cu_trunc_4byte_emoji_at_4093 => (4093, '🦀');
    cu_trunc_4byte_emoji_at_4094 => (4094, '🦀');
    cu_trunc_4byte_emoji_at_4095 => (4095, '🦀');
}

#[test]
fn cu_exact_4096_bytes_not_truncated() {
    let rs = google_ruleset();
    let prefix = "https://example.com/";
    let url = format!("{prefix}{}", "a".repeat(4096 - prefix.len()));
    assert_eq!(url.len(), 4096);
    assert_eq!(rs.clean_url(&url).len(), 4096);
}

#[test]
fn cu_rejects_oversized_non_object_and_invalid_json() {
    let big = vec![b' '; MAX_RULESET_BYTES + 1];
    assert!(ClearUrlsRuleset::from_runtime_json(&big).is_err());
    assert!(ClearUrlsRuleset::from_runtime_json(b"[]").is_err());
    assert!(ClearUrlsRuleset::from_runtime_json(b"42").is_err());
    assert!(ClearUrlsRuleset::from_runtime_json(b"{bad").is_err());
}

#[test]
fn cu_skips_complex_regex_rules() {
    let rs = ClearUrlsRuleset::from_runtime_json(
        br#"{"providers":{"globalRules":{"rules":["(a+)+$","safe_key","prefix.*"]}}}"#,
    )
    .unwrap();
    assert_eq!(rs.stats().global_rule_count, 2);
}

// ===========================================================================
// 2. robots
// ===========================================================================

macro_rules! robots_ua_cases {
    ($($name:ident => ($robots:expr, $ua:expr, $path:expr, $allowed:expr);)+) => {
        $(
            #[test]
            fn $name() {
                let rules = RobotsRules::parse($robots, $ua);
                assert_eq!(rules.is_allowed($path), $allowed, "ua={:?} path={:?}", $ua, $path);
            }
        )+
    };
}

robots_ua_cases! {
    rb_slash_token_direct => ("User-agent: BeastSearchBot\nDisallow: /private/\n", "BeastSearchBot/1.0", "/private/x", false);
    rb_slash_token_embedded => ("User-agent: BeastSearchBot\nDisallow: /private/\n", "Mozilla/5.0 (compatible; BeastSearchBot/1.0; +https://ex)", "/private/x", false);
    rb_slash_token_case_insensitive => ("User-agent: beastsearchbot\nDisallow: /private/\n", "BEASTSEARCHBOT/2.0", "/private/x", false);
    rb_specific_beats_wildcard => ("User-agent: *\nDisallow: /\n\nUser-agent: BeastBot\nAllow: /\n", "BeastBot/1.0", "/anything", true);
    rb_longest_ua_beats_shorter => ("User-agent: Bot\nDisallow: /\n\nUser-agent: BeastBot\nAllow: /\n", "BeastBot/1.0", "/ok", true);
    rb_fallback_to_wildcard => ("User-agent: OtherBot\nDisallow: /\n\nUser-agent: *\nDisallow: /secret\n", "BeastBot/1.0", "/public", true);
    rb_fallback_to_wildcard_blocks => ("User-agent: OtherBot\nDisallow: /\n\nUser-agent: *\nDisallow: /secret\n", "BeastBot/1.0", "/secret/1", false);
    rb_empty_ua_uses_wildcard => ("User-agent: BeastBot\nAllow: /\n\nUser-agent: *\nDisallow: /admin\n", "", "/admin", false);
    rb_no_matching_group_allows => ("User-agent: OnlyBot\nDisallow: /\n", "BeastBot/1.0", "/page", true);
}

#[test]
fn rb_duplicate_wildcard_blocks_merge_rules_and_max_delays() {
    let raw = "\u{feff}# leading comment\n\
User-agent: *\n\
Disallow: /admin/\n\
Crawl-delay: 1.0\n\
Request-rate: 1/2\n\
\n\
User-agent: *\n\
Disallow: /private/\n\
Allow: /admin/public\n\
Crawl-delay: 3.5\n\
Request-rate: 1/5\n\
Sitemap: https://example.com/sitemap.xml\n\
Sitemap: https://example.com/sitemap.xml\n";
    let rules = RobotsRules::parse(raw, "AnyBot/1.0");
    assert!(!rules.is_allowed("/admin/secret"));
    assert!(rules.is_allowed("/admin/public"));
    assert!(!rules.is_allowed("/private/doc"));
    assert!(rules.is_allowed("/open"));
    assert_eq!(rules.min_delay(), Some(Duration::from_secs(5)));
    assert_eq!(rules.sitemaps(), &["https://example.com/sitemap.xml"]);
}

macro_rules! robots_precedence_cases {
    ($($name:ident => ($robots:expr, $path:expr, $allowed:expr);)+) => {
        $(
            #[test]
            fn $name() {
                let rules = RobotsRules::parse($robots, "Bot/1.0");
                assert_eq!(rules.is_allowed($path), $allowed, "path={:?}", $path);
            }
        )+
    };
}

robots_precedence_cases! {
    rb_allow_longer_wins => ("User-agent: *\nDisallow: /a/\nAllow: /a/b/\n", "/a/b/c", true);
    rb_disallow_longer_wins => ("User-agent: *\nAllow: /a/\nDisallow: /a/b/\n", "/a/b/c", false);
    rb_tie_favors_allow => ("User-agent: *\nDisallow: /same\nAllow: /same\n", "/same", true);
    rb_wildcard_middle => ("User-agent: *\nDisallow: /*.pdf$\n", "/docs/file.pdf", false);
    rb_wildcard_middle_miss => ("User-agent: *\nDisallow: /*.pdf$\n", "/docs/file.pdf?v=1", true);
    rb_wildcard_query => ("User-agent: *\nDisallow: /*?sort=\n", "/items?sort=asc", false);
    rb_end_anchor_exact => ("User-agent: *\nDisallow: /foo$\n", "/foo", false);
    rb_end_anchor_prefix_allowed => ("User-agent: *\nDisallow: /foo$\n", "/foobar", true);
    rb_empty_path_treated_as_root => ("User-agent: *\nDisallow: /$\n", "", false);
    rb_empty_disallow_allows_all => ("User-agent: *\nDisallow:\n", "/anything", true);
    rb_comment_stripped => ("User-agent: *\nDisallow: /secret # comment\n", "/secret", false);
}

#[test]
fn rb_crawl_delay_clamped_and_invalid_ignored() {
    let clamped = RobotsRules::parse("User-agent: *\nCrawl-delay: 9999\n", "Bot/1.0");
    assert_eq!(clamped.min_delay(), Some(Duration::from_secs(300)));

    let neg = RobotsRules::parse("User-agent: *\nCrawl-delay: -5\n", "Bot/1.0");
    assert_eq!(neg.min_delay(), None);

    let nan = RobotsRules::parse("User-agent: *\nCrawl-delay: NaN\n", "Bot/1.0");
    assert_eq!(nan.min_delay(), None);

    let inf = RobotsRules::parse("User-agent: *\nCrawl-delay: inf\n", "Bot/1.0");
    assert_eq!(inf.min_delay(), None);
}

// ===========================================================================
// 3. throttle (parse_retry_after)
// ===========================================================================

fn ra(val: &str, now: SystemTime) -> Option<Duration> {
    parse_retry_after(&[("Retry-After".to_string(), val.to_string())], now)
}

fn unix(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

macro_rules! retry_after_delta_cases {
    ($($name:ident => ($val:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(ra($val, unix(1_700_000_000)), $expected, "val={:?}", $val);
            }
        )+
    };
}

retry_after_delta_cases! {
    ra_zero => ("0", Some(Duration::from_secs(0)));
    ra_integer => ("3", Some(Duration::from_secs(3)));
    ra_fractional => ("2.5", Some(Duration::from_millis(2500)));
    ra_whitespace => ("  12  ", Some(Duration::from_secs(12)));
    ra_negative_clamped => ("-10", Some(Duration::from_secs(0)));
    ra_max_exact => ("86400", Some(Duration::from_secs(86_400)));
    ra_over_max_clamped => ("999999999", Some(Duration::from_secs(86_400)));
    ra_nan_ignored => ("NaN", None);
    ra_inf_ignored => ("inf", None);
    ra_neg_inf_ignored => ("-inf", None);
    ra_empty => ("", None);
    ra_garbage => ("not-a-date", None);
}

macro_rules! retry_after_http_date_cases {
    ($($name:ident => ($val:expr, $now_secs:expr, $expected:expr);)+) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(ra($val, unix($now_secs)), $expected, "val={:?}", $val);
            }
        )+
    };
}

retry_after_http_date_cases! {
    // Overflow & out-of-range years
    ra_year_huge_overflow => ("Sun, 06 Nov 99999999999999999 08:49:37 GMT", 1_700_000_000, None);
    ra_year_10000 => ("Sun, 06 Nov 10000 08:49:37 GMT", 1_700_000_000, None);
    ra_year_1969 => ("Sun, 06 Nov 1969 08:49:37 GMT", 1_700_000_000, None);
    ra_year_zero => ("Sun, 06 Nov 0000 08:49:37 GMT", 1_700_000_000, None);
    // Leap years
    ra_leap_2024_valid => ("Thu, 29 Feb 2024 00:00:10 GMT", 1_709_164_800, Some(Duration::from_secs(10)));
    ra_leap_2000_valid => ("Tue, 29 Feb 2000 00:00:00 GMT", 951_782_395, Some(Duration::from_secs(5)));
    ra_non_leap_2023_invalid => ("Wed, 29 Feb 2023 00:00:00 GMT", 1_700_000_000, None);
    ra_non_leap_2100_invalid => ("Mon, 29 Feb 2100 00:00:00 GMT", 1_700_000_000, None);
    // Invalid month / day / time
    ra_invalid_month => ("Sun, 06 Foo 2025 08:49:37 GMT", 1_700_000_000, None);
    ra_day_zero => ("Sun, 00 Jan 2025 08:49:37 GMT", 1_700_000_000, None);
    ra_day_32 => ("Sun, 32 Jan 2025 08:49:37 GMT", 1_700_000_000, None);
    ra_day_31_apr => ("Wed, 31 Apr 2025 08:49:37 GMT", 1_700_000_000, None);
    ra_hour_24 => ("Wed, 01 Jan 2025 24:00:00 GMT", 1_700_000_000, None);
    ra_min_60 => ("Wed, 01 Jan 2025 00:60:00 GMT", 1_700_000_000, None);
    ra_sec_60_leap_allowed => ("Wed, 31 Dec 1997 23:59:60 GMT", 883_612_790, Some(Duration::from_secs(10)));
    ra_sec_61_invalid => ("Wed, 31 Dec 1997 23:59:61 GMT", 883_612_790, None);
    // Formats: IMF-fixdate past/clamped, RFC 850, asctime
    ra_past_date_clamps_to_zero => ("Sun, 06 Nov 1994 08:49:37 GMT", 1_700_000_000, Some(Duration::from_secs(0)));
    ra_future_far_clamps_to_max => ("Wed, 01 Jan 2099 00:00:00 GMT", 1_700_000_000, Some(Duration::from_secs(86_400)));
    ra_rfc850_1994 => ("Sunday, 06-Nov-94 08:49:37 GMT", 784_111_770, Some(Duration::from_secs(7)));
    ra_rfc850_2025 => ("Wednesday, 01-Jan-25 00:00:05 GMT", 1_735_689_600, Some(Duration::from_secs(5)));
    ra_asctime => ("Thu Jan  1 00:00:15 1970", 5, Some(Duration::from_secs(10)));
}

#[test]
fn ra_missing_header_and_case_insensitivity() {
    assert_eq!(parse_retry_after(&[], unix(1_700_000_000)), None);
    let lower = vec![("retry-after".to_string(), "7".to_string())];
    assert_eq!(
        parse_retry_after(&lower, unix(1_700_000_000)),
        Some(Duration::from_secs(7))
    );
}

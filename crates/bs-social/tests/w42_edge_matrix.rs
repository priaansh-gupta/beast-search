#![forbid(unsafe_code)]
//! W42 Layer 0 edge-case matrix for `bs-social`.

use bs_social::deals::{filter_deals_by_max_price, is_blocked_coupon_farm};
use bs_social::markets::{decode_windows_1251, detect_portwatch_soft_429};
use bs_social::news_feeds::{parse_feed_entries_rs, parse_opml_bounded};
use bs_social::shop::{detect_gated_marketplace, parse_frankfurter_fx};
use bs_social::visas::is_official_gov_url;
use bs_social::youtube::{CaptionTrack, redact_caption_url};

// --- news_feeds (feed-rs + OPML quick-xml) ---

#[test]
fn news_feeds_parses_rss2_entries() {
    let rss = r#"<?xml version="1.0" encoding="UTF-8"?>
        <rss version="2.0"><channel><title>Demo</title>
        <item><title>Hello RSS</title><link>https://example.com/rss1</link><description>Summary</description></item>
        </channel></rss>"#;
    let entries = parse_feed_entries_rs(rss, "demo").unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].title, "Hello RSS");
}

#[test]
fn news_feeds_parses_atom_entries() {
    let atom = r#"<?xml version="1.0" encoding="UTF-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
        <title>Atom Demo</title>
        <entry><title>Hello Atom</title><id>tag:1</id><link href="https://example.com/atom1"/></entry>
        </feed>"#;
    let entries = parse_feed_entries_rs(atom, "demo").unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].title, "Hello Atom");
}

#[test]
fn news_feeds_parses_json_feed_entries() {
    let jf = r#"{
        "version": "https://jsonfeed.org/version/1.1",
        "title": "JSON Demo",
        "items": [{"id": "1", "title": "Hello JSON", "url": "https://example.com/json1"}]
    }"#;
    let entries = parse_feed_entries_rs(jf, "demo").unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].title, "Hello JSON");
}

#[test]
fn news_feeds_rejects_malformed_feed() {
    assert!(parse_feed_entries_rs("not a feed at all", "demo").is_err());
}

#[test]
fn news_feeds_opml_rejects_doctype_and_entity() {
    let dtd = r#"<!DOCTYPE opml [<!ENTITY xxe "boom">]><opml version="2.0"><body></body></opml>"#;
    assert!(parse_opml_bounded(dtd).is_err());
}

#[test]
fn news_feeds_opml_parses_valid_outline() {
    let opml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <opml version="2.0"><head><title>Feeds</title></head>
        <body><outline text="Tech" xmlUrl="https://example.com/feed.xml"/></body></opml>"#;
    let res = parse_opml_bounded(opml).unwrap();
    assert_eq!(res.feeds.len(), 1);
    assert_eq!(res.feeds[0].url, "https://example.com/feed.xml");
}

#[test]
fn news_feeds_opml_rejects_deeply_nested_outlines() {
    let mut xml = String::from(r#"<opml version="2.0"><body>"#);
    for _ in 0..40 {
        xml.push_str(r#"<outline text="n">"#);
    }
    for _ in 0..40 {
        xml.push_str("</outline>");
    }
    xml.push_str("</body></opml>");
    assert!(parse_opml_bounded(&xml).is_err());
}

// --- markets ---

#[test]
fn markets_decode_windows_1251_preserves_ascii_and_decodes_cyrillic() {
    assert_eq!(decode_windows_1251(b"Hello 123"), "Hello 123");
    // 0xCF 0xF0 0xE8 0xE2 0xE5 0xF2 == "Привет" in Windows-1251
    let decoded = decode_windows_1251(&[0xCF, 0xF0, 0xE8, 0xE2, 0xE5, 0xF2]);
    assert_eq!(decoded, "Привет");
}

#[test]
fn markets_detect_portwatch_soft_429_flags_rate_limit_json() {
    assert!(detect_portwatch_soft_429(
        r#"{"error":{"code":429,"message":"Rate limit exceeded"}}"#
    ));
    assert!(!detect_portwatch_soft_429(
        r#"{"features":[{"attributes":{"port":"Demo"}}]}"#
    ));
    assert!(!detect_portwatch_soft_429("   "));
}

// --- youtube CaptionTrack redaction ---

#[test]
fn youtube_redact_caption_url_strips_query_and_fragment() {
    let url = "https://www.youtube.com/api/timedtext?v=abc&signature=SUPERSECRET&expire=123#frag";
    let redacted = redact_caption_url(url);
    assert!(!redacted.contains("SUPERSECRET"));
    assert!(!redacted.contains("frag"));
    assert!(redacted.contains("www.youtube.com"));
}

#[test]
fn youtube_caption_track_debug_and_serialize_redact_base_url() {
    let track = CaptionTrack {
        language_code: "en".to_string(),
        name: Some("English".to_string()),
        is_asr: false,
        base_url: "https://www.youtube.com/api/timedtext?signature=TOPSECRETTOKEN999".to_string(),
    };
    let dbg = format!("{track:?}");
    assert!(!dbg.contains("TOPSECRETTOKEN999"));
    assert!(!track.redacted_base_url().contains("TOPSECRETTOKEN999"));
}

// --- shop FX & gated marketplaces ---

#[test]
fn shop_parse_frankfurter_fx_handles_valid_and_invalid_json() {
    let fx = parse_frankfurter_fx(
        r#"{"base":"USD","date":"2026-12-01","rates":{"EUR":0.9,"INR":84.0}}"#,
    )
    .unwrap();
    assert_eq!(fx.base, "USD");
    assert!(fx.rates.contains_key("EUR"));
    assert!(parse_frankfurter_fx("{bad").is_none());
}

#[test]
fn shop_detect_gated_marketplace_flags_known_retailers() {
    assert!(detect_gated_marketplace("https://www.amazon.com/dp/B000000").is_some());
    assert!(detect_gated_marketplace("https://www.amazon.co.jp/dp/B000000").is_some());
    assert!(detect_gated_marketplace("https://www.ebay.de/itm/123").is_some());
    assert!(detect_gated_marketplace("https://example-independent-shop.com/item").is_none());
}

// --- deals coupon-farm & max_price ---

#[test]
fn deals_blocks_coupon_farms_and_allows_legit_domains() {
    assert!(is_blocked_coupon_farm(
        "https://www.retailmenot.com/view/foo"
    ));
    assert!(is_blocked_coupon_farm("https://COUPONS.COM./deals"));
    assert!(!is_blocked_coupon_farm("https://www.cheapshark.com/deals"));
}

#[test]
fn deals_filter_by_max_price_handles_empty_and_invalid_bounds() {
    assert!(filter_deals_by_max_price(Vec::new(), 0.0).is_empty());
    assert!(filter_deals_by_max_price(Vec::new(), -1.0).is_empty());
    assert!(filter_deals_by_max_price(Vec::new(), f64::INFINITY).is_empty());
}

// --- visas is_official_gov_url ---

#[test]
fn visas_is_official_gov_url_enforces_exact_suffix_boundary() {
    assert!(is_official_gov_url(
        "https://travel.state.gov/visas",
        &[".gov"]
    ));
    assert!(is_official_gov_url(
        "https://www.gov.uk/standard-visitor",
        &[".gov.uk"]
    ));
    assert!(!is_official_gov_url(
        "https://evil.gov.example.com/visa",
        &[".gov"]
    ));
    assert!(!is_official_gov_url(
        "http://travel.state.gov/visas",
        &[".gov"]
    ));
    assert!(!is_official_gov_url("", &[".gov"]));
    assert!(!is_official_gov_url("https://travel.state.gov/visas", &[]));
}

#[test]
fn news_feeds_handles_empty_rss_channel() {
    let rss =
        r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Empty</title></channel></rss>"#;
    let entries = parse_feed_entries_rs(rss, "empty").unwrap();
    assert!(entries.is_empty());
}

#[test]
fn news_feeds_opml_rejects_entity_expansion() {
    let xml = r#"<opml version="2.0"><!ENTITY a "b"><body></body></opml>"#;
    assert!(parse_opml_bounded(xml).is_err());
}

#[test]
fn news_feeds_opml_handles_empty_body() {
    let xml = r#"<?xml version="1.0"?><opml version="2.0"><head/><body/></opml>"#;
    let res = parse_opml_bounded(xml).unwrap();
    assert!(res.feeds.is_empty());
}

#[test]
fn markets_decode_windows_1251_empty_slice() {
    assert_eq!(decode_windows_1251(&[]), "");
}

#[test]
fn markets_detect_portwatch_soft_429_flags_exceeded_message() {
    assert!(detect_portwatch_soft_429(
        r#"{"error":{"message":"Quota exceeded. Please try again later."}}"#
    ));
    assert!(!detect_portwatch_soft_429(r#"{"status":"ok"}"#));
}

#[test]
fn youtube_redact_caption_url_handles_url_without_query() {
    let url = "https://www.youtube.com/api/timedtext";
    assert_eq!(redact_caption_url(url), url);
}

#[test]
fn shop_parse_frankfurter_fx_handles_missing_rates() {
    assert!(parse_frankfurter_fx(r#"{"base":"USD"}"#).is_none());
    assert!(parse_frankfurter_fx("{}").is_none());
}

#[test]
fn shop_detect_gated_marketplace_handles_empty_and_subdomain() {
    assert!(detect_gated_marketplace("").is_none());
    assert!(detect_gated_marketplace("https://smile.amazon.com/dp/B123").is_some());
}

#[test]
fn deals_blocks_subdomain_of_coupon_farm() {
    assert!(is_blocked_coupon_farm("https://m.retailmenot.com/codes"));
    assert!(is_blocked_coupon_farm("https://www.groupon.com/coupons"));
}

#[test]
fn visas_is_official_gov_url_rejects_userinfo_and_non_https() {
    assert!(!is_official_gov_url(
        "https://travel.state.gov@evil.com/visa",
        &[".gov"]
    ));
    assert!(!is_official_gov_url(
        "ftp://travel.state.gov/visa",
        &[".gov"]
    ));
}

#![forbid(unsafe_code)]
//! Deterministic offline Layer 4 fault-matrix tests for `bs-social`.
//!
//! Covers:
//! - `news_feeds`: `feed-rs` RSS 2.0/Atom/JSON Feed valid + malformed/truncated/DTD/ENTITY/
//!   oversized/entity-encoded titles & summaries + OPML `quick-xml` DTD/entity/attr-entity/
//!   depth 16 vs 17/cap 25/non-HTTP/fallback/BOM.
//! - `safety`: soft-404 / cached-200-OK HTML guard across CPSC/NHTSA/openFDA/DailyMed/RxNorm/
//!   CFPB/NADAC/Health Canada/UK FSA recall & alert shapes.
//! - `markets`: `decode_windows_1251` full Cyrillic/punctuation/ASCII matrix, `PortWatch`
//!   soft-429 JSON variants, category/region/country validation, `route_markets` invariants.
//! - `youtube`: `CaptionTrack` redaction (`params`, `userinfo`, `#fragment`, `{:?}`), gating.
//! - `reddit_fallback`: `[]` vs `None`, depth/comment clamping, scripted async fallback.
//! - `shop`: FX cross-rate/NaN/INF/zero/unknown + gated marketplaces.
//! - `deals`: coupon-farm subdomain/port/trailing-dot/uppercase + `max_price` edge cases.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use bs_core::error::BeastError;
use bs_core::traits::{FetchRequest, FetchResponse, Fetcher};
use bs_social::deals::{
    DealCategory, DealItem, VerifiedStatus, filter_deals_by_max_price, is_blocked_coupon_farm,
};
use bs_social::markets::{
    MARKETS_DISCLAIMER, MarketCategory, MarketRegion, MarketsQuery, decode_windows_1251,
    detect_portwatch_soft_429, execute_markets_offline_or_stub, route_markets,
};
use bs_social::news_feeds::{
    MAX_FEED_BYTES, MAX_FEED_ENTRIES, MAX_FEEDS_PER_QUERY, MAX_OPML_DEPTH, parse_feed_entries_rs,
    parse_opml_bounded,
};
use bs_social::reddit::fetch_reddit_thread;
use bs_social::safety::{
    SafetyCategory, parse_cfpb_complaints_json, parse_cpsc_recall_json, parse_dailymed_spl_json,
    parse_health_canada_json, parse_nadac_json, parse_nhtsa_recalls_json,
    parse_openfda_enforcement_json, parse_rxnorm_drugs_json, parse_uk_fsa_alerts_json,
};
use bs_social::shop::{FxRates, detect_gated_marketplace, parse_frankfurter_fx};
use bs_social::youtube::{CaptionTrack, detect_player_gating, redact_caption_url};
use bytes::Bytes;
use serde_json::json;

struct ScriptedRedditFetcher {
    arctic_comments_body: String,
    pullpush_comment_hits: AtomicUsize,
}

impl ScriptedRedditFetcher {
    fn new(arctic_comments_body: impl Into<String>) -> Self {
        Self {
            arctic_comments_body: arctic_comments_body.into(),
            pullpush_comment_hits: AtomicUsize::new(0),
        }
    }

    fn json_response(url: String, body: String) -> FetchResponse {
        FetchResponse {
            url,
            status: 200,
            content_type: "application/json".to_string(),
            charset: Some("utf-8".to_string()),
            headers: Vec::new(),
            body: Bytes::from(body),
            title: None,
            text: None,
            elapsed_ms: 1,
        }
    }
}

#[async_trait]
impl Fetcher for ScriptedRedditFetcher {
    async fn fetch(&self, req: FetchRequest) -> bs_core::error::Result<FetchResponse> {
        let url = req.url;
        if url.contains("arctic-shift.photon-reddit.com/api/posts/search") {
            let post_json = json!({
                "data": [{
                    "id": "abc123",
                    "title": "Offline test post",
                    "author": "alice",
                    "subreddit": "rust",
                    "permalink": "/r/rust/comments/abc123/offline_test_post/",
                    "url": "https://www.reddit.com/r/rust/comments/abc123/offline_test_post/",
                    "selftext": "hello",
                    "score": 1,
                    "num_comments": 0,
                    "created_utc": 1_700_000_000.0
                }]
            })
            .to_string();
            return Ok(Self::json_response(url, post_json));
        }
        if url.contains("arctic-shift.photon-reddit.com/api/comments/search") {
            return Ok(Self::json_response(url, self.arctic_comments_body.clone()));
        }
        if url.contains("api.pullpush.io/reddit/search/comment/") {
            self.pullpush_comment_hits.fetch_add(1, Ordering::Relaxed);
            let comments_json = json!({
                "data": [{
                    "id": "c1",
                    "parent_id": "t3_abc123",
                    "author": "bob",
                    "body": "recovered from pullpush",
                    "score": 2,
                    "created_utc": 1_700_000_010.0
                }]
            })
            .to_string();
            return Ok(Self::json_response(url, comments_json));
        }
        // Fail primary reddit.com `.json` so fallback path executes deterministically.
        Err(BeastError::HttpStatus(403))
    }
}

// ===========================================================================
// Original 8 preserved tests
// ===========================================================================

#[test]
fn opml_bounded_rejects_doctype_and_entity_declarations() {
    let with_doctype = r#"<?xml version="1.0"?><!DOCTYPE opml [<!ELEMENT opml ANY>]><opml version="2.0"><body/></opml>"#;
    let err = parse_opml_bounded(with_doctype).expect_err("DOCTYPE must be rejected");
    assert!(err.to_string().contains("<!DOCTYPE"));

    let with_entity = r#"<?xml version="1.0"?><!ENTITY xxe SYSTEM "file:///etc/passwd"><opml version="2.0"><body/></opml>"#;
    let err = parse_opml_bounded(with_entity).expect_err("ENTITY must be rejected");
    assert!(err.to_string().contains("<!ENTITY"));
}

#[test]
fn opml_bounded_enforces_max_depth_16() {
    let mut xml = String::from(r#"<opml version="2.0"><body>"#);
    for i in 0..=MAX_OPML_DEPTH {
        xml.push_str(&format!(r#"<outline text="level-{i}">"#));
    }
    for _ in 0..=MAX_OPML_DEPTH {
        xml.push_str("</outline>");
    }
    xml.push_str("</body></opml>");

    let err = parse_opml_bounded(&xml).expect_err("depth > MAX_OPML_DEPTH must be rejected");
    assert!(err.to_string().contains("nesting depth"));
}

#[test]
fn opml_bounded_caps_feeds_at_25_and_reports_truncation() {
    let mut xml = String::from(r#"<opml version="2.0"><body>"#);
    for i in 0..(MAX_FEEDS_PER_QUERY + 5) {
        xml.push_str(&format!(
            r#"<outline type="rss" text="Feed {i}" xmlUrl="https://example.com/feed-{i}.xml" />"#
        ));
    }
    xml.push_str("</body></opml>");

    let parsed = parse_opml_bounded(&xml).expect("bounded OPML parses cleanly");
    assert_eq!(parsed.feeds.len(), MAX_FEEDS_PER_QUERY);
    assert_eq!(parsed.truncated_feed_cap, Some(MAX_FEEDS_PER_QUERY));
}

#[test]
fn portwatch_soft_429_detects_rate_limit_json_and_avoids_numeric_429_false_positive() {
    assert!(detect_portwatch_soft_429(
        r#"{"error":{"code":429,"message":"Too Many Requests"}}"#
    ));
    assert!(detect_portwatch_soft_429(
        r#"{"error":{"code":"429","details":["Quota exceeded for service"]}}"#
    ));
    assert!(detect_portwatch_soft_429(
        r#"{"message":"Rate limit exceeded, retry later"}"#
    ));

    // Legitimate JSON containing numeric 429 must NOT trigger a soft-429 false positive.
    assert!(!detect_portwatch_soft_429(
        r#"{"features":[{"attributes":{"portid":"port429","transit_calls":429,"tonnage":429000}}]}"#
    ));
    assert!(!detect_portwatch_soft_429(""));
}

#[tokio::test]
async fn reddit_archive_comments_empty_array_skips_pullpush_when_zero_comments() {
    let fetcher = Arc::new(ScriptedRedditFetcher::new(r#"{"data":[]}"#));
    let thread = fetch_reddit_thread(
        Arc::clone(&fetcher) as Arc<dyn Fetcher>,
        "https://www.reddit.com/r/rust/comments/abc123/offline_test_post/",
        4,
        20,
    )
    .await
    .expect("thread fetched via archive fallback");

    assert!(thread.comments.is_empty());
    assert_eq!(fetcher.pullpush_comment_hits.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn reddit_archive_comments_malformed_payload_falls_back_to_pullpush() {
    let fetcher = Arc::new(ScriptedRedditFetcher::new(r#"{"error":"rate_limited"}"#));
    let thread = fetch_reddit_thread(
        Arc::clone(&fetcher) as Arc<dyn Fetcher>,
        "https://www.reddit.com/r/rust/comments/abc123/offline_test_post/",
        4,
        20,
    )
    .await
    .expect("thread fetched via archive + pullpush fallback");

    assert_eq!(fetcher.pullpush_comment_hits.load(Ordering::Relaxed), 1);
    assert_eq!(thread.comments.len(), 1);
    assert_eq!(thread.comments[0].body, "recovered from pullpush");
}

#[test]
fn youtube_detect_player_gating_flags_login_challenge_and_potoken() {
    let login_player = json!({
        "playabilityStatus": {
            "status": "LOGIN_REQUIRED",
            "reason": "Sign in to confirm you're not a bot"
        },
        "captions": {
            "playerCaptionsTracklistRenderer": {
                "captionTracks": [{
                    "baseUrl": "https://www.youtube.com/api/timedtext?v=dQw4w9WgXcQ&lang=en&pot=abc",
                    "languageCode": "en"
                }]
            }
        }
    });
    let flags = detect_player_gating(&login_player, false);
    assert!(flags.auth_or_challenge_gated);
    assert!(flags.potoken_required);
    assert!(flags.reason.is_some());

    let clean_player = json!({
        "playabilityStatus": {
            "status": "OK"
        }
    });
    let ok_flags = detect_player_gating(&clean_player, false);
    assert!(!ok_flags.auth_or_challenge_gated);
    assert!(!ok_flags.potoken_required);

    let empty_caption_flags = detect_player_gating(&clean_player, true);
    assert!(!empty_caption_flags.auth_or_challenge_gated);
    assert!(empty_caption_flags.potoken_required);
}

#[test]
fn youtube_redact_caption_url_strips_sensitive_params_only() {
    let raw = "https://www.youtube.com/api/timedtext?v=dQw4w9WgXcQ&lang=en&sig=secret1&signature=secret2&ei=abc&expire=99999&sparams=ip%2Cexpire&ip=1.2.3.4&ipbits=0&key=yt8&fmt=json3";
    let redacted = redact_caption_url(raw);

    assert_eq!(
        redacted,
        "https://www.youtube.com/api/timedtext?v=dQw4w9WgXcQ&lang=en&fmt=json3"
    );
    for sensitive in [
        "secret1",
        "secret2",
        "ei=",
        "expire=",
        "sparams=",
        "ip=1.2.3.4",
        "ipbits=",
        "key=yt8",
    ] {
        assert!(
            !redacted.contains(sensitive),
            "sensitive token '{sensitive}' must be redacted from {redacted}"
        );
    }
}

// ===========================================================================
// 1. news_feeds: feed-rs & quick-xml OPML fault matrix
// ===========================================================================

#[test]
fn feed_rs_parses_rss2_with_entity_encoded_title_and_html_summary() {
    let rss = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel>
  <title>Tech</title><link>https://example.com/</link><description>Feed</description>
  <item>
    <title>R&amp;D &lt;Update&gt; &quot;2026&quot;</title>
    <link>https://example.com/item?a=1&amp;b=2</link>
    <description><![CDATA[<div><p>Hello <b>world</b> &amp; friends.</p></div>]]></description>
    <pubDate>Thu, 24 Dec 2026 12:00:00 +0000</pubDate>
  </item>
</channel></rss>"#;
    let items = parse_feed_entries_rs(rss, "tech").expect("parse rss2");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "R&D <Update> \"2026\"");
    assert_eq!(items[0].url, "https://example.com/item?a=1&b=2");
    assert!(!items[0].summary.contains("<p>"));
    assert!(items[0].summary.contains("Hello world & friends."));
}

#[test]
fn feed_rs_truncates_oversized_summary_to_400_chars() {
    let long_body = "x".repeat(1200);
    let rss = format!(
        r#"<rss version="2.0"><channel><title>T</title><link>https://e.test</link><description>D</description>
        <item><title>Long</title><link>https://e.test/1</link><description>{long_body}</description></item>
        </channel></rss>"#
    );
    let items = parse_feed_entries_rs(&rss, "long").expect("parse");
    assert!(items[0].summary.chars().count() <= 403);
}

#[test]
fn feed_rs_skips_empty_title_and_url_entry() {
    let rss = r#"<rss version="2.0"><channel><title>T</title><link>https://e.test</link><description>D</description>
      <item><description>no title or link</description></item>
      <item><title>Valid</title><link>https://e.test/ok</link></item>
    </channel></rss>"#;
    let items = parse_feed_entries_rs(rss, "skip").expect("parse");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Valid");
}

#[test]
fn feed_rs_parses_atom_with_bom_and_entity_summary() {
    let atom = "\u{feff}<?xml version=\"1.0\"?>\
<feed xmlns=\"http://www.w3.org/2005/Atom\">\
  <title>A</title><id>urn:uuid:11111111-1111-1111-1111-111111111111</id><updated>2026-12-25T00:00:00Z</updated>\
  <entry><title>Entry &amp; Title</title><id>urn:uuid:22222222-2222-2222-2222-222222222222</id>\
  <updated>2026-12-25T00:00:00Z</updated><link href=\"https://example.com/a\"/>\
  <summary>Fish &amp; Chips</summary><author><name>Bob</name></author></entry></feed>";
    let items = parse_feed_entries_rs(atom, "atom").expect("parse atom");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Entry & Title");
    assert_eq!(items[0].summary, "Fish & Chips");
    assert_eq!(items[0].author.as_deref(), Some("Bob"));
}

#[test]
fn feed_rs_parses_json_feed_1_1() {
    let jf = r#"{
        "version": "https://jsonfeed.org/version/1.1",
        "title": "JF",
        "items": [{
            "id": "1",
            "url": "https://example.com/jf/1",
            "title": "JF Title",
            "content_text": "Plain text content",
            "date_published": "2026-12-26T00:00:00Z",
            "authors": [{"name": "Carol"}]
        }]
    }"#;
    let items = parse_feed_entries_rs(jf, "jf").expect("parse json feed");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "JF Title");
    assert_eq!(items[0].author.as_deref(), Some("Carol"));
}

#[test]
fn feed_rs_rejects_empty_and_whitespace_inputs() {
    assert!(parse_feed_entries_rs("", "s").is_err());
    assert!(parse_feed_entries_rs("   \n\t ", "s").is_err());
    assert!(parse_feed_entries_rs("\u{feff}   ", "s").is_err());
}

#[test]
fn feed_rs_rejects_malformed_and_truncated_feeds() {
    for bad in [
        "plain text",
        "<rss version=\"2.0\"><channel><item><title>unclosed",
        "{\"version\": \"https://jsonfeed.org/version/1.1\", \"items\": [",
        "<html><body>not a feed</body></html>",
        "<<<>>>",
    ] {
        assert!(parse_feed_entries_rs(bad, "bad").is_err(), "bad: {bad}");
    }
}

#[test]
fn feed_rs_rejects_doctype_variants_and_entity_declarations() {
    for evil in [
        r#"<!DOCTYPE rss SYSTEM "http://evil.test/x"><rss version="2.0"><channel/></rss>"#,
        r#"<!doctype atom [<!ELEMENT a ANY>]><feed/>"#,
        r#"<! DOCTYPE rss><rss/>"#,
        r#"<rss><!ENTITY lol "lol"><channel/></rss>"#,
        r#"<rss><!entity xxe SYSTEM "file:///etc/passwd"><channel/></rss>"#,
    ] {
        let err = parse_feed_entries_rs(evil, "evil").expect_err("must reject DTD/ENTITY");
        assert!(
            err.to_string().contains("forbidden"),
            "evil: {evil}, err: {err}"
        );
    }
}

#[test]
fn feed_rs_rejects_oversized_payload_over_4_mib() {
    let huge = "a".repeat(MAX_FEED_BYTES + 1);
    let err = parse_feed_entries_rs(&huge, "huge").expect_err("must reject >4 MiB");
    assert!(err.to_string().contains("exceeds maximum size"));
}

#[test]
fn feed_rs_caps_entries_at_max_feed_entries() {
    let mut items = String::new();
    for i in 0..(MAX_FEED_ENTRIES + 15) {
        items.push_str(&format!(
            "<item><title>E{i}</title><link>https://e.test/{i}</link></item>"
        ));
    }
    let rss = format!(
        r#"<rss version="2.0"><channel><title>C</title><link>https://e.test</link><description>D</description>{items}</channel></rss>"#
    );
    assert_eq!(
        parse_feed_entries_rs(&rss, "cap").expect("parse").len(),
        MAX_FEED_ENTRIES
    );
}

#[test]
fn opml_rejects_body_and_attribute_custom_entities() {
    assert!(parse_opml_bounded(r#"<opml><body>&xxe;</body></opml>"#).is_err());
    assert!(
        parse_opml_bounded(
            r#"<opml><body><outline text="&evil;" xmlUrl="https://e.test/f.xml"/></body></opml>"#
        )
        .is_err()
    );
}

#[test]
fn opml_allows_standard_xml_and_numeric_entities() {
    let xml = r#"<opml><body><outline text="A &amp; B &lt;C&gt; &quot;D&quot; &apos;E&apos; &#65;" xmlUrl="https://e.test/f.xml?a=1&amp;b=2"/></body></opml>"#;
    let res = parse_opml_bounded(xml).expect("standard entities allowed");
    assert_eq!(res.feeds.len(), 1);
    assert_eq!(res.feeds[0].url, "https://e.test/f.xml?a=1&b=2");
}

#[test]
fn opml_exact_depth_16_passes_and_depth_17_fails() {
    let mut ok = String::from("<opml><body>");
    for i in 0..(MAX_OPML_DEPTH - 1) {
        ok.push_str(&format!(r#"<outline text="d{i}">"#));
    }
    ok.push_str(r#"<outline text="Leaf" xmlUrl="https://e.test/leaf.xml"/>"#);
    for _ in 0..(MAX_OPML_DEPTH - 1) {
        ok.push_str("</outline>");
    }
    ok.push_str("</body></opml>");
    assert_eq!(parse_opml_bounded(&ok).expect("depth 16 ok").feeds.len(), 1);

    let mut bad = String::from("<opml><body>");
    for i in 0..MAX_OPML_DEPTH {
        bad.push_str(&format!(r#"<outline text="d{i}">"#));
    }
    bad.push_str(r#"<outline text="TooDeep" xmlUrl="https://e.test/deep.xml"/>"#);
    for _ in 0..MAX_OPML_DEPTH {
        bad.push_str("</outline>");
    }
    bad.push_str("</body></opml>");
    assert!(parse_opml_bounded(&bad).is_err());
}

#[test]
fn opml_skips_non_http_schemes_and_tags_htmlurl_fallback() {
    let xml = r#"<opml><body>
        <outline text="Bad1" xmlUrl="javascript:alert(1)"/>
        <outline text="Bad2" xmlUrl="ftp://e.test/f.xml"/>
        <outline text="Bad3" xmlUrl="file:///etc/passwd"/>
        <outline text="Fb" htmlUrl="https://blog.e.test/"/>
    </body></opml>"#;
    let res = parse_opml_bounded(xml).expect("parse");
    assert_eq!(res.feeds.len(), 1);
    assert!(res.feeds[0].url_is_fallback);
    assert_eq!(res.feeds[0].url, "https://blog.e.test/");
}

#[test]
fn opml_rejects_malformed_unclosed_xml() {
    assert!(parse_opml_bounded("<opml><body><outline text=\"unclosed").is_err());
}

#[test]
fn opml_handles_utf8_bom_and_inherits_category() {
    let xml = "\u{feff}<opml><body><outline text=\"Science\"><outline text=\"Physics\" xmlUrl=\"https://e.test/p.xml\"/></outline></body></opml>";
    let res = parse_opml_bounded(xml).expect("parse");
    assert_eq!(res.feeds[0].category, "Science");
    assert_eq!(res.feeds[0].title, "Physics");
}

// ===========================================================================
// 2. safety: soft-404 / cached-200-OK HTML guard across recall/alert parsers
// ===========================================================================

const HTML_SOFT_404_SAMPLES: &[&str] = &[
    "<!DOCTYPE html><html><head><title>404 Not Found</title></head><body>Missing</body></html>",
    "<html><body>Just a moment... checking your browser</body></html>",
    "   \n\t  <HTML><HEAD><TITLE>Error</TITLE></HEAD></HTML>",
    "<!doctype html>\n<html lang=\"en\"><body>Access Denied</body></html>",
];

#[test]
fn safety_cpsc_rejects_soft_404_html() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(
            parse_cpsc_recall_json(html, 5).is_err(),
            "cpsc html: {html}"
        );
    }
    assert!(parse_cpsc_recall_json("[]", 5).expect("empty").is_empty());
    assert!(parse_cpsc_recall_json("{bad", 5).is_err());
}

#[test]
fn safety_nhtsa_rejects_soft_404_html() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(
            parse_nhtsa_recalls_json(html, 5).is_err(),
            "nhtsa html: {html}"
        );
    }
    assert!(
        parse_nhtsa_recalls_json(r#"{"results":[]}"#, 5)
            .expect("empty")
            .is_empty()
    );
    assert!(parse_nhtsa_recalls_json("{bad", 5).is_err());
}

#[test]
fn safety_openfda_rejects_soft_404_html() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(
            parse_openfda_enforcement_json(html, SafetyCategory::FoodRecall, 5).is_err(),
            "openfda html: {html}"
        );
    }
}

#[test]
fn safety_dailymed_rejects_soft_404_html() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(
            parse_dailymed_spl_json(html, 5).is_err(),
            "dailymed html: {html}"
        );
    }
}

#[test]
fn safety_rxnorm_rejects_soft_404_html() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(
            parse_rxnorm_drugs_json(html, 5).is_err(),
            "rxnorm html: {html}"
        );
    }
}

#[test]
fn safety_cfpb_rejects_soft_404_html() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(
            parse_cfpb_complaints_json(html, 5).is_err(),
            "cfpb html: {html}"
        );
    }
}

#[test]
fn safety_nadac_rejects_soft_404_html() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(parse_nadac_json(html, 5).is_err(), "nadac html: {html}");
    }
}

#[test]
fn safety_health_canada_rejects_soft_404_html() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(
            parse_health_canada_json(html, None, 5).is_err(),
            "hc html: {html}"
        );
    }
}

#[test]
fn safety_uk_fsa_rejects_soft_404_html() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(
            parse_uk_fsa_alerts_json(html, None, 5).is_err(),
            "fsa html: {html}"
        );
    }
}

#[test]
fn safety_cpsc_parses_valid_recall_and_skips_empty_title() {
    let json = r#"[
        {"Title": "   "},
        {
            "Title": "Toy Recall",
            "RecallNumber": "26-001",
            "URL": "https://www.cpsc.gov/Recalls/2026/toy",
            "RecallDate": "2026-01-10",
            "Description": "Choking hazard",
            "Manufacturers": [{"Name": "Acme Toys"}],
            "Hazards": [{"Name": "Choking"}]
        }
    ]"#;
    let out = parse_cpsc_recall_json(json, 10).expect("parse");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].title, "Toy Recall");
    assert_eq!(out[0].identifier.as_deref(), Some("26-001"));
    assert_eq!(out[0].firm_or_company.as_deref(), Some("Acme Toys"));
}

#[test]
fn safety_nhtsa_parses_valid_recall() {
    let json = r#"{"results":[{
        "Component": "AIR BAGS",
        "NHTSACampaignNumber": "26V001000",
        "ReportReceivedDate": "01/02/2026",
        "Summary": "Airbag inflator risk",
        "Manufacturer": "Example Motors"
    }]}"#;
    let out = parse_nhtsa_recalls_json(json, 10).expect("parse");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].title, "AIR BAGS");
    assert_eq!(out[0].identifier.as_deref(), Some("26V001000"));
    assert_eq!(
        out[0].url.as_deref(),
        Some("https://www.nhtsa.gov/recalls?nhtsaId=26V001000")
    );
}

// ===========================================================================
// 3. markets: windows-1251, PortWatch soft-429, category/region/routing
// ===========================================================================

#[test]
fn markets_windows_1251_empty_slice_returns_empty() {
    assert_eq!(decode_windows_1251(&[]), "");
}

#[test]
fn markets_windows_1251_ascii_00_to_7f_is_identity() {
    let ascii: Vec<u8> = (0x00..=0x7F).collect();
    let decoded = decode_windows_1251(&ascii);
    let expected: String = ascii.iter().map(|&b| char::from(b)).collect();
    assert_eq!(decoded, expected);
}

#[test]
fn markets_windows_1251_cyrillic_uppercase_c0_to_df() {
    let bytes: Vec<u8> = (0xC0..=0xDF).collect();
    assert_eq!(
        decode_windows_1251(&bytes),
        "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ"
    );
}

#[test]
fn markets_windows_1251_cyrillic_lowercase_e0_to_ff() {
    let bytes: Vec<u8> = (0xE0..=0xFF).collect();
    assert_eq!(
        decode_windows_1251(&bytes),
        "абвгдежзийклмнопрстуфхцчшщъыьэюя"
    );
}

#[test]
fn markets_windows_1251_decodes_punctuation_and_yo_letters() {
    assert_eq!(decode_windows_1251(&[0xA8, 0xB8]), "Ёё");
    assert_eq!(decode_windows_1251(&[0x88]), "€");
    assert_eq!(decode_windows_1251(&[0xAB, 0xBB]), "«»");
    assert_eq!(decode_windows_1251(&[0x96, 0x97]), "–—");
    assert_eq!(decode_windows_1251(&[0xB9]), "№");
    assert_eq!(decode_windows_1251(&[0x85]), "…");
    assert_eq!(decode_windows_1251(&[0xA9, 0xAE, 0x99]), "©®™");
    assert_eq!(decode_windows_1251(&[0xA7, 0xB1, 0xB0, 0xB5]), "§±°µ");
    assert_eq!(decode_windows_1251(&[0x93, 0x94, 0x95]), "“”•");
}

#[test]
fn markets_windows_1251_decodes_cbr_valcurs_xml_snippet() {
    // "Доллар США" in windows-1251
    let bytes = [0xC4, 0xEE, 0xEB, 0xEB, 0xE0, 0xF0, 0x20, 0xD1, 0xD8, 0xC0];
    assert_eq!(decode_windows_1251(&bytes), "Доллар США");
}

#[test]
fn markets_portwatch_soft_429_matrix_positives() {
    for payload in [
        r#"{"error":{"code":429,"message":"err"}}"#,
        r#"{"error":{"code":"429","message":"err"}}"#,
        r#"{"error":{"code":500,"message":"Too Many Requests"}}"#,
        r#"{"error":{"code":400,"message":"Rate limit exceeded"}}"#,
        r#"{"error":{"code":400,"message":"rate-limit hit"}}"#,
        r#"{"error":{"code":400,"details":["quota exceeded"]}}"#,
        r#"{"error":{"code":400,"details":"request throttled"}}"#,
        r#"{"message":"HTTP 429 from upstream"}"#,
        r#"{"message":"status 429 retry"}"#,
        "Error 429: too many requests",
    ] {
        assert!(
            detect_portwatch_soft_429(payload),
            "expected true: {payload}"
        );
    }
}

#[test]
fn markets_portwatch_soft_429_matrix_negatives() {
    for payload in [
        "",
        "   ",
        "{}",
        r#"{"error":{"code":500,"message":"Internal error"}}"#,
        r#"{"features":[{"attributes":{"portid":"port429","value":429,"sum":429000}}]}"#,
        r#"{"count":429}"#,
    ] {
        assert!(
            !detect_portwatch_soft_429(payload),
            "expected false: {payload}"
        );
    }
}

#[test]
fn markets_category_and_region_parse_aliases_and_reject_invalid() {
    assert_eq!(
        MarketCategory::parse("central-bank"),
        Some(MarketCategory::CentralBanks)
    );
    assert_eq!(
        MarketCategory::parse("FX"),
        Some(MarketCategory::CentralBanks)
    );
    assert_eq!(
        MarketCategory::parse("stocks"),
        Some(MarketCategory::Equities)
    );
    assert_eq!(
        MarketCategory::parse("edgar"),
        Some(MarketCategory::Filings)
    );
    assert_eq!(MarketCategory::parse("tvl"), Some(MarketCategory::Defi));
    assert_eq!(
        MarketCategory::parse("chokepoints"),
        Some(MarketCategory::Trade)
    );
    assert_eq!(
        MarketCategory::parse("ofac"),
        Some(MarketCategory::Sanctions)
    );
    assert_eq!(MarketCategory::parse("bogus"), None);

    assert_eq!(MarketRegion::parse("eu"), Some(MarketRegion::Europe));
    assert_eq!(MarketRegion::parse("apac"), Some(MarketRegion::AsiaPacific));
    assert_eq!(MarketRegion::parse("mena"), Some(MarketRegion::MiddleEast));
    assert_eq!(MarketRegion::parse("latam"), Some(MarketRegion::Americas));
    assert_eq!(MarketRegion::parse("mars"), None);
}

#[test]
fn markets_route_limit_zero_returns_empty_with_disclaimer() {
    let mut q = MarketsQuery::new("fx");
    q.limit = 0;
    let rep = route_markets(&q);
    assert!(rep.sources.is_empty());
    assert_eq!(rep.disclaimer, MARKETS_DISCLAIMER);
}

#[test]
fn markets_offline_stub_always_sets_offline_true_and_disclaimer() {
    let q = MarketsQuery::new("portwatch");
    let rep = execute_markets_offline_or_stub(&q);
    assert!(rep.offline);
    assert_eq!(rep.disclaimer, MARKETS_DISCLAIMER);
    assert!(
        rep.warnings
            .iter()
            .any(|w| w.contains("detect_portwatch_soft_429"))
    );
}

// ===========================================================================
// 4. youtube: CaptionTrack redaction (params, userinfo, fragment, Debug)
// ===========================================================================

#[test]
fn youtube_redact_strips_all_sensitive_query_params_case_insensitively() {
    let url = "https://www.youtube.com/api/timedtext?v=abc&SIG=1&Signature=2&LSIG=3&POT=4&TOKEN=5&AUTH=6&EI=7&EXPIRE=8&SPARAMS=9&IP=1.2.3.4&IPBITS=0&KEY=yt8&lang=en&fmt=json3&kind=asr";
    assert_eq!(
        redact_caption_url(url),
        "https://www.youtube.com/api/timedtext?v=abc&lang=en&fmt=json3&kind=asr"
    );
}

#[test]
fn youtube_redact_strips_userinfo_and_fragment() {
    let url = "https://user:secretpass@www.youtube.com/api/timedtext?v=abc&sig=leak#frag_secret";
    let redacted = redact_caption_url(url);
    assert_eq!(redacted, "https://www.youtube.com/api/timedtext?v=abc");
    assert!(!redacted.contains("secretpass"));
    assert!(!redacted.contains("user"));
    assert!(!redacted.contains("frag_secret"));
    assert!(!redacted.contains("leak"));
}

#[test]
fn youtube_redact_handles_queryless_and_empty_urls() {
    assert_eq!(redact_caption_url(""), "");
    assert_eq!(
        redact_caption_url("https://www.youtube.com/api/timedtext#frag"),
        "https://www.youtube.com/api/timedtext"
    );
}

#[test]
fn youtube_caption_track_debug_redacts_secrets_and_preserves_metadata() {
    let track = CaptionTrack {
        language_code: "en".to_owned(),
        name: Some("English".to_owned()),
        is_asr: true,
        base_url: "https://alice:pw@www.youtube.com/api/timedtext?v=xyz&lang=en&sig=TOPSECRET&pot=POTSECRET#FRAGSECRET".to_owned(),
    };
    let dbg = format!("{track:?}");
    assert!(dbg.contains("en"));
    assert!(dbg.contains("English"));
    assert!(dbg.contains("true"));
    for leak in ["alice", "pw@", "TOPSECRET", "POTSECRET", "FRAGSECRET"] {
        assert!(!dbg.contains(leak), "Debug leaked '{leak}' in {dbg}");
    }
}

#[test]
fn youtube_detect_player_gating_all_statuses() {
    for status in [
        "LOGIN_REQUIRED",
        "AGE_VERIFICATION_REQUIRED",
        "CONTENT_CHECK_REQUIRED",
    ] {
        let p = json!({"playabilityStatus": {"status": status}});
        assert!(
            detect_player_gating(&p, false).auth_or_challenge_gated,
            "status {status}"
        );
    }
    let bot_reason = json!({"playabilityStatus": {"status": "ERROR", "reason": "Sign in to confirm you're not a bot"}});
    assert!(detect_player_gating(&bot_reason, false).auth_or_challenge_gated);
    let ok_pot = json!({
        "playabilityStatus": {"status": "OK"},
        "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [{"baseUrl": "https://www.youtube.com/api/timedtext?pot=1", "languageCode": "en"}]}}
    });
    assert!(!detect_player_gating(&ok_pot, false).potoken_required);
}

// ===========================================================================
// 5. reddit fallback via public fetch_reddit_thread API (null / object / bad data)
// ===========================================================================

#[tokio::test]
async fn reddit_archive_comments_data_null_falls_back_to_pullpush() {
    let fetcher = Arc::new(ScriptedRedditFetcher::new(r#"{"data":null}"#));
    let thread = fetch_reddit_thread(
        Arc::clone(&fetcher) as Arc<dyn Fetcher>,
        "https://www.reddit.com/r/rust/comments/abc123/offline_test_post/",
        4,
        20,
    )
    .await
    .expect("thread fetched via pullpush fallback");
    assert_eq!(fetcher.pullpush_comment_hits.load(Ordering::Relaxed), 1);
    assert_eq!(thread.comments.len(), 1);
}

#[tokio::test]
async fn reddit_archive_comments_data_object_falls_back_to_pullpush() {
    let fetcher = Arc::new(ScriptedRedditFetcher::new(r#"{"data":{}}"#));
    let thread = fetch_reddit_thread(
        Arc::clone(&fetcher) as Arc<dyn Fetcher>,
        "https://www.reddit.com/r/rust/comments/abc123/offline_test_post/",
        4,
        20,
    )
    .await
    .expect("thread fetched via pullpush fallback");
    assert_eq!(fetcher.pullpush_comment_hits.load(Ordering::Relaxed), 1);
    assert_eq!(thread.comments.len(), 1);
}

#[tokio::test]
async fn reddit_archive_comments_data_string_falls_back_to_pullpush() {
    let fetcher = Arc::new(ScriptedRedditFetcher::new(r#"{"data":"error"}"#));
    let thread = fetch_reddit_thread(
        Arc::clone(&fetcher) as Arc<dyn Fetcher>,
        "https://www.reddit.com/r/rust/comments/abc123/offline_test_post/",
        4,
        20,
    )
    .await
    .expect("thread fetched via pullpush fallback");
    assert_eq!(fetcher.pullpush_comment_hits.load(Ordering::Relaxed), 1);
    assert_eq!(thread.comments.len(), 1);
}

// ===========================================================================
// 6. shop: FX cross-rate / NaN / INF / zero / unknown + gated marketplaces
// ===========================================================================

fn sample_fx() -> FxRates {
    let mut rates = BTreeMap::new();
    rates.insert("USD".to_owned(), 1.10);
    rates.insert("GBP".to_owned(), 0.85);
    rates.insert("ZERO".to_owned(), 0.0);
    rates.insert("NEG".to_owned(), -2.0);
    rates.insert("NAN".to_owned(), f64::NAN);
    rates.insert("INF".to_owned(), f64::INFINITY);
    FxRates {
        base: "EUR".to_owned(),
        date: Some("2026-12-01".to_owned()),
        rates,
    }
}

#[test]
fn shop_fx_convert_and_cross_rate_valid() {
    let fx = sample_fx();
    assert_eq!(fx.convert(100.0, "eur"), Some(100.0));
    assert_eq!(fx.convert(100.0, "USD"), Some(110.0));
    assert_eq!(fx.convert_between(110.0, "usd", "EUR"), Some(100.0));
    assert_eq!(fx.convert_between(110.0, "USD", "GBP"), Some(85.0));
    assert_eq!(fx.convert_between(42.5, "XYZ", "xyz"), Some(42.5));
}

#[test]
fn shop_fx_rejects_nan_inf_zero_negative_and_unknown() {
    let fx = sample_fx();
    assert_eq!(fx.convert(f64::NAN, "USD"), None);
    assert_eq!(fx.convert(f64::INFINITY, "USD"), None);
    assert_eq!(fx.convert(f64::NEG_INFINITY, "USD"), None);
    assert_eq!(fx.convert(10.0, "ZERO"), None);
    assert_eq!(fx.convert(10.0, "NEG"), None);
    assert_eq!(fx.convert(10.0, "NAN"), None);
    assert_eq!(fx.convert(10.0, "INF"), None);
    assert_eq!(fx.convert(10.0, "UNKNOWN"), None);
    assert_eq!(fx.convert_between(f64::NAN, "USD", "GBP"), None);
    assert_eq!(fx.convert_between(10.0, "ZERO", "GBP"), None);
    assert_eq!(fx.convert_between(10.0, "USD", "ZERO"), None);
    assert_eq!(fx.convert_between(10.0, "UNKNOWN", "GBP"), None);
    assert_eq!(fx.convert_between(10.0, "USD", "UNKNOWN"), None);
}

#[test]
fn shop_parse_frankfurter_fx_rejects_malformed() {
    assert!(parse_frankfurter_fx("{bad").is_none());
    assert!(parse_frankfurter_fx(r#"{"rates":{"USD":1.1}}"#).is_none());
    let fx = parse_frankfurter_fx(r#"{"base":"eur","date":"2026-12-01","rates":{"usd":1.1}}"#)
        .expect("parse");
    assert_eq!(fx.base, "EUR");
    assert_eq!(fx.convert(10.0, "USD"), Some(11.0));
}

#[test]
fn shop_detect_gated_marketplace_matrix() {
    for url in [
        "https://www.amazon.com/dp/B000000000",
        "https://www.amazon.co.uk/dp/B000000000",
        "https://www.amazon.de/dp/B000000000",
    ] {
        assert!(
            detect_gated_marketplace(url).is_some(),
            "expected gated: {url}"
        );
    }
    assert!(detect_gated_marketplace("").is_none());
    assert!(detect_gated_marketplace("https://world.openfoodfacts.org/product/123").is_none());
}

// ===========================================================================
// 7. deals: coupon-farm normalization & max_price edge cases
// ===========================================================================

#[test]
fn deals_coupon_farm_blocks_subdomains_ports_trailing_dot_and_uppercase() {
    for blocked in [
        "retailmenot.com",
        "WWW.RETAILMENOT.COM",
        "https://sub.deep.coupons.com/codes",
        "https://honey.com.:443/promo",
        "https://GROUPON.COM:8443/deals",
        "https://grabon.in./amazon",
        "https://www.coupondunia.in/flipkart",
        "https://deals.couponfollow.com/site/example.com",
        "https://offers.com/code",
        "https://dealspotr.com/promo-codes",
    ] {
        assert!(
            is_blocked_coupon_farm(blocked),
            "expected blocked: {blocked}"
        );
    }
}

#[test]
fn deals_coupon_farm_allows_legitimate_and_lookalike_hosts() {
    for allowed in [
        "",
        "https://www.ozbargain.com.au/deals/feed",
        "https://www.dealnews.com/?rss=1",
        "https://myhoney.example.com/deals",
        "https://notretailmenot.com/",
    ] {
        assert!(
            !is_blocked_coupon_farm(allowed),
            "expected allowed: {allowed}"
        );
    }
}

fn make_deal(discount_summary: &str) -> DealItem {
    DealItem {
        title: "Deal".to_owned(),
        merchant: "Store".to_owned(),
        code: None,
        discount_summary: discount_summary.to_owned(),
        category: DealCategory::Tech,
        region: Some("US".to_owned()),
        currency: Some("USD".to_owned()),
        conditions: None,
        source_url: "https://www.dealnews.com/deal/1".to_owned(),
        posted_at: None,
        expires_at: None,
        verified_status: VerifiedStatus::CommunityReported,
        disclaimer: "test".to_owned(),
    }
}

#[test]
fn deals_filter_by_max_price_handles_non_finite_negative_and_exact_boundary() {
    let items = vec![
        make_deal("-100% ($0.00 vs $9.99)"),
        make_deal("-50% ($10.00 vs $20.00)"),
        make_deal("-20% ($25.00 vs $31.25)"),
        make_deal("Buy one get one free"),
    ];
    assert!(filter_deals_by_max_price(items.clone(), f64::NAN).is_empty());
    assert!(filter_deals_by_max_price(items.clone(), f64::INFINITY).is_empty());
    assert!(filter_deals_by_max_price(items.clone(), f64::NEG_INFINITY).is_empty());
    assert!(filter_deals_by_max_price(items.clone(), -0.01).is_empty());
    assert_eq!(filter_deals_by_max_price(items.clone(), 0.0).len(), 1);
    assert_eq!(filter_deals_by_max_price(items.clone(), 10.0).len(), 2);
    assert_eq!(filter_deals_by_max_price(items, 25.0).len(), 3);
}

// ===========================================================================
// 8. Additional safety, markets, news_feeds, deals & youtube edge matrices
// ===========================================================================

use bs_social::deals::{
    build_official_offer_urls, parse_cheapshark_deals, parse_community_deal_rss,
};
use bs_social::markets::parse_sec_edgar_submissions_count;
use bs_social::news_feeds::select_news_feeds_bounded;
use bs_social::safety::{
    calculate_yuka_score, normalize_safety_country, parse_open_food_facts_score,
    parse_safety_feed_xml, region_for_country,
};
use bs_social::youtube::{parse_heat_markers, parse_youtube_chapters};

#[test]
fn safety_normalize_country_and_region_lookup() {
    assert_eq!(normalize_safety_country("us").as_deref(), Some("US"));
    assert_eq!(normalize_safety_country("  gb ").as_deref(), Some("GB"));
    assert_eq!(normalize_safety_country("in").as_deref(), Some("IN"));
    assert_eq!(normalize_safety_country(""), None);
    assert_eq!(
        region_for_country("US").map(|r| r.as_str()),
        Some("americas")
    );
    assert_eq!(region_for_country("GB").map(|r| r.as_str()), Some("europe"));
    assert_eq!(region_for_country("IN").map(|r| r.as_str()), Some("asia"));
    assert_eq!(
        region_for_country("AU").map(|r| r.as_str()),
        Some("oceania")
    );
    assert_eq!(region_for_country("ZA").map(|r| r.as_str()), Some("africa"));
    assert_eq!(region_for_country("ZZ"), None);
}

#[test]
fn safety_yuka_score_clamped_to_0_100_range() {
    let healthy = calculate_yuka_score(Some("a"), Some(1), 0, false);
    assert!(healthy.score <= 100);
    let unhealthy = calculate_yuka_score(Some("e"), Some(4), 10, false);
    assert!(unhealthy.score <= 100);
    assert!(healthy.score > unhealthy.score);
}

#[test]
fn safety_open_food_facts_rejects_soft_404_and_bad_json() {
    for html in HTML_SOFT_404_SAMPLES {
        assert!(parse_open_food_facts_score(html).is_err());
    }
    assert!(parse_open_food_facts_score("{bad").is_err());
    assert!(parse_open_food_facts_score(r#"{"status":0}"#).is_err());
}

#[test]
fn safety_feed_xml_rejects_malformed_and_empty() {
    assert!(parse_safety_feed_xml("", "s", SafetyCategory::ProductRecall, None, 5).is_empty());
    assert!(
        parse_safety_feed_xml("not xml", "s", SafetyCategory::ProductRecall, None, 5).is_empty()
    );
}

#[test]
fn safety_feed_xml_parses_valid_rss_recall() {
    let xml = r#"<rss version="2.0"><channel><title>Recalls</title><link>https://e.test</link><description>D</description>
      <item><title>Recall 1</title><link>https://e.test/r1</link><description>Defect</description></item>
    </channel></rss>"#;
    let out = parse_safety_feed_xml(xml, "reg", SafetyCategory::ProductRecall, None, 5);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].title, "Recall 1");
}

#[test]
fn safety_cpsc_respects_limit_clamp() {
    let json = r#"[
        {"Title":"R1"},{"Title":"R2"},{"Title":"R3"}
    ]"#;
    assert_eq!(parse_cpsc_recall_json(json, 0).expect("0->1").len(), 1);
    assert_eq!(parse_cpsc_recall_json(json, 2).expect("2").len(), 2);
}

#[test]
fn safety_nhtsa_respects_limit_clamp() {
    let json = r#"{"results":[
        {"Component":"A"},{"Component":"B"},{"Component":"C"}
    ]}"#;
    assert_eq!(parse_nhtsa_recalls_json(json, 0).expect("0->1").len(), 1);
    assert_eq!(parse_nhtsa_recalls_json(json, 2).expect("2").len(), 2);
}

#[test]
fn markets_sec_edgar_submissions_count_handles_empty_and_missing() {
    assert_eq!(parse_sec_edgar_submissions_count(&json!({})), 0);
    assert_eq!(parse_sec_edgar_submissions_count(&json!({"filings":{}})), 0);
    let doc = json!({
        "filings": {
            "recent": {"accessionNumber": ["a", "b", "c"]},
            "files": [{"filingCount": 10}, {"filingCount": 5}]
        }
    });
    assert_eq!(parse_sec_edgar_submissions_count(&doc), 18);
}

#[test]
fn markets_windows_1251_decodes_remaining_80_bf_punctuation_block() {
    let block: Vec<u8> = (0x80..=0xBF).collect();
    let decoded = decode_windows_1251(&block);
    assert_eq!(decoded.chars().count(), 64);
    // Only byte 0x98 (index 24) is undefined in Windows-1251 and maps to U+FFFD.
    assert_eq!(decoded.chars().filter(|&c| c == '\u{FFFD}').count(), 1);
    assert_eq!(decoded.chars().nth(24), Some('\u{FFFD}'));
}

#[test]
fn markets_route_filters_by_country_and_category() {
    let mut q = MarketsQuery::new("");
    q.country = Some("US".to_owned());
    q.category = Some(MarketCategory::Filings);
    let rep = route_markets(&q);
    assert!(!rep.sources.is_empty());
    assert!(
        rep.sources
            .iter()
            .all(|s| s.country == "US" && s.category == MarketCategory::Filings)
    );
    assert_eq!(rep.disclaimer, MARKETS_DISCLAIMER);
}

#[test]
fn markets_route_unmatched_query_emits_warning() {
    let rep = route_markets(&MarketsQuery::new("zzzz-no-such-market-source-xyz"));
    assert!(rep.sources.is_empty());
    assert!(!rep.warnings.is_empty());
}

#[test]
fn news_feeds_select_bounded_caps_at_25_and_reports_truncation() {
    let sel = select_news_feeds_bounded(None, None, MAX_FEEDS_PER_QUERY + 10);
    assert!(sel.feeds.len() <= MAX_FEEDS_PER_QUERY);
    assert_eq!(sel.truncated_feed_cap, Some(MAX_FEEDS_PER_QUERY));

    let small = select_news_feeds_bounded(None, None, 3);
    assert_eq!(small.feeds.len(), 3);
    assert_eq!(small.truncated_feed_cap, None);

    let zero = select_news_feeds_bounded(None, None, 0);
    assert!(zero.feeds.is_empty());
}

#[test]
fn deals_build_official_offer_urls_rejects_coupon_farms_and_invalid() {
    assert!(build_official_offer_urls("retailmenot.com").is_empty());
    assert!(build_official_offer_urls("https://www.honey.com/").is_empty());
    assert!(build_official_offer_urls("").is_empty());
    let urls = build_official_offer_urls("example.com");
    assert!(!urls.is_empty());
    assert!(urls.iter().all(|u| u.starts_with("https://example.com/")));
}

#[test]
fn deals_parse_cheapshark_handles_malformed_and_empty() {
    assert!(parse_cheapshark_deals("{bad", 5).is_empty());
    assert!(parse_cheapshark_deals("[]", 5).is_empty());
}

#[test]
fn deals_parse_community_rss_filters_coupon_farms_and_counts_them() {
    let rss = r#"<rss version="2.0"><channel><title>D</title><link>https://www.ozbargain.com.au</link><description>D</description>
      <item><title>Spam</title><link>https://www.coupons.com/bad</link><description>x</description></item>
      <item><title>Good</title><link>https://www.ozbargain.com.au/node/1</link><description>$5.00</description></item>
    </channel></rss>"#;
    let (items, blocked) = parse_community_deal_rss(
        rss,
        "ozbargain",
        Some("AU"),
        Some("AUD"),
        "",
        DealCategory::Tech,
        10,
    );
    assert_eq!(blocked, 1);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Good");
}

#[test]
fn youtube_parse_chapters_from_description_and_markers() {
    let payload = json!({
        "videoDetails": {
            "shortDescription": "00:00 Intro\n01:30 Main Topic\n01:02:03 Deep Dive"
        }
    });
    let chapters = parse_youtube_chapters(&payload);
    assert_eq!(chapters.len(), 3);
    assert_eq!(chapters[0].start_secs, 0);
    assert_eq!(chapters[1].start_secs, 90);
    assert_eq!(chapters[2].start_secs, 3723);
}

#[test]
fn youtube_parse_heat_markers_sorts_by_start_millis() {
    let payload = json!({
        "items": [
            {"heatMarkerRenderer": {"timeRangeStartMillis": "2000", "markerDurationMillis": "1000", "heatMarkerIntensityScoreNormalized": 0.8}},
            {"heatMarkerRenderer": {"timeRangeStartMillis": "1000", "markerDurationMillis": "1000", "heatMarkerIntensityScoreNormalized": 0.4}}
        ]
    });
    let markers = parse_heat_markers(&payload);
    assert_eq!(markers.len(), 2);
    assert_eq!(markers[0].start_millis, 1000);
    assert_eq!(markers[1].start_millis, 2000);
}

#[test]
fn youtube_parse_chapters_and_heat_markers_empty_json() {
    assert!(parse_youtube_chapters(&json!({})).is_empty());
    assert!(parse_heat_markers(&json!({})).is_empty());
}

#[test]
fn shop_fx_parse_empty_rates_object_returns_none_or_empty() {
    let fx = parse_frankfurter_fx(r#"{"base":"EUR","rates":{}}"#);
    if let Some(rates) = fx {
        assert_eq!(rates.convert(50.0, "EUR"), Some(50.0));
        assert_eq!(rates.convert(50.0, "USD"), None);
    }
}

#[test]
fn shop_fx_roundtrip_same_currency_rounds_cleanly() {
    let fx = sample_fx();
    assert_eq!(fx.convert(10.0, "EUR"), Some(10.0));
    assert_eq!(fx.convert_between(12.345, "eur", "EUR"), Some(12.35));
}

#[tokio::test]
async fn reddit_archive_comments_preserves_nested_reply_within_depth() {
    let comments = json!({
        "data": [
            {"id": "c1", "parent_id": "t3_abc123", "author": "a", "body": "root", "score": 1, "created_utc": 1.0},
            {"id": "c2", "parent_id": "t1_c1", "author": "b", "body": "reply", "score": 2, "created_utc": 2.0}
        ]
    })
    .to_string();
    let fetcher = Arc::new(ScriptedRedditFetcher::new(comments));
    let thread = fetch_reddit_thread(
        Arc::clone(&fetcher) as Arc<dyn Fetcher>,
        "https://www.reddit.com/r/rust/comments/abc123/offline_test_post/",
        4,
        20,
    )
    .await
    .expect("thread");
    assert_eq!(thread.comments.len(), 1);
    assert_eq!(thread.comments[0].replies.len(), 1);
    assert_eq!(thread.comments[0].replies[0].body, "reply");
}

#[tokio::test]
async fn reddit_archive_comments_skips_missing_body_rows() {
    let comments = json!({
        "data": [
            {"id": "c1", "parent_id": "t3_abc123", "author": "a"},
            {"id": "c2", "parent_id": "t3_abc123", "author": "b", "body": "valid"}
        ]
    })
    .to_string();
    let fetcher = Arc::new(ScriptedRedditFetcher::new(comments));
    let thread = fetch_reddit_thread(
        Arc::clone(&fetcher) as Arc<dyn Fetcher>,
        "https://www.reddit.com/r/rust/comments/abc123/offline_test_post/",
        4,
        20,
    )
    .await
    .expect("thread");
    assert_eq!(thread.comments.len(), 1);
    assert_eq!(thread.comments[0].id, "c2");
}

// ===========================================================================
// 9. Extra granular fault tests across bs-social parsers
// ===========================================================================

#[test]
fn safety_openfda_parses_valid_recall_record() {
    let json = r#"{"results":[{
        "recall_number": "F-0001-2026",
        "product_description": "Organic Oats",
        "reason_for_recall": "Allergen labeling",
        "recalling_firm": "Mill Co",
        "classification": "Class I",
        "report_date": "20260110"
    }]}"#;
    let out = parse_openfda_enforcement_json(json, SafetyCategory::FoodRecall, 5).expect("parse");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].identifier.as_deref(), Some("F-0001-2026"));
}

#[test]
fn safety_openfda_empty_results_is_empty() {
    let out = parse_openfda_enforcement_json(r#"{"results":[]}"#, SafetyCategory::DrugRecall, 5)
        .expect("empty");
    assert!(out.is_empty());
}

#[test]
fn safety_dailymed_parses_valid_spl_record() {
    let json =
        r#"{"data":[{"setid":"abc-123","title":"ASPIRIN TABLET","published_date":"2026-01-01"}]}"#;
    let out = parse_dailymed_spl_json(json, 5).expect("parse");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].identifier.as_deref(), Some("abc-123"));
}

#[test]
fn safety_dailymed_malformed_json_errors() {
    assert!(parse_dailymed_spl_json("{bad", 5).is_err());
}

#[test]
fn safety_rxnorm_empty_drug_group_is_empty() {
    let out = parse_rxnorm_drugs_json(r#"{"drugGroup":{}}"#, 5).expect("empty");
    assert!(out.is_empty());
}

#[test]
fn safety_rxnorm_malformed_json_errors() {
    assert!(parse_rxnorm_drugs_json("{bad", 5).is_err());
}

#[test]
fn safety_cfpb_empty_hits_is_empty() {
    let out = parse_cfpb_complaints_json(r#"{"hits":{"hits":[]}}"#, 5).expect("empty");
    assert!(out.is_empty());
}

#[test]
fn safety_cfpb_malformed_json_errors() {
    assert!(parse_cfpb_complaints_json("{bad", 5).is_err());
}

#[test]
fn safety_nadac_empty_results_is_empty() {
    let out = parse_nadac_json(r#"{"results":[]}"#, 5).expect("empty");
    assert!(out.is_empty());
}

#[test]
fn safety_nadac_malformed_json_errors() {
    assert!(parse_nadac_json("{bad", 5).is_err());
}

#[test]
fn safety_health_canada_empty_results_is_empty() {
    let out = parse_health_canada_json(r#"{"results":[]}"#, None, 5).expect("empty");
    assert!(out.is_empty());
}

#[test]
fn safety_health_canada_malformed_json_errors() {
    assert!(parse_health_canada_json("{bad", None, 5).is_err());
}

#[test]
fn safety_uk_fsa_empty_items_is_empty() {
    let out = parse_uk_fsa_alerts_json(r#"{"items":[]}"#, None, 5).expect("empty");
    assert!(out.is_empty());
}

#[test]
fn safety_uk_fsa_malformed_json_errors() {
    assert!(parse_uk_fsa_alerts_json("{bad", None, 5).is_err());
}

#[test]
fn markets_windows_1251_decodes_currency_word_evro() {
    // "Евро" in windows-1251
    assert_eq!(decode_windows_1251(&[0xC5, 0xE2, 0xF0, 0xEE]), "Евро");
}

#[test]
fn markets_windows_1251_decodes_currency_word_yuan() {
    // "Юань" in windows-1251
    assert_eq!(decode_windows_1251(&[0xDE, 0xE0, 0xED, 0xFC]), "Юань");
}

#[test]
fn markets_windows_1251_decodes_guillemets_quoted_bank() {
    // "«Банк»" in windows-1251
    assert_eq!(
        decode_windows_1251(&[0xAB, 0xC1, 0xE0, 0xED, 0xEA, 0xBB]),
        "«Банк»"
    );
}

#[test]
fn markets_windows_1251_decodes_all_256_bytes_with_only_0x98_unmapped() {
    let all: Vec<u8> = (0x00..=0xFF).collect();
    let decoded = decode_windows_1251(&all);
    assert_eq!(decoded.chars().count(), 256);
    // Only 0x98 is undefined in the Windows-1251 standard.
    assert_eq!(decoded.chars().filter(|&c| c == '\u{FFFD}').count(), 1);
    assert_eq!(decoded.chars().nth(0x98), Some('\u{FFFD}'));
}

#[test]
fn markets_portwatch_error_code_429_nested_with_numeric_data_triggers() {
    let body = r#"{"error":{"code":429,"details":["exceeded"]},"features":[]}"#;
    assert!(detect_portwatch_soft_429(body));
}

#[test]
fn markets_portwatch_non_json_throttled_text_triggers() {
    assert!(detect_portwatch_soft_429("Request throttled by gateway"));
}

#[test]
fn markets_portwatch_non_json_unrelated_text_does_not_trigger() {
    assert!(!detect_portwatch_soft_429("Service OK"));
}

#[test]
fn markets_category_all_has_ten_unique_categories() {
    assert_eq!(MarketCategory::all().len(), 10);
}

#[test]
fn markets_region_all_has_six_regions() {
    assert_eq!(MarketRegion::all().len(), 6);
}

#[test]
fn opml_rejects_doctype_lowercase_variant() {
    assert!(parse_opml_bounded("<!doctype opml><opml><body/></opml>").is_err());
}

#[test]
fn opml_rejects_entity_declaration_inside_body() {
    assert!(parse_opml_bounded("<opml><!ENTITY a \"b\"><body/></opml>").is_err());
}

#[test]
fn opml_empty_body_returns_zero_feeds() {
    let res = parse_opml_bounded("<opml version=\"2.0\"><body/></opml>").expect("ok");
    assert!(res.feeds.is_empty());
    assert_eq!(res.truncated_feed_cap, None);
}

#[test]
fn opml_uses_url_as_title_when_title_and_text_missing() {
    let xml = r#"<opml><body><outline xmlUrl="https://example.com/anon.xml"/></body></opml>"#;
    let res = parse_opml_bounded(xml).expect("ok");
    assert_eq!(res.feeds[0].title, "https://example.com/anon.xml");
}

#[test]
fn opml_skips_outline_missing_both_xmlurl_and_htmlurl() {
    let xml = r#"<opml><body><outline text="Folder"/></body></opml>"#;
    let res = parse_opml_bounded(xml).expect("ok");
    assert!(res.feeds.is_empty());
}

#[test]
fn opml_skips_non_http_htmlurl_fallback() {
    let xml = r#"<opml><body><outline text="Bad" htmlUrl="javascript:alert(1)"/></body></opml>"#;
    let res = parse_opml_bounded(xml).expect("ok");
    assert!(res.feeds.is_empty());
}

#[test]
fn opml_nested_empty_outline_at_exact_depth_16_passes() {
    let mut xml = String::from("<opml><body>");
    for i in 0..(MAX_OPML_DEPTH - 1) {
        xml.push_str(&format!(r#"<outline text="L{i}">"#));
    }
    xml.push_str(r#"<outline text="Leaf" xmlUrl="https://e.test/l.xml"/>"#);
    for _ in 0..(MAX_OPML_DEPTH - 1) {
        xml.push_str("</outline>");
    }
    xml.push_str("</body></opml>");
    assert_eq!(parse_opml_bounded(&xml).expect("ok").feeds.len(), 1);
}

#[test]
fn feed_rs_rejects_oversized_json_feed() {
    let huge = format!(
        r#"{{"version":"https://jsonfeed.org/version/1.1","title":"{}"}}"#,
        "x".repeat(MAX_FEED_BYTES)
    );
    assert!(parse_feed_entries_rs(&huge, "huge-json").is_err());
}

#[test]
fn feed_rs_json_feed_empty_items_returns_empty_vec() {
    let jf = r#"{"version":"https://jsonfeed.org/version/1.1","title":"Empty","items":[]}"#;
    assert!(
        parse_feed_entries_rs(jf, "empty-jf")
            .expect("ok")
            .is_empty()
    );
}

#[test]
fn feed_rs_rss_channel_without_items_returns_empty_vec() {
    let rss = r#"<rss version="2.0"><channel><title>E</title><link>https://e.test</link><description>D</description></channel></rss>"#;
    assert!(
        parse_feed_entries_rs(rss, "empty-rss")
            .expect("ok")
            .is_empty()
    );
}

#[test]
fn feed_rs_atom_without_entries_returns_empty_vec() {
    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>E</title><id>urn:uuid:11111111-1111-1111-1111-111111111111</id><updated>2026-01-01T00:00:00Z</updated></feed>"#;
    assert!(
        parse_feed_entries_rs(atom, "empty-atom")
            .expect("ok")
            .is_empty()
    );
}

#[test]
fn youtube_redact_preserves_non_sensitive_params_when_all_others_absent() {
    let url = "https://www.youtube.com/api/timedtext?v=abc123&lang=ja&tlang=en";
    assert_eq!(redact_caption_url(url), url);
}

#[test]
fn youtube_redact_strips_query_separator_when_all_params_sensitive() {
    let url = "https://www.youtube.com/api/timedtext?sig=a&token=b&auth=c";
    assert_eq!(
        redact_caption_url(url),
        "https://www.youtube.com/api/timedtext"
    );
}

#[test]
fn youtube_redact_handles_username_only_userinfo() {
    let url = "https://alice@www.youtube.com/api/timedtext?v=1";
    assert_eq!(
        redact_caption_url(url),
        "https://www.youtube.com/api/timedtext?v=1"
    );
}

#[test]
fn youtube_caption_track_redacted_base_url_matches_helper() {
    let track = CaptionTrack {
        language_code: "es".to_owned(),
        name: None,
        is_asr: false,
        base_url: "https://u:p@www.youtube.com/api/timedtext?v=1&sig=secret#frag".to_owned(),
    };
    assert_eq!(
        track.redacted_base_url(),
        "https://www.youtube.com/api/timedtext?v=1"
    );
}

#[test]
fn deals_coupon_farm_blocks_dontpayfull_worthepenny_knoji_tenereteam() {
    for d in [
        "dontpayfull.com",
        "worthepenny.com",
        "knoji.com",
        "tenereteam.com",
    ] {
        assert!(is_blocked_coupon_farm(d), "expected blocked: {d}");
    }
}

#[test]
fn deals_coupon_farm_blocks_couponbirds_hotdeals_desidime_simplycodes() {
    for d in [
        "couponbirds.com",
        "hotdeals.com",
        "desidime.com",
        "simplycodes.com",
    ] {
        assert!(is_blocked_coupon_farm(d), "expected blocked: {d}");
    }
}

#[test]
fn deals_coupon_farm_blocks_goodshop_couponchief_promopro_savings() {
    for d in [
        "goodshop.com",
        "couponchief.com",
        "promopro.com",
        "savings.com",
    ] {
        assert!(is_blocked_coupon_farm(d), "expected blocked: {d}");
    }
}

#[test]
fn deals_filter_by_max_price_empty_input_stays_empty() {
    assert!(filter_deals_by_max_price(Vec::new(), 100.0).is_empty());
}

#[test]
fn shop_fx_parse_negative_rate_rejected_on_convert() {
    let fx = parse_frankfurter_fx(r#"{"base":"EUR","rates":{"BAD":-1.5}}"#);
    if let Some(rates) = fx {
        assert_eq!(rates.convert(10.0, "BAD"), None);
    }
}

#[test]
fn shop_detect_gated_marketplace_walmart_and_ebay() {
    assert!(detect_gated_marketplace("https://www.ebay.com/itm/123").is_some());
    assert!(detect_gated_marketplace("https://www.walmart.com/ip/123").is_some());
}

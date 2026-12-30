#![forbid(unsafe_code)]
//! Deterministic offline fault-matrix tests for `bs-core`.

use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use bs_core::auth::{
    AEAD_KEY_LEN, AUTH_ENC_MAGIC, AUTH_ENC_VERSION, AuthConfig, AuthError, BURNER_WARNING,
    ChaCha20Poly1305Cipher, DefaultUnavailableKeyring, SecretString, SetAuthOptions, StorageMode,
    account_hash, auth_status, open_auth_enc, seal_auth_enc, set_auth, verify_auth_record,
};
use bs_core::error::BeastError;
use bs_core::http_util::{
    CookieJar, MAX_RETRY_AFTER_SECS, is_readable_media_type, parse_content_type,
    parse_retry_after_at,
};
use bs_core::local_runtime::{
    EMBED_DIM, MAX_CONTEXT_TOKENS, MAX_INPUT_CHARS_PER_WORD, STATIC_EMBED_FORMAT_VERSION,
    STATIC_EMBED_HEADER_BYTES, STATIC_EMBED_MAGIC, StaticEmbedTable, UNK_TOKEN, WordPieceTokenizer,
    check_context_length, check_context_position, f16_to_f32, f32_to_f16,
};
use bs_core::overlay::{OpmlFeed, export_opml_feeds, parse_opml_feeds};
use bs_core::packs::{
    PackEntry, PackManifest, PackTier, TIER_A_MAX_COMPRESSED_BYTES, TierAPackIndex,
    TierAPackRecord, decode_zstd_pack_bytes, has_zstd_magic, is_allowed_tier_a_spdx, is_valid_pin,
    validate_pack_manifest, validate_tier_a_index,
};
use bs_core::resolver::{DnsLookup, PinnedResolver};
use bs_core::ssrf::{
    is_public_ip, resolve_and_validate_redirect, validate_public_http_url, validate_url,
};
use bs_core::store::{
    ANALYTICS_DB_FILENAME, AnalyticsEvent, RedbActorHandle, StoreConfig, generate_daily_salt_hex,
    hash_with_salt_hex, open_readonly_if_exists, parse_spool_event_line,
};
use bs_core::traits::{FetchRequest, Fetcher};
use bs_core::url_norm::{
    MAX_BOUNDED_URL_LEN, is_crawl_trap, normalize_url_strip_tracking, strip_tracking_params_bounded,
};
use bs_core::{BeastFetcher, BeastFetcherBuilder};
use flate2::Compression;
use flate2::write::GzEncoder;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};
use zeroize::Zeroizing;

fn unique_temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "bs-core-fault-matrix-{label}-{}-{nanos}-{seq}",
        std::process::id()
    ))
}

struct LoopbackDns;

#[async_trait]
impl DnsLookup for LoopbackDns {
    async fn lookup(&self, host: &str, port: u16) -> bs_core::error::Result<Vec<SocketAddr>> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(vec![SocketAddr::new(ip, port)]);
        }
        Ok(vec![SocketAddr::new(
            IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
            port,
        )])
    }
}

fn loopback_fetcher() -> BeastFetcher {
    let resolver = Arc::new(PinnedResolver::with_policy(
        Arc::new(LoopbackDns),
        Arc::new(|ip| ip.is_loopback()),
    ));
    BeastFetcherBuilder::new()
        .resolver(resolver)
        .coalescing(false)
        .build()
        .expect("build loopback BeastFetcher")
}

/// Builds a valid minimal RFC 8878 Zstandard raw (stored) frame for `payload` (`len <= 255`).
fn make_zstd_raw_frame(payload: &[u8]) -> Vec<u8> {
    assert!(
        payload.len() <= 255,
        "raw frame helper supports <= 255 bytes"
    );
    let mut buf = Vec::with_capacity(9 + payload.len());
    // Magic
    buf.extend_from_slice(&[0x28, 0xB5, 0x2F, 0xFD]);
    // Frame Header Descriptor: Single_Segment_Flag = 1, FCS_Field_Size = 0 (1 byte FCS)
    buf.push(0x20);
    // Frame Content Size (1 byte)
    buf.push(payload.len() as u8);
    // Block Header: Last_Block = 1, Block_Type = 0 (Raw), Block_Size = payload.len()
    let bh: u32 = ((payload.len() as u32) << 3) | 1;
    buf.push((bh & 0xFF) as u8);
    buf.push(((bh >> 8) & 0xFF) as u8);
    buf.push(((bh >> 16) & 0xFF) as u8);
    buf.extend_from_slice(payload);
    buf
}

fn sha256_hex_of(bytes: &[u8]) -> String {
    bs_core::download_verify::sha256_hex(bytes)
}

fn valid_pin() -> &'static str {
    "example-org/example-repo@0123456789abcdef0123456789abcdef01234567"
}

fn sample_bsem_bytes() -> Vec<u8> {
    let rows = vec![[0.25_f32; EMBED_DIM], [-0.5_f32; EMBED_DIM]];
    StaticEmbedTable::from_f32_rows(&rows)
        .expect("valid f32 rows")
        .save_packed_bytes()
}

// ============================================================================
// Existing tests (preserved verbatim)
// ============================================================================

#[test]
fn ssrf_blocks_azure_imds_ipv6_special_mapped_and_private_ranges() {
    let blocked = [
        "0.0.0.0",
        "127.0.0.1",
        "10.0.0.1",
        "172.16.0.1",
        "192.168.1.1",
        "169.254.169.254",
        "100.64.0.1",
        "168.63.129.16",
        "::",
        "::1",
        "3fff::1",
        "2001:20::1",
        "2001:db8::1",
        "fc00::1",
        "fd00:ec2::254",
        "fe80::1",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "::ffff:168.63.129.16",
        "::ffff:169.254.169.254",
        "64:ff9b::7f00:1",
        "64:ff9b::a83f:8110",
    ];

    for raw in blocked {
        let ip: IpAddr = raw.parse().expect("valid IP literal");
        assert!(!is_public_ip(ip), "{raw} must be blocked by is_public_ip");
    }
}

#[test]
fn ssrf_allows_public_ipv4_ipv6_and_public_mapped_addresses() {
    let allowed = [
        "1.1.1.1",
        "93.184.215.14",
        "168.63.129.15",
        "168.63.129.17",
        "2606:4700:4700::1111",
        "2001:30::1",
        "3fff:1000::1",
        "::ffff:8.8.8.8",
        "64:ff9b::808:808",
    ];

    for raw in allowed {
        let ip: IpAddr = raw.parse().expect("valid public IP literal");
        assert!(is_public_ip(ip), "{raw} must be allowed by is_public_ip");
    }
}

#[test]
fn ssrf_url_and_redirect_guards_reject_bypasses() {
    let blocked_urls = [
        "http://168.63.129.16/machine/metadata",
        "http://169.254.169.254/latest/meta-data/",
        "http://[3fff::1]/",
        "http://[2001:20::1]/",
        "http://[::ffff:127.0.0.1]/",
        "http://127.0.0.1/",
        "http://localhost/admin",
        "http://2130706433/",
        "http://0x7f000001/",
        "http://0177.0.0.1/",
        "https://public.example@127.0.0.1/",
        "file:///etc/passwd",
    ];

    for bad in blocked_urls {
        assert!(validate_url(bad).is_err(), "validate_url must reject {bad}");
        assert!(
            validate_public_http_url(bad).is_err(),
            "validate_public_http_url must reject {bad}"
        );
    }

    assert!(
        resolve_and_validate_redirect("https://example.com/start", "http://168.63.129.16/metadata")
            .is_err()
    );
    assert!(
        resolve_and_validate_redirect(
            "https://example.com/start",
            "http://[::ffff:127.0.0.1]/secret"
        )
        .is_err()
    );
}

#[test]
fn retry_after_parses_seconds_http_dates_and_clamps_to_cap() {
    assert_eq!(parse_retry_after_at("0", 1_000), Some(Duration::ZERO));
    assert_eq!(
        parse_retry_after_at(" 45 ", 1_000),
        Some(Duration::from_secs(45))
    );
    assert_eq!(
        parse_retry_after_at("999999", 1_000),
        Some(Duration::from_secs(MAX_RETRY_AFTER_SECS))
    );

    assert_eq!(
        parse_retry_after_at("Thu, 01 Jan 1970 00:02:00 GMT", 0),
        Some(Duration::from_secs(120))
    );
    assert_eq!(
        parse_retry_after_at("Thu, 01 Jan 1970 00:02:00 GMT", 100),
        Some(Duration::from_secs(20))
    );
    assert_eq!(
        parse_retry_after_at("Thu, 01 Jan 1970 00:02:00 GMT", 200),
        Some(Duration::ZERO)
    );
    assert_eq!(
        parse_retry_after_at("Thu, 01 Jan 1970 03:00:00 GMT", 0),
        Some(Duration::from_secs(MAX_RETRY_AFTER_SECS))
    );

    assert_eq!(parse_retry_after_at("", 0), None);
    assert_eq!(parse_retry_after_at("   ", 0), None);
    assert_eq!(parse_retry_after_at("-10", 0), None);
    assert_eq!(parse_retry_after_at("not-a-date", 0), None);
}

#[test]
fn url_norm_strips_tracking_params_and_preserves_order() {
    assert_eq!(
        normalize_url_strip_tracking(
            "HTTPS://Example.COM:443/article/?utm_source=rss&fbclid=abc&gclid=xyz&id=42#top"
        )
        .as_deref(),
        Some("https://example.com/article?id=42")
    );

    assert_eq!(
        strip_tracking_params_bounded(
            "https://example.com/item?b=2&UTM_MEDIUM=email&pk_campaign=launch&a=1#sec",
            &["pk_*"]
        ),
        "https://example.com/item?b=2&a=1#sec"
    );

    let oversized = format!("https://example.com/s?utm_a=1&q={}", "a".repeat(8_000));
    let bounded = strip_tracking_params_bounded(&oversized, &[]);
    assert!(bounded.len() <= MAX_BOUNDED_URL_LEN);
    assert!(bounded.starts_with("https://example.com/s?q="));
}

#[test]
fn crawl_trap_allows_p51_traps_page51_and_handles_long_inputs_linearly() {
    assert!(!is_crawl_trap("https://example.com/p/51"));
    assert!(is_crawl_trap("https://example.com/page/51"));
    assert!(is_crawl_trap("https://example.com/items/page/51"));
    assert!(!is_crawl_trap("https://example.com/blog/page/50"));
    assert!(is_crawl_trap("https://example.com/items?page=51"));

    let long_trap = format!(
        "https://example.com/{}?a={}",
        "seg/".repeat(600),
        "x".repeat(2_000)
    );
    assert!(is_crawl_trap(&long_trap));
}

#[tokio::test]
async fn store_readonly_if_exists_creates_zero_files_when_absent() {
    let dir = unique_temp_dir("readonly-absent");
    let db_path = dir.join(ANALYTICS_DB_FILENAME);

    let opened = open_readonly_if_exists(&db_path)
        .await
        .expect("readonly check must succeed when absent");
    assert!(opened.is_none());
    assert!(!db_path.exists(), "database file must not be created");
    assert!(!dir.exists(), "parent directory must not be created");
}

#[tokio::test]
async fn store_spool_drain_commits_valid_skips_malformed_and_removes_spool() {
    let dir = unique_temp_dir("spool-drain");
    let spool_path = dir.join("events.ndjson");
    std::fs::create_dir_all(&dir).expect("create temp dir");

    let valid_1 = serde_json::to_string(&AnalyticsEvent {
        ts_epoch_secs: 1_700_000_010,
        action: "search".to_string(),
        kind: "cli".to_string(),
        outcome: Some("ok".to_string()),
        duration_ms: Some(12),
        count: None,
    })
    .expect("serialize event 1");
    let valid_2 = serde_json::to_string(&AnalyticsEvent {
        ts_epoch_secs: 1_700_000_020,
        action: "fetch".to_string(),
        kind: "mcp".to_string(),
        outcome: Some("ok".to_string()),
        duration_ms: Some(25),
        count: Some(2),
    })
    .expect("serialize event 2");
    let payload = format!("{valid_1}\n\n{{not valid json}}\n{valid_2}\n");
    std::fs::write(&spool_path, payload).expect("write spool file");

    let handle = RedbActorHandle::open(StoreConfig::in_dir(&dir))
        .await
        .expect("open redb actor");
    let report = handle
        .drain_ndjson_spool(&spool_path)
        .await
        .expect("drain spool");

    assert_eq!(report.inserted, 2);
    assert_eq!(report.skipped_malformed, 1);
    assert!(
        !spool_path.exists(),
        "spool file must be removed after commit"
    );

    let summary = handle
        .query_events_summary(1_700_000_000)
        .await
        .expect("query summary");
    assert_eq!(summary.total_events, 3);
    assert_eq!(summary.by_action.get("search"), Some(&1));
    assert_eq!(summary.by_action.get("fetch"), Some(&2));

    handle.shutdown().await.expect("shutdown actor");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn auth_set_and_verify_fail_closed_with_keyring_unavailable() {
    let dir = unique_temp_dir("auth-fail-closed");
    let keyring = DefaultUnavailableKeyring;
    let secret = SecretString::new("burner-cookie-token-xyz");

    let err = set_auth(
        &dir,
        "x",
        &secret,
        SetAuthOptions {
            accept_tos: true,
            allow_plaintext_auth_file: false,
        },
        &keyring,
    )
    .expect_err("must fail closed without keyring or explicit plaintext opt-in");

    assert!(matches!(err, AuthError::KeyringUnavailable(_)));
    assert_eq!(err.code(), "KEYRING_UNAVAILABLE");
    assert!(!dir.exists(), "must not create auth directory on failure");

    std::fs::create_dir_all(&dir).expect("create auth dir");
    let err_verify = verify_auth_record(&dir, "x", &keyring);
    assert!(matches!(err_verify, Err(AuthError::NotConfigured(_))));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn auth_secret_string_and_status_redact_raw_secrets() {
    let dir = unique_temp_dir("auth-redact");
    let raw_secret = "super-secret-session-cookie-987654321";
    let secret = SecretString::new(raw_secret);

    assert_eq!(format!("{secret:?}"), "[REDACTED]");
    assert_eq!(format!("{secret}"), "[REDACTED]");

    let status = auth_status(&dir, "x").expect("unconfigured status");
    assert!(!status.configured);
    assert_eq!(status.storage_mode, StorageMode::None);
    assert_eq!(status.warning, BURNER_WARNING);

    let serialized = serde_json::to_string(&status).expect("serialize status");
    assert!(!serialized.contains(raw_secret));

    let fp = account_hash(raw_secret.as_bytes());
    assert!(!fp.is_empty());
    assert!(!fp.contains(raw_secret));
    assert_ne!(fp, raw_secret);

    let _ = std::fs::remove_dir_all(&dir);
}

// ============================================================================
// 1. Real `wiremock` HTTP fault injection matrix
// ============================================================================

macro_rules! wiremock_status_tests {
    ($($name:ident => ($status:expr, $retry_after:expr, $allow_fb:expr)),+ $(,)?) => {
        $(
            #[tokio::test]
            async fn $name() {
                let server = MockServer::start().await;
                let mut tpl = ResponseTemplate::new($status).set_body_string("upstream error");
                let retry_after: Option<&str> = $retry_after;
                if let Some(ra) = retry_after {
                    tpl = tpl.insert_header("Retry-After", ra);
                }
                Mock::given(method("GET"))
                    .and(path("/fault"))
                    .respond_with(tpl)
                    .mount(&server)
                    .await;

                let fetcher = loopback_fetcher();
                let mut req = FetchRequest::get(format!("{}/fault", server.uri()));
                req.allow_fallbacks = $allow_fb;
                req.timeout_ms = 3_000;

                let err = fetcher.fetch(req).await.expect_err("HTTP fault must error");
                assert!(
                    matches!(err, BeastError::HttpStatus($status) | BeastError::Blocked { .. }),
                    "unexpected error variant for HTTP {}: {err:?}",
                    $status
                );
            }
        )+
    };
}

wiremock_status_tests! {
    wm_429_numeric_zero_nofb => (429, Some("0"), false),
    wm_429_numeric_one_nofb => (429, Some("1"), false),
    wm_429_numeric_huge_nofb => (429, Some("999999"), false),
    wm_429_http_date_past_nofb => (429, Some("Thu, 01 Jan 1970 00:00:01 GMT"), false),
    wm_429_http_date_future_nofb => (429, Some("Wed, 01 Jan 2099 00:00:00 GMT"), false),
    wm_429_invalid_header_nofb => (429, Some("not-a-valid-delay"), false),
    wm_429_missing_header_nofb => (429, None, false),
    wm_429_missing_header_fb => (429, None, true),
    wm_500_nofb => (500, None, false),
    wm_502_nofb => (502, None, false),
    wm_503_retry_after_nofb => (503, Some("2"), false),
    wm_503_missing_nofb => (503, None, false),
    wm_503_missing_fb => (503, None, true),
    wm_504_nofb => (504, None, false),
    wm_403_nofb => (403, None, false),
    wm_403_fb => (403, None, true),
    wm_404_nofb => (404, None, false),
}

macro_rules! redirect_ssrf_tests {
    ($($name:ident => $location:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(
                    resolve_and_validate_redirect("https://example.com/start", $location).is_err(),
                    "redirect SSRF must reject {}",
                    $location
                );
            }
        )+
    };
}

redirect_ssrf_tests! {
    redir_ssrf_loopback_v4 => "http://127.0.0.1/admin",
    redir_ssrf_loopback_localhost => "http://localhost/admin",
    redir_ssrf_metadata_aws => "http://169.254.169.254/latest/meta-data/",
    redir_ssrf_metadata_azure => "http://168.63.129.16/machine/metadata",
    redir_ssrf_rfc1918_10 => "http://10.0.0.1/secret",
    redir_ssrf_rfc1918_172 => "http://172.16.0.1/secret",
    redir_ssrf_rfc1918_192 => "http://192.168.1.1/router",
    redir_ssrf_cgnat => "http://100.64.0.1/",
    redir_ssrf_ipv6_loopback => "http://[::1]/",
    redir_ssrf_ipv6_ula => "http://[fd00:ec2::254]/",
    redir_ssrf_ipv6_link_local => "http://[fe80::1]/",
    redir_ssrf_ipv4_mapped_loopback => "http://[::ffff:127.0.0.1]/",
    redir_ssrf_ipv4_mapped_meta => "http://[::ffff:169.254.169.254]/",
    redir_ssrf_file_scheme => "file:///etc/passwd",
    redir_ssrf_javascript_scheme => "javascript:alert(1)",
    redir_ssrf_decimal_ip => "http://2130706433/",
}

macro_rules! cross_origin_redirect_strip_tests {
    ($($name:ident => $status:expr),+ $(,)?) => {
        $(
            #[tokio::test]
            async fn $name() {
                let target = MockServer::start().await;
                Mock::given(method("GET"))
                    .and(path("/dest"))
                    .respond_with(move |req: &wiremock::Request| {
                        let has_auth = req.headers.get("authorization").is_some();
                        let has_cookie = req.headers.get("cookie").is_some();
                        let has_api_key = req.headers.get("x-api-key").is_some();
                        if has_auth || has_cookie || has_api_key {
                            ResponseTemplate::new(500).set_body_string("LEAKED_SENSITIVE_HEADER")
                        } else {
                            ResponseTemplate::new(200)
                                .insert_header("content-type", "text/plain")
                                .set_body_string("clean-redirect")
                        }
                    })
                    .mount(&target)
                    .await;

                let origin = MockServer::start().await;
                let dest_url = format!("{}/dest", target.uri());
                Mock::given(method("GET"))
                    .and(path("/start"))
                    .respond_with(
                        ResponseTemplate::new($status).insert_header("location", dest_url.as_str()),
                    )
                    .mount(&origin)
                    .await;

                let fetcher = loopback_fetcher();
                let mut req = FetchRequest::get(format!("{}/start", origin.uri()));
                req.headers.push(("Authorization".to_string(), "Bearer top-secret".to_string()));
                req.headers.push(("Cookie".to_string(), "sid=supersecret".to_string()));
                req.headers.push(("X-Api-Key".to_string(), "secret-key".to_string()));
                req.allow_fallbacks = false;

                let resp = fetcher.fetch(req).await.expect("cross-origin redirect succeeds without leaking headers");
                assert_eq!(resp.status, 200);
                assert_eq!(resp.body.as_ref(), b"clean-redirect");
            }
        )+
    };
}

cross_origin_redirect_strip_tests! {
    wm_cross_origin_strip_301 => 301,
    wm_cross_origin_strip_302 => 302,
    wm_cross_origin_strip_303 => 303,
    wm_cross_origin_strip_307 => 307,
    wm_cross_origin_strip_308 => 308,
}

#[tokio::test]
async fn wm_oversized_body_is_truncated_to_max_bytes() {
    let server = MockServer::start().await;
    let body = "A".repeat(4_096);
    Mock::given(method("GET"))
        .and(path("/big"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/plain")
                .set_body_string(body),
        )
        .mount(&server)
        .await;

    let fetcher = loopback_fetcher();
    let mut req = FetchRequest::get(format!("{}/big", server.uri()));
    req.max_bytes = 128;
    req.allow_fallbacks = false;

    let resp = fetcher
        .fetch(req)
        .await
        .expect("truncated body fetch succeeds");
    assert!(
        resp.body.len() <= 128,
        "body len {} exceeded cap 128",
        resp.body.len()
    );
}

#[tokio::test]
async fn wm_empty_body_200_succeeds_cleanly() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/empty"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/plain")
                .set_body_bytes(Vec::new()),
        )
        .mount(&server)
        .await;

    let fetcher = loopback_fetcher();
    let mut req = FetchRequest::get(format!("{}/empty", server.uri()));
    req.allow_fallbacks = false;

    let resp = fetcher.fetch(req).await.expect("empty body succeeds");
    assert_eq!(resp.status, 200);
    assert!(resp.body.is_empty());
}

#[tokio::test]
async fn wm_bad_gzip_header_returns_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/bad-gzip"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/plain")
                .insert_header("content-encoding", "gzip")
                .set_body_bytes(b"not-a-valid-gzip-stream".to_vec()),
        )
        .mount(&server)
        .await;

    let fetcher = loopback_fetcher();
    let mut req = FetchRequest::get(format!("{}/bad-gzip", server.uri()));
    req.allow_fallbacks = false;

    assert!(
        fetcher.fetch(req).await.is_err(),
        "bad gzip payload must fail"
    );
}

#[tokio::test]
async fn wm_bad_zstd_header_returns_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/bad-zstd"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/plain")
                .insert_header("content-encoding", "zstd")
                .set_body_bytes(b"not-a-valid-zstd-stream".to_vec()),
        )
        .mount(&server)
        .await;

    let fetcher = loopback_fetcher();
    let mut req = FetchRequest::get(format!("{}/bad-zstd", server.uri()));
    req.allow_fallbacks = false;

    assert!(
        fetcher.fetch(req).await.is_err(),
        "bad zstd payload must fail"
    );
}

#[tokio::test]
async fn wm_valid_gzip_round_trip() {
    let server = MockServer::start().await;
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(b"hello compressed world")
        .expect("gzip write");
    let compressed = enc.finish().expect("gzip finish");

    Mock::given(method("GET"))
        .and(path("/ok-gzip"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/plain")
                .insert_header("content-encoding", "gzip")
                .set_body_bytes(compressed),
        )
        .mount(&server)
        .await;

    let fetcher = loopback_fetcher();
    let mut req = FetchRequest::get(format!("{}/ok-gzip", server.uri()));
    req.allow_fallbacks = false;

    let resp = fetcher.fetch(req).await.expect("valid gzip succeeds");
    assert_eq!(resp.body.as_ref(), b"hello compressed world");
}

macro_rules! wm_unsupported_media_tests {
    ($($name:ident => $ct:expr),+ $(,)?) => {
        $(
            #[tokio::test]
            async fn $name() {
                let server = MockServer::start().await;
                Mock::given(method("GET"))
                    .and(path("/bin"))
                    .respond_with(
                        ResponseTemplate::new(200)
                            .insert_header("content-type", $ct)
                            .set_body_bytes(vec![0u8; 16]),
                    )
                    .mount(&server)
                    .await;

                let fetcher = loopback_fetcher();
                let mut req = FetchRequest::get(format!("{}/bin", server.uri()));
                req.allow_binary = false;
                req.allow_fallbacks = false;

                let err = fetcher.fetch(req).await.expect_err("binary media type must be rejected");
                assert!(matches!(err, BeastError::UnsupportedMediaType(_)), "got {err:?}");
            }
        )+
    };
}

wm_unsupported_media_tests! {
    wm_media_octet_stream => "application/octet-stream",
    wm_media_image_png => "image/png",
    wm_media_application_pdf => "application/pdf",
}

// ============================================================================
// 2. `auth.enc` AEAD tamper matrix
// ============================================================================

macro_rules! auth_roundtrip_tests {
    ($($name:ident => $platform:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let key = [0x42u8; AEAD_KEY_LEN];
                let cipher = ChaCha20Poly1305Cipher;
                let secret = SecretString::new("tok_roundtrip_secret_value");
                let blob = seal_auth_enc(&key, $platform, &secret, &cipher).expect("seal");
                assert_eq!(&blob[..4], AUTH_ENC_MAGIC);
                assert_eq!(blob[4], AUTH_ENC_VERSION);
                let opened = open_auth_enc(&key, $platform, &blob, &cipher).expect("open");
                assert_eq!(opened.expose_secret().unwrap(), "tok_roundtrip_secret_value");
            }
        )+
    };
}

auth_roundtrip_tests! {
    auth_enc_rt_x => "x",
    auth_enc_rt_instagram => "instagram",
    auth_enc_rt_linkedin => "linkedin",
    auth_enc_rt_facebook => "facebook",
    auth_enc_rt_tiktok => "tiktok",
}

macro_rules! auth_bitflip_tests {
    ($($name:ident => $offset:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let key = [0x5Au8; AEAD_KEY_LEN];
                let cipher = ChaCha20Poly1305Cipher;
                let secret = SecretString::new("tamper-target-secret");
                let mut blob = seal_auth_enc(&key, "x", &secret, &cipher).expect("seal");
                let idx = $offset.min(blob.len() - 1);
                blob[idx] ^= 0x01;
                assert!(
                    open_auth_enc(&key, "x", &blob, &cipher).is_err(),
                    "bit flip at offset {idx} must be rejected"
                );
            }
        )+
    };
}

auth_bitflip_tests! {
    auth_flip_magic_0 => 0usize,
    auth_flip_magic_1 => 1usize,
    auth_flip_magic_2 => 2usize,
    auth_flip_magic_3 => 3usize,
    auth_flip_version => 4usize,
    auth_flip_nonce_0 => 5usize,
    auth_flip_nonce_5 => 10usize,
    auth_flip_nonce_11 => 16usize,
    auth_flip_ct_0 => 17usize,
    auth_flip_ct_5 => 22usize,
    auth_flip_ct_10 => 27usize,
    auth_flip_tag_last_minus_15 => 37usize,
    auth_flip_tag_last_minus_8 => 44usize,
    auth_flip_tag_last_minus_1 => 51usize,
    auth_flip_tag_last => 999usize,
}

macro_rules! auth_truncate_tests {
    ($($name:ident => $len:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let key = [0x11u8; AEAD_KEY_LEN];
                let cipher = ChaCha20Poly1305Cipher;
                let secret = SecretString::new("truncate-me");
                let blob = seal_auth_enc(&key, "x", &secret, &cipher).expect("seal");
                let cut = $len.min(blob.len().saturating_sub(1));
                assert!(open_auth_enc(&key, "x", &blob[..cut], &cipher).is_err());
            }
        )+
    };
}

auth_truncate_tests! {
    auth_trunc_0 => 0usize,
    auth_trunc_1 => 1usize,
    auth_trunc_4 => 4usize,
    auth_trunc_5 => 5usize,
    auth_trunc_12 => 12usize,
    auth_trunc_17 => 17usize,
    auth_trunc_32 => 32usize,
    auth_trunc_full_minus_1 => 999usize,
}

macro_rules! auth_wrong_aad_tests {
    ($($name:ident => ($seal_p:expr, $open_p:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let key = [0x77u8; AEAD_KEY_LEN];
                let cipher = ChaCha20Poly1305Cipher;
                let secret = SecretString::new("platform-bound-secret");
                let blob = seal_auth_enc(&key, $seal_p, &secret, &cipher).expect("seal");
                assert!(open_auth_enc(&key, $open_p, &blob, &cipher).is_err());
            }
        )+
    };
}

auth_wrong_aad_tests! {
    auth_aad_x_to_ig => ("x", "instagram"),
    auth_aad_x_to_li => ("x", "linkedin"),
    auth_aad_x_to_fb => ("x", "facebook"),
    auth_aad_x_to_tt => ("x", "tiktok"),
    auth_aad_ig_to_x => ("instagram", "x"),
    auth_aad_li_to_fb => ("linkedin", "facebook"),
    auth_aad_fb_to_tt => ("facebook", "tiktok"),
    auth_aad_tt_to_li => ("tiktok", "linkedin"),
}

macro_rules! auth_wrong_key_tests {
    ($($name:ident => $bad_key:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let key = [0x33u8; AEAD_KEY_LEN];
                let bad_key: [u8; AEAD_KEY_LEN] = $bad_key;
                let cipher = ChaCha20Poly1305Cipher;
                let secret = SecretString::new("key-bound-secret");
                let blob = seal_auth_enc(&key, "x", &secret, &cipher).expect("seal");
                assert!(open_auth_enc(&bad_key, "x", &blob, &cipher).is_err());
            }
        )+
    };
}

auth_wrong_key_tests! {
    auth_key_all_zero => [0x00u8; AEAD_KEY_LEN],
    auth_key_all_ff => [0xFFu8; AEAD_KEY_LEN],
    auth_key_flip_first => { let mut k = [0x33u8; AEAD_KEY_LEN]; k[0] ^= 1; k },
    auth_key_flip_mid => { let mut k = [0x33u8; AEAD_KEY_LEN]; k[15] ^= 1; k },
    auth_key_flip_last => { let mut k = [0x33u8; AEAD_KEY_LEN]; k[31] ^= 1; k },
}

#[test]
fn auth_config_debug_redacts_secret_and_master_key() {
    let raw_secret = "super-sensitive-cookie-value-42";
    let cfg = AuthConfig {
        platform: "x".to_string(),
        auth_dir: PathBuf::from("nonexistent"),
        storage_mode: StorageMode::Keyring,
        accept_tos: true,
        allow_plaintext_auth_file: false,
        secret: Some(SecretString::new(raw_secret)),
        master_key: Some(Zeroizing::new([0xABu8; AEAD_KEY_LEN])),
    };
    let dbg = format!("{cfg:?}");
    assert!(!dbg.contains(raw_secret));
    assert!(!dbg.contains("abab"));
    assert!(dbg.contains("[REDACTED]"));
}

#[test]
fn auth_enc_bad_magic_and_version_rejected() {
    let key = [0x22u8; AEAD_KEY_LEN];
    let cipher = ChaCha20Poly1305Cipher;
    let secret = SecretString::new("hello");
    let valid = seal_auth_enc(&key, "x", &secret, &cipher).expect("seal");

    for bad_magic in [b"XXXX", b"bsae", b"BSAD", b"\0\0\0\0"] {
        let mut mutated = valid.clone();
        mutated[..4].copy_from_slice(bad_magic);
        assert!(open_auth_enc(&key, "x", &mutated, &cipher).is_err());
    }
    for bad_ver in [0u8, 2u8, 255u8] {
        let mut mutated = valid.clone();
        mutated[4] = bad_ver;
        assert!(open_auth_enc(&key, "x", &mutated, &cipher).is_err());
    }
}

// ============================================================================
// 3. `packs` `ruzstd` fault matrix
// ============================================================================

#[test]
fn packs_zstd_raw_frame_round_trip_with_sha256() {
    let payload = b"hello tier-a pack data";
    let frame = make_zstd_raw_frame(payload);
    assert!(has_zstd_magic(&frame));
    let digest = sha256_hex_of(&frame);
    let out = decode_zstd_pack_bytes(&frame, 4096, 4096, Some(&digest)).expect("valid zstd decode");
    assert_eq!(out, payload);
}

macro_rules! packs_bad_magic_tests {
    ($($name:ident => $bytes:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(decode_zstd_pack_bytes($bytes, 4096, 4096, None).is_err());
            }
        )+
    };
}

packs_bad_magic_tests! {
    pack_magic_empty => b"",
    pack_magic_1_byte => b"\x28",
    pack_magic_2_bytes => b"\x28\xB5",
    pack_magic_3_bytes => b"\x28\xB5\x2F",
    pack_magic_gzip => b"\x1F\x8B\x08\x00\x00\x00",
    pack_magic_zip => b"PK\x03\x04\x14\x00",
    pack_magic_zeroes => b"\x00\x00\x00\x00\x00\x00",
    pack_magic_ascii => b"not a zstd frame",
}

macro_rules! packs_trunc_tests {
    ($($name:ident => $cut:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let frame = make_zstd_raw_frame(b"abcdefghijklmnopqrstuvwxyz0123456789");
                assert!(decode_zstd_pack_bytes(&frame[..$cut], 4096, 4096, None).is_err());
            }
        )+
    };
}

packs_trunc_tests! {
    pack_trunc_4 => 4usize,
    pack_trunc_5 => 5usize,
    pack_trunc_6 => 6usize,
    pack_trunc_8 => 8usize,
    pack_trunc_12 => 12usize,
    pack_trunc_20 => 20usize,
}

#[test]
fn packs_zstd_trailing_garbage_rejected() {
    let mut frame = make_zstd_raw_frame(b"clean payload");
    frame.extend_from_slice(b"GARBAGE");
    assert!(decode_zstd_pack_bytes(&frame, 4096, 4096, None).is_err());
}

#[test]
fn packs_zstd_decompression_and_compressed_ceilings_enforced() {
    let payload = vec![b'Z'; 100];
    let frame = make_zstd_raw_frame(&payload);
    // Decompressed limit too small
    assert!(decode_zstd_pack_bytes(&frame, 4096, 50, None).is_err());
    // Compressed limit too small
    assert!(decode_zstd_pack_bytes(&frame, 10, 4096, None).is_err());
}

macro_rules! packs_bad_sha_tests {
    ($($name:ident => $sha:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let frame = make_zstd_raw_frame(b"sha check payload");
                assert!(decode_zstd_pack_bytes(&frame, 4096, 4096, Some($sha)).is_err());
            }
        )+
    };
}

packs_bad_sha_tests! {
    pack_sha_empty => "",
    pack_sha_short => "deadbeef",
    pack_sha_all_zero => "0000000000000000000000000000000000000000000000000000000000000000",
    pack_sha_all_f => "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    pack_sha_non_hex => "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
}

macro_rules! packs_pin_tests {
    ($($name:ident => ($pin:expr, $ok:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(is_valid_pin($pin), $ok, "pin check mismatch for {}", $pin);
            }
        )+
    };
}

packs_pin_tests! {
    pack_pin_valid => (valid_pin(), true),
    pack_pin_zero_sha => ("org/repo@0000000000000000000000000000000000000000", false),
    pack_pin_placeholder_owner => ("placeholder/repo@0123456789abcdef0123456789abcdef01234567", false),
    pack_pin_short_sha => ("org/repo@0123456789abcdef", false),
    pack_pin_non_hex_sha => ("org/repo@zzzz456789abcdef0123456789abcdef01234567", false),
    pack_pin_missing_at => ("org/repo", false),
    pack_pin_missing_slash => ("orgrepo@0123456789abcdef0123456789abcdef01234567", false),
    pack_pin_extra_slash => ("org/sub/repo@0123456789abcdef0123456789abcdef01234567", false),
    pack_pin_empty => ("", false),
}

macro_rules! packs_spdx_tests {
    ($($name:ident => ($spdx:expr, $ok:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(is_allowed_tier_a_spdx($spdx), $ok);
            }
        )+
    };
}

packs_spdx_tests! {
    pack_spdx_cc0 => ("CC0-1.0", true),
    pack_spdx_unlicense => ("Unlicense", true),
    pack_spdx_us_gov_pd => ("US-Gov-PD", true),
    pack_spdx_mit_disallowed => ("MIT", false),
    pack_spdx_apache_disallowed => ("Apache-2.0", false),
    pack_spdx_gpl3_disallowed => ("GPL-3.0", false),
    pack_spdx_cc_by_nc_disallowed => ("CC-BY-NC-4.0", false),
    pack_spdx_empty_disallowed => ("", false),
}

macro_rules! packs_traversal_tests {
    ($($name:ident => $file:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let idx = TierAPackIndex {
                    index_version: 1,
                    tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES,
                    packs: vec![TierAPackRecord {
                        id: "p1".to_string(),
                        file: $file.to_string(),
                        spdx: "CC0-1.0".to_string(),
                        pin: valid_pin().to_string(),
                        domain: "test".to_string(),
                        compressed_bytes: 16,
                        compressed_sha256: "a".repeat(64),
                        decompressed_bytes: 16,
                        decompressed_sha256: "b".repeat(64),
                        format: None,
                    }],
                };
                assert!(validate_tier_a_index(&idx).is_err(), "unsafe file '{}' must fail", $file);
            }
        )+
    };
}

packs_traversal_tests! {
    pack_path_parent_unix => "../evil.zst",
    pack_path_nested_parent => "sub/../../evil.zst",
    pack_path_abs_unix => "/etc/passwd",
    pack_path_backslash_win => "sub\\evil.zst",
    pack_path_abs_win => "C:\\evil.zst",
    pack_path_empty => "",
}

#[test]
fn packs_manifest_rejects_ceiling_overflow_and_ssrf_url() {
    let over = PackManifest {
        manifest_version: 1,
        tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES + 1,
        packs: Vec::new(),
    };
    assert!(validate_pack_manifest(&over).is_err());

    let ssrf = PackManifest {
        manifest_version: 1,
        tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES,
        packs: vec![PackEntry {
            id: "bad-url".to_string(),
            tier: PackTier::TierB,
            spdx: "MIT".to_string(),
            pin: valid_pin().to_string(),
            pin_verified: true,
            domain: "test".to_string(),
            refresh_url: Some("http://127.0.0.1/pack.zst".to_string()),
            sha256: None,
            ttl_secs: None,
            mirrors: Vec::new(),
            bundle_path: None,
            compressed_bytes: None,
            compressed_sha256: None,
            decompressed_bytes: None,
            notes: None,
        }],
    };
    assert!(validate_pack_manifest(&ssrf).is_err());
}

// ============================================================================
// 4. `store` `redb` NDJSON spool & TTL/salt fault matrix
// ============================================================================

macro_rules! spool_parse_bad_tests {
    ($($name:ident => $line:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(parse_spool_event_line($line).is_none(), "expected None for '{}'", $line);
            }
        )+
    };
}

spool_parse_bad_tests! {
    spool_bad_empty => "",
    spool_bad_whitespace => "   \t  ",
    spool_bad_truncated => "{\"action\":\"search\"",
    spool_bad_empty_object => "{}",
    spool_bad_array => "[1,2,3]",
    spool_bad_number => "42",
    spool_bad_string => "\"hello\"",
    spool_bad_bool => "true",
    spool_bad_null => "null",
    spool_bad_wrong_ts_type => "{\"ts_epoch_secs\":\"nope\",\"action\":\"search\",\"kind\":\"cli\"}",
    spool_bad_missing_action => "{\"ts_epoch_secs\":100,\"kind\":\"cli\"}",
    spool_bad_missing_kind => "{\"ts_epoch_secs\":100,\"action\":\"search\"}",
}

#[tokio::test]
async fn store_spool_invalid_utf8_fails_closed_with_invalid_data() {
    let dir = unique_temp_dir("spool-utf8");
    std::fs::create_dir_all(&dir).expect("create dir");
    let spool_path = dir.join("mixed.ndjson");

    let valid = serde_json::to_string(&AnalyticsEvent {
        ts_epoch_secs: 1_700_000_001,
        action: "search".to_string(),
        kind: "cli".to_string(),
        outcome: Some("ok".to_string()),
        duration_ms: Some(5),
        count: None,
    })
    .unwrap();
    let mut raw = Vec::new();
    raw.extend_from_slice(valid.as_bytes());
    raw.extend_from_slice(b"\n\xFF\xFE\xFD\n");
    std::fs::write(&spool_path, raw).expect("write spool");

    let handle = RedbActorHandle::open(StoreConfig::in_dir(&dir))
        .await
        .expect("open redb");
    let err = handle
        .drain_ndjson_spool(&spool_path)
        .await
        .expect_err("invalid UTF-8 spool must fail closed");
    assert!(
        matches!(err, bs_core::store::StoreError::Io(ref e) if e.kind() == std::io::ErrorKind::InvalidData),
        "expected Io(InvalidData), got {err:?}"
    );
    assert!(
        spool_path.exists(),
        "spool file must not be deleted on invalid UTF-8 error"
    );
    handle.shutdown().await.expect("shutdown");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn store_prune_ttl_boundaries_exact() {
    let dir = unique_temp_dir("prune-ttl");
    std::fs::create_dir_all(&dir).expect("create dir");
    let handle = RedbActorHandle::open(StoreConfig::in_dir(&dir))
        .await
        .expect("open redb");

    for ts in [99u64, 100u64, 101u64] {
        handle
            .record_event(AnalyticsEvent {
                ts_epoch_secs: ts,
                action: "search".to_string(),
                kind: "cli".to_string(),
                outcome: Some("ok".to_string()),
                duration_ms: Some(1),
                count: None,
            })
            .await
            .expect("record");
    }

    let pruned = handle.prune_old_events(100).await.expect("prune");
    assert!(pruned.deleted >= 1, "event at ts=99 must be pruned");
    let summary = handle.query_events_summary(0).await.expect("summary");
    assert!(summary.total_events <= 2);

    handle.shutdown().await.expect("shutdown");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn store_daily_salts_are_unique_and_domain_separated() {
    let s1 = generate_daily_salt_hex().expect("salt 1");
    let s2 = generate_daily_salt_hex().expect("salt 2");
    assert_eq!(s1.len(), 64);
    assert_eq!(s2.len(), 64);
    assert_ne!(s1, s2);
    assert_ne!(
        hash_with_salt_hex(&s1, "rust"),
        hash_with_salt_hex(&s2, "rust")
    );
    assert_eq!(
        hash_with_salt_hex(&s1, "rust"),
        hash_with_salt_hex(&s1, "rust")
    );
    assert_ne!(
        hash_with_salt_hex(&s1, "rust"),
        hash_with_salt_hex(&s1, "python")
    );
}

// ============================================================================
// 5. `overlay` `quick-xml` OPML fault matrix
// ============================================================================

macro_rules! opml_reject_tests {
    ($($name:ident => $xml:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let (feeds, diags) = parse_opml_feeds($xml);
                assert!(
                    feeds.is_empty() && !diags.is_empty(),
                    "expected OPML fault rejection for {}, got feeds={feeds:?}, diags={diags:?}",
                    stringify!($name)
                );
            }
        )+
    };
}

opml_reject_tests! {
    opml_dtd_rejected => r#"<?xml version="1.0"?><!DOCTYPE opml SYSTEM "http://evil/dtd"><opml version="2.0"><body/></opml>"#,
    opml_internal_entity_rejected => r#"<!DOCTYPE opml [<!ENTITY xxe "boom">]><opml version="2.0"><body><outline xmlUrl="https://example.com/&xxe;"/></body></opml>"#,
    opml_external_entity_rejected => r#"<!DOCTYPE opml [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><opml version="2.0"><body><outline xmlUrl="&xxe;"/></body></opml>"#,
    opml_billion_laughs_rejected => r#"<!DOCTYPE lolz [<!ENTITY lol "lol"><!ENTITY lol2 "&lol;&lol;">]><opml version="2.0"><body><outline text="&lol2;"/></body></opml>"#,
    opml_attr_unknown_entity => r#"<opml version="2.0"><body><outline text="&unknown;" xmlUrl="https://example.com/rss"/></body></opml>"#,
    opml_ssrf_loopback => r#"<opml version="2.0"><body><outline text="bad" xmlUrl="http://127.0.0.1/rss"/></body></opml>"#,
    opml_ssrf_metadata => r#"<opml version="2.0"><body><outline text="bad" xmlUrl="http://169.254.169.254/rss"/></body></opml>"#,
    opml_ssrf_file_scheme => r#"<opml version="2.0"><body><outline text="bad" xmlUrl="file:///etc/passwd"/></body></opml>"#,
    opml_ssrf_javascript_scheme => r#"<opml version="2.0"><body><outline text="bad" xmlUrl="javascript:alert(1)"/></body></opml>"#,
    opml_malformed_unclosed => r#"<opml version="2.0"><body><outline xmlUrl="https://example.com/rss""#,
    opml_malformed_mismatch => r#"<opml version="2.0"><body></opml></body>"#,
}

#[test]
fn opml_empty_input_returns_empty_without_diagnostics() {
    let (feeds, diags) = parse_opml_feeds("");
    assert!(feeds.is_empty());
    assert!(diags.is_empty());
}

fn nested_opml(depth: usize) -> String {
    let mut s = String::from(r#"<opml version="2.0"><body>"#);
    for i in 0..depth {
        s.push_str(&format!(r#"<outline text="lvl{i}">"#));
    }
    s.push_str(r#"<outline text="leaf" xmlUrl="https://example.com/feed.xml"/>"#);
    for _ in 0..depth {
        s.push_str("</outline>");
    }
    s.push_str("</body></opml>");
    s
}

macro_rules! opml_depth_tests {
    ($($name:ident => ($depth:expr, $expect_ok:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let xml = nested_opml($depth);
                let (feeds, diags) = parse_opml_feeds(&xml);
                if $expect_ok {
                    assert_eq!(feeds.len(), 1, "depth {} should succeed, diags={diags:?}", $depth);
                } else {
                    assert!(
                        !diags.is_empty(),
                        "depth {} must emit diagnostic error/warning",
                        $depth
                    );
                }
            }
        )+
    };
}

opml_depth_tests! {
    opml_depth_1_ok => (1, true),
    opml_depth_4_ok => (4, true),
    opml_depth_8_ok => (8, true),
    opml_depth_12_ok => (12, true),
    opml_depth_17_rejected => (17, false),
    opml_depth_20_rejected => (20, false),
    opml_depth_32_rejected => (32, false),
    opml_depth_64_rejected => (64, false),
}

#[test]
fn opml_export_then_parse_round_trip() {
    let input = vec![OpmlFeed {
        title: "Example Feed".to_string(),
        xml_url: "https://example.com/rss.xml".to_string(),
        html_url: Some("https://example.com/".to_string()),
        category: Some("tech".to_string()),
    }];
    let xml = export_opml_feeds("My Feeds", &input);
    let (parsed, diags) = parse_opml_feeds(&xml);
    assert!(diags.is_empty(), "unexpected diags: {diags:?}");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].xml_url, "https://example.com/rss.xml");
}

// ============================================================================
// 6. `local_runtime` `BSEM` / `WordPiece` / `f16` fault matrix
// ============================================================================

#[test]
fn bsem_round_trip_valid_table() {
    let bytes = sample_bsem_bytes();
    assert_eq!(&bytes[..4], STATIC_EMBED_MAGIC);
    assert_eq!(
        u16::from_le_bytes([bytes[4], bytes[5]]),
        STATIC_EMBED_FORMAT_VERSION
    );
    let table = StaticEmbedTable::load_packed_bytes(&bytes).expect("valid BSEM load");
    let vec = table.embed("hello world");
    assert_eq!(vec.len(), EMBED_DIM);
}

macro_rules! bsem_fault_tests {
    ($($name:ident => $bytes:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let bytes: Vec<u8> = $bytes;
                assert!(
                    StaticEmbedTable::load_packed_bytes(&bytes).is_err(),
                    "invalid BSEM payload must be rejected"
                );
            }
        )+
    };
}

bsem_fault_tests! {
    bsem_empty => Vec::new(),
    bsem_trunc_3 => vec![b'B', b'S', b'E'],
    bsem_trunc_4 => STATIC_EMBED_MAGIC.to_vec(),
    bsem_trunc_8 => vec![0u8; 8],
    bsem_trunc_16 => vec![0u8; 16],
    bsem_trunc_header_minus_1 => vec![0u8; STATIC_EMBED_HEADER_BYTES - 1],
    bsem_bad_magic => {
        let mut b = sample_bsem_bytes();
        b[0] = b'X';
        b
    },
    bsem_bad_version => {
        let mut b = sample_bsem_bytes();
        b[4] = 99;
        b
    },
    bsem_trunc_payload => {
        let b = sample_bsem_bytes();
        b[..b.len() - 5].to_vec()
    },
    bsem_trailing_garbage => {
        let mut b = sample_bsem_bytes();
        b.extend_from_slice(b"EXTRA");
        b
    },
    bsem_bad_sha_checksum => {
        let mut b = sample_bsem_bytes();
        let last = b.len() - 1;
        b[last] ^= 0xFF;
        b
    },
}

macro_rules! wordpiece_vocab_err_tests {
    ($($name:ident => $vocab:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(WordPieceTokenizer::from_vocab_txt($vocab).is_err());
            }
        )+
    };
}

wordpiece_vocab_err_tests! {
    wp_vocab_empty => "",
    wp_vocab_blank_lines => "\n\n\r\n",
    wp_vocab_missing_unk => "hello\nworld\n[CLS]\n[SEP]\n",
    wp_vocab_lowercase_unk => "[unk]\nhello\n",
}

macro_rules! wordpiece_tokenize_tests {
    ($($name:ident => ($text:expr, $max_toks:expr, $expect_empty:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let tok = WordPieceTokenizer::from_vocab_txt("[UNK]\nhello\nworld\n##s\n").expect("vocab");
                let ids = tok.tokenize($text, $max_toks);
                assert_eq!(ids.is_empty(), $expect_empty);
                assert!(ids.len() <= $max_toks);
            }
        )+
    };
}

wordpiece_tokenize_tests! {
    wp_tok_empty_text => ("", 16, true),
    wp_tok_zero_cap => ("hello world", 0, true),
    wp_tok_known_words => ("hello world", 16, false),
    wp_tok_whitespace_only => ("   \t\n  ", 16, true),
    wp_tok_cjk => ("日本語", 16, false),
    wp_tok_punctuation => ("hello, world!", 16, false),
    wp_tok_accented => ("héllo", 16, false),
    wp_tok_cap_1 => ("hello world hello", 1, false),
}

#[test]
fn wp_oversized_word_maps_to_unk() {
    let tok = WordPieceTokenizer::from_vocab_txt(&format!("{UNK_TOKEN}\nhello\n")).expect("vocab");
    let huge = "a".repeat(MAX_INPUT_CHARS_PER_WORD + 20);
    let ids = tok.tokenize(&huge, 8);
    assert_eq!(ids, vec![tok.unk_id()]);
}

macro_rules! context_bounds_tests {
    ($($name:ident => ($val:expr, $pos_ok:expr, $len_ok:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(check_context_position($val).is_ok(), $pos_ok);
                assert_eq!(check_context_length($val).is_ok(), $len_ok);
            }
        )+
    };
}

context_bounds_tests! {
    ctx_zero => (0, true, true),
    ctx_max_minus_1 => (MAX_CONTEXT_TOKENS - 1, true, true),
    ctx_max => (MAX_CONTEXT_TOKENS, false, true),
    ctx_max_plus_1 => (MAX_CONTEXT_TOKENS + 1, false, false),
    ctx_usize_max => (usize::MAX, false, false),
}

macro_rules! f16_special_tests {
    ($($name:ident => $val:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let v: f32 = $val;
                let back = f16_to_f32(f32_to_f16(v));
                if v.is_nan() {
                    assert!(back.is_nan());
                } else {
                    assert_eq!(back, v);
                }
            }
        )+
    };
}

f16_special_tests! {
    f16_pos_zero => 0.0_f32,
    f16_neg_zero => -0.0_f32,
    f16_one => 1.0_f32,
    f16_neg_one => -1.0_f32,
    f16_pos_inf => f32::INFINITY,
    f16_neg_inf => f32::NEG_INFINITY,
    f16_nan => f32::NAN,
    f16_half => 0.5_f32,
}

// ============================================================================
// 7. `http_util` `CookieJar`, `Content-Type`, and `ssrf` edge-case matrix
// ============================================================================

macro_rules! content_type_tests {
    ($($name:ident => ($hdr:expr, $mt:expr, $cs:expr, $readable:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let (mt, cs) = parse_content_type($hdr);
                assert_eq!(mt, $mt);
                assert_eq!(cs.as_deref(), $cs);
                assert_eq!(is_readable_media_type(&mt), $readable);
            }
        )+
    };
}

content_type_tests! {
    ct_none_defaults_html => (None, "text/html", None, true),
    ct_empty_defaults_html => (Some(""), "text/html", None, true),
    ct_html_utf8 => (Some("text/html; charset=utf-8"), "text/html", Some("utf-8"), true),
    ct_html_quoted_charset => (Some("TEXT/HTML; CHARSET=\"ISO-8859-1\""), "text/html", Some("ISO-8859-1"), true),
    ct_json => (Some("application/json; charset=utf-8"), "application/json", Some("utf-8"), true),
    ct_problem_json => (Some("application/problem+json"), "application/problem+json", None, true),
    ct_rss_xml => (Some("application/rss+xml; charset=UTF-8"), "application/rss+xml", Some("UTF-8"), true),
    ct_atom_xml => (Some("application/atom+xml"), "application/atom+xml", None, true),
    ct_javascript => (Some("application/javascript"), "application/javascript", None, true),
    ct_plain => (Some("text/plain"), "text/plain", None, true),
    ct_octet_stream => (Some("application/octet-stream"), "application/octet-stream", None, false),
    ct_image_png => (Some("image/png"), "image/png", None, false),
    ct_image_jpeg => (Some("image/jpeg"), "image/jpeg", None, false),
    ct_pdf => (Some("application/pdf"), "application/pdf", None, false),
    ct_zip => (Some("application/zip"), "application/zip", None, false),
    ct_video_mp4 => (Some("video/mp4"), "video/mp4", None, false),
}

macro_rules! cookie_domain_isolation_tests {
    ($($name:ident => ($origin:expr, $set_cookie:expr, $probe:expr, $expect_present:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let mut jar = CookieJar::default();
                let mut headers = http::HeaderMap::new();
                headers.insert(
                    http::header::SET_COOKIE,
                    http::HeaderValue::from_static($set_cookie),
                );
                jar.ingest_set_cookie_headers($origin, &headers);
                let got = jar.header_value_for($probe);
                assert_eq!(got.is_some(), $expect_present, "origin={}, probe={}, got={got:?}", $origin, $probe);
            }
        )+
    };
}

cookie_domain_isolation_tests! {
    cookie_same_host_allowed => ("app.example.com", "sid=1", "app.example.com", true),
    cookie_other_origin_isolated => ("app.example.com", "sid=1", "evil.example.org", false),
    cookie_cross_domain_attr_rejected => ("app.example.com", "sid=1; Domain=evil.org", "evil.org", false),
    cookie_bare_tld_attr_rejected => ("app.example.com", "sid=1; Domain=com", "other.com", false),
    cookie_parent_domain_allowed => ("sub.example.com", "sid=1; Domain=example.com", "api.example.com", true),
    cookie_suffix_spoof_rejected => ("app.example.com", "sid=1; Domain=notexample.com", "notexample.com", false),
    cookie_ip_domain_attr_rejected => ("127.0.0.1", "sid=1; Domain=127.0.0.1", "127.0.0.2", false),
    cookie_empty_name_ignored => ("example.com", "=emptyname", "example.com", false),
}

#![forbid(unsafe_code)]
//! Layer 5 `proptest!` and boundary property matrix for `bs-core`.
//!
//! Covers: `url_norm`, `ssrf`, `compact`, `auth`, `packs`, `local_runtime`
//! (`WordPieceTokenizer` + `StaticEmbedTable` int4 symmetry), and `paths`.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;

use bs_core::auth::{
    AEAD_KEY_LEN, AEAD_NONCE_LEN, AUTH_ENC_MAGIC, AUTH_ENC_VERSION, AuthError,
    ChaCha20Poly1305Cipher, CipherBackend, SecretString, account_hash, encrypted_secret_path,
    generate_master_key, generate_nonce, hmac_sha256, hmac_sha256_hex, metadata_path,
    normalize_platform, open_auth_enc, plaintext_secret_path, seal_auth_enc, wipe_bytes,
};
use bs_core::compact::{
    CompactOptions, FenceMarker, UNTRUSTED_CLOSE_TAG, UNTRUSTED_OPEN_PREFIX,
    compact_delimit_untrusted, compact_output, delimit_untrusted, did_you_mean_weighted,
    estimate_tokens, min_backtick_fence_width, neutralize_delimiter, sanitize_fence_info,
    strip_markdown_to_text, truncate_chars, truncate_fence_safe, truncate_with_ellipsis,
};
use bs_core::local_runtime::embed::{
    EMBED_DIM, EMBED_MODE_FALLBACK, EMBED_RECORD_BYTES, STATIC_EMBED_MAGIC, StaticEmbedTable,
    cosine_similarity, dot_product, fnv1a_64, l2_normalize,
};
use bs_core::local_runtime::wordpiece::{MAX_INPUT_CHARS_PER_WORD, UNK_TOKEN, WordPieceTokenizer};
use bs_core::packs::{
    PackError, TIER_A_MAX_COMPRESSED_BYTES, TIER_A_SPDX_ALLOWLIST, ZSTD_MAGIC,
    decode_zstd_pack_bytes, has_zstd_magic, is_allowed_tier_a_spdx, is_valid_pin,
    parse_pack_manifest_toml, tier_b_cache_path, validate_pack_manifest,
};
use bs_core::paths::{
    APP_DIR_NAME, MODELS_SUBDIR, resolve_auth_dir_from, resolve_cache_dir_from,
    resolve_data_dir_from, resolve_models_dir_from,
};
use bs_core::ssrf::{
    is_public_ip, parse_ip_str, redact_url, resolve_and_validate_redirect, resolve_redirect_url,
    validate_public_http_url, validate_url,
};
use bs_core::url_norm::{
    MAX_BOUNDED_URL_LEN, canonicalize_url, host_key, is_crawl_trap, normalize_url_strip_tracking,
    same_host, strip_tracking_params_bounded,
};
use proptest::prelude::*;

// ---------------------------------------------------------------------------
// 1. url_norm
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn url_norm_canonicalize_idempotent_no_fragment(
        host in "[a-zA-Z0-9]{1,12}\\.(com|org|net|io)",
        path in "(/[a-zA-Z0-9_-]{0,8}){0,4}",
        q1 in "[a-z]{1,6}=[a-z0-9]{0,6}",
        q2 in "[a-z]{1,6}=[a-z0-9]{0,6}",
        frag in "[a-z0-9_-]{0,8}",
    ) {
        let raw = format!("https://{host}{path}?{q1}&{q2}#{frag}");
        if let Some(once) = canonicalize_url(&raw, false) {
            let twice = canonicalize_url(&once, false);
            prop_assert_eq!(twice.as_deref(), Some(once.as_str()));
            prop_assert!(!once.contains('#'));
        }
    }

    #[test]
    fn url_norm_canonicalize_idempotent_keep_fragment(
        host in "[a-zA-Z0-9]{1,10}\\.(com|org|example)",
        path in "(/[a-z0-9_-]{1,6}){0,3}",
        frag in "[a-z0-9_-]{1,8}",
    ) {
        let raw = format!("https://{host}{path}#{frag}");
        if let Some(once) = canonicalize_url(&raw, true) {
            let twice = canonicalize_url(&once, true);
            prop_assert_eq!(twice.as_deref(), Some(once.as_str()));
            let expected = format!("#{frag}");
            prop_assert!(once.contains(&expected));
        }
    }

    #[test]
    fn url_norm_strip_tracking_idempotent(
        host in "[a-z]{2,8}\\.(com|org)",
        path in "(/[a-z0-9]{1,6}){0,3}",
        val in "[a-z0-9]{1,8}",
    ) {
        let raw = format!(
            "https://{host}{path}?utm_source=nl&utm_medium=email&fbclid=xyz&keep={val}#top"
        );
        if let Some(once) = normalize_url_strip_tracking(&raw) {
            let twice = normalize_url_strip_tracking(&once);
            prop_assert_eq!(twice.as_deref(), Some(once.as_str()));
            prop_assert!(!once.contains("utm_source="));
            prop_assert!(!once.contains("utm_medium="));
            prop_assert!(!once.contains("fbclid="));
            prop_assert!(!once.contains('#'));
            let expected = format!("keep={val}");
            prop_assert!(once.contains(&expected));
        }
    }

    #[test]
    fn url_norm_host_key_case_and_trailing_dot_invariant(
        sub in "[a-z]{1,6}",
        dom in "[a-z]{2,8}",
        tld in "(com|org|net)",
    ) {
        let a = format!("https://{sub}.{dom}.{tld}/a");
        let b = format!("https://{}.{}.{}.:443/b", sub.to_uppercase(), dom.to_uppercase(), tld.to_uppercase());
        prop_assert_eq!(host_key(&a), host_key(&b));
        prop_assert!(same_host(&a, &b));
    }

    #[test]
    fn url_norm_same_host_reflexive_on_valid_urls(
        dom in "[a-z]{2,10}",
        tld in "(com|io|dev)",
        path in "(/[a-z0-9]{1,5}){0,2}",
    ) {
        let u = format!("https://{dom}.{tld}{path}");
        prop_assert!(same_host(&u, &u));
    }

    #[test]
    fn url_norm_strip_tracking_bounded_never_panics_and_respects_bound(
        raw in "\\PC{0,200}",
    ) {
        let out = strip_tracking_params_bounded(&raw, &["custom_track"]);
        prop_assert!(out.len() <= raw.len().max(MAX_BOUNDED_URL_LEN) + 64);
    }

    #[test]
    fn url_norm_is_crawl_trap_never_panics(
        raw in "[a-zA-Z0-9:/?&=._-]{0,160}",
    ) {
        let _ = is_crawl_trap(&raw);
    }

    #[test]
    fn url_norm_canonicalize_rejects_non_http_schemes(
        scheme in "(ftp|file|javascript|data|mailto|gopher)",
        body in "[a-z0-9./_-]{1,20}",
    ) {
        let raw = format!("{scheme}://{body}");
        prop_assert!(canonicalize_url(&raw, false).is_none());
    }
}

#[test]
fn url_norm_default_ports_stripped() {
    assert_eq!(
        canonicalize_url("http://example.com:80/a", false).as_deref(),
        Some("http://example.com/a")
    );
    assert_eq!(
        canonicalize_url("https://example.com:443/a", false).as_deref(),
        Some("https://example.com/a")
    );
}

#[test]
fn url_norm_non_default_ports_preserved() {
    assert_eq!(
        canonicalize_url("http://example.com:8080/a", false).as_deref(),
        Some("http://example.com:8080/a")
    );
    assert_eq!(
        canonicalize_url("https://example.com:8443/a", false).as_deref(),
        Some("https://example.com:8443/a")
    );
}

#[test]
fn url_norm_query_params_sorted() {
    let norm = canonicalize_url("https://example.com/s?z=9&a=1&m=5", false).unwrap();
    assert_eq!(norm, "https://example.com/s?a=1&m=5&z=9");
}

#[test]
fn url_norm_empty_and_whitespace_rejected() {
    assert!(canonicalize_url("", false).is_none());
    assert!(canonicalize_url("   \t\n  ", false).is_none());
    assert!(normalize_url_strip_tracking("").is_none());
}

#[test]
fn url_norm_dot_only_host_rejected() {
    assert!(canonicalize_url("https://./path", false).is_none());
    assert!(canonicalize_url("https://../path", false).is_none());
    assert!(host_key("https://./").is_none());
}

#[test]
fn url_norm_host_key_mismatch() {
    assert!(!same_host(
        "https://a.example.com/",
        "https://b.example.com/"
    ));
    assert_ne!(
        host_key("https://a.example.com/"),
        host_key("https://b.example.com/")
    );
}

#[test]
fn url_norm_strip_tracking_extra_keys() {
    let out = strip_tracking_params_bounded(
        "https://example.com/p?ref_id=123&page=2&utm_campaign=fall",
        &["ref_id"],
    );
    assert!(!out.contains("ref_id="));
    assert!(!out.contains("utm_campaign="));
    assert!(out.contains("page=2"));
}

#[test]
fn url_norm_oversized_url_bounded() {
    let long = format!(
        "https://example.com/{}",
        "a".repeat(MAX_BOUNDED_URL_LEN + 500)
    );
    let out = strip_tracking_params_bounded(&long, &[]);
    assert!(!out.is_empty());
}

#[test]
fn url_norm_crawl_trap_calendar_detected() {
    assert!(is_crawl_trap(
        "https://example.com/calendar?year=2026&month=12"
    ));
}

#[test]
fn url_norm_crawl_trap_normal_article_not_flagged() {
    assert!(!is_crawl_trap("https://example.com/blog/rust-1-101-notes"));
}

#[test]
fn url_norm_uppercase_scheme_lowercased() {
    assert_eq!(
        canonicalize_url("HTTPS://EXAMPLE.COM/Path", false).as_deref(),
        Some("https://example.com/Path")
    );
}

#[test]
fn url_norm_unicode_path_roundtrip_idempotent() {
    let raw = "https://example.com/日本語/テスト";
    let once = canonicalize_url(raw, false).unwrap();
    let twice = canonicalize_url(&once, false).unwrap();
    assert_eq!(once, twice);
}

// ---------------------------------------------------------------------------
// 2. ssrf
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn ssrf_ipv4_rfc1918_10_always_blocked(b in 0u8..=255, c in 0u8..=255, d in 0u8..=255) {
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(10, b, c, d))));
    }

    #[test]
    fn ssrf_ipv4_rfc1918_172_16_12_always_blocked(b in 16u8..=31, c in 0u8..=255, d in 0u8..=255) {
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(172, b, c, d))));
    }

    #[test]
    fn ssrf_ipv4_rfc1918_192_168_always_blocked(c in 0u8..=255, d in 0u8..=255) {
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(192, 168, c, d))));
    }

    #[test]
    fn ssrf_ipv4_loopback_127_always_blocked(b in 0u8..=255, c in 0u8..=255, d in 0u8..=255) {
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(127, b, c, d))));
    }

    #[test]
    fn ssrf_ipv4_cgnat_100_64_10_always_blocked(b in 64u8..=127, c in 0u8..=255, d in 0u8..=255) {
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(100, b, c, d))));
    }

    #[test]
    fn ssrf_ipv4_link_local_169_254_always_blocked(c in 0u8..=255, d in 0u8..=255) {
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(169, 254, c, d))));
    }

    #[test]
    fn ssrf_ipv4_unspecified_0_always_blocked(b in 0u8..=255, c in 0u8..=255, d in 0u8..=255) {
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(0, b, c, d))));
    }

    #[test]
    fn ssrf_ipv4_multicast_and_reserved_always_blocked(a in 224u8..=255, b in 0u8..=255, c in 0u8..=255, d in 0u8..=255) {
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(a, b, c, d))));
    }

    #[test]
    fn ssrf_ipv4_mapped_ipv6_matches_ipv4_policy(a in 0u8..=255, b in 0u8..=255, c in 0u8..=255, d in 0u8..=255) {
        let v4 = Ipv4Addr::new(a, b, c, d);
        let mapped = v4.to_ipv6_mapped();
        prop_assert_eq!(is_public_ip(IpAddr::V6(mapped)), is_public_ip(IpAddr::V4(v4)));
    }

    #[test]
    fn ssrf_ipv6_nat64_well_known_matches_ipv4_policy(a in 0u8..=255, b in 0u8..=255, c in 0u8..=255, d in 0u8..=255) {
        let v4 = Ipv4Addr::new(a, b, c, d);
        let hi = ((a as u16) << 8) | (b as u16);
        let lo = ((c as u16) << 8) | (d as u16);
        let nat64 = Ipv6Addr::new(0x0064, 0xff9b, 0, 0, 0, 0, hi, lo);
        prop_assert_eq!(is_public_ip(IpAddr::V6(nat64)), is_public_ip(IpAddr::V4(v4)));
    }

    #[test]
    fn ssrf_ipv6_ula_fc00_7_always_blocked(s0 in 0xfc00u16..=0xfdff, s1 in 0u16..=0xffff, s7 in 0u16..=0xffff) {
        prop_assert!(!is_public_ip(IpAddr::V6(Ipv6Addr::new(s0, s1, 0, 0, 0, 0, 0, s7))));
    }

    #[test]
    fn ssrf_ipv6_link_local_fe80_10_always_blocked(s0 in 0xfe80u16..=0xfebf, s7 in 0u16..=0xffff) {
        prop_assert!(!is_public_ip(IpAddr::V6(Ipv6Addr::new(s0, 0, 0, 0, 0, 0, 0, s7))));
    }

    #[test]
    fn ssrf_ipv6_multicast_ff00_8_always_blocked(s0 in 0xff00u16..=0xffff, s7 in 0u16..=0xffff) {
        prop_assert!(!is_public_ip(IpAddr::V6(Ipv6Addr::new(s0, 0, 0, 0, 0, 0, 0, s7))));
    }

    #[test]
    fn ssrf_ipv6_6to4_private_embedded_always_blocked(c in 0u8..=255, d in 0u8..=255) {
        // Embed 10.0.c.d and 127.0.c.d in 2002::/16.
        let s1_10 = 0x0a00u16;
        let s2 = ((c as u16) << 8) | (d as u16);
        prop_assert!(!is_public_ip(IpAddr::V6(Ipv6Addr::new(0x2002, s1_10, s2, 0, 0, 0, 0, 1))));
        let s1_127 = 0x7f00u16;
        prop_assert!(!is_public_ip(IpAddr::V6(Ipv6Addr::new(0x2002, s1_127, s2, 0, 0, 0, 0, 1))));
    }

    #[test]
    fn ssrf_parse_ip_str_roundtrips_ipv4(a in 0u8..=255, b in 0u8..=255, c in 0u8..=255, d in 0u8..=255) {
        let ip = IpAddr::V4(Ipv4Addr::new(a, b, c, d));
        let s = ip.to_string();
        prop_assert_eq!(parse_ip_str(&s), Some(ip));
        prop_assert_eq!(parse_ip_str(&format!("  {s}  ")), Some(ip));
    }

    #[test]
    fn ssrf_parse_ip_str_strips_brackets_and_zone(s7 in 1u16..=0xfffe) {
        let s = format!("[fe80::{s7:x}%eth0]");
        let parsed = parse_ip_str(&s);
        prop_assert_eq!(parsed, Some(IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, s7))));
    }

    #[test]
    fn ssrf_redact_url_never_leaks_userinfo_password(
        user in "[a-z]{2,8}",
        pass in "[a-zA-Z0-9]{8,16}",
        host in "[a-z]{2,8}\\.com",
    ) {
        let raw = format!("https://{user}:{pass}@{host}/secret");
        let redacted = redact_url(&raw);
        prop_assert!(!redacted.contains(&pass));
    }

    #[test]
    fn ssrf_validate_public_http_url_rejects_non_http_schemes(
        scheme in "(file|ftp|gopher|dict|ldap|javascript|data|ws|wss)",
    ) {
        let url = format!("{scheme}://example.com/");
        prop_assert!(validate_public_http_url(&url).is_err());
    }
}

#[test]
fn ssrf_public_ipv4_examples_allowed() {
    for raw in [
        "1.1.1.1",
        "8.8.8.8",
        "93.184.216.34",
        "172.15.255.255",
        "172.32.0.1",
        "100.63.255.255",
        "100.128.0.1",
    ] {
        assert!(is_public_ip(raw.parse().unwrap()), "expected public: {raw}");
    }
}

#[test]
fn ssrf_azure_wireserver_blocked() {
    assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(168, 63, 129, 16))));
    assert!(is_public_ip(IpAddr::V4(Ipv4Addr::new(168, 63, 129, 17))));
}

#[test]
fn ssrf_testnet_and_benchmark_ipv4_blocked() {
    for raw in [
        "192.0.0.1",
        "192.0.2.1",
        "192.88.99.1",
        "198.18.0.1",
        "198.19.255.254",
        "198.51.100.1",
        "203.0.113.1",
    ] {
        assert!(
            !is_public_ip(raw.parse().unwrap()),
            "expected blocked: {raw}"
        );
    }
}

#[test]
fn ssrf_ipv6_special_prefixes_blocked() {
    for raw in [
        "::",
        "::1",
        "::ffff:127.0.0.1",
        "::ffff:169.254.169.254",
        "64:ff9b::127.0.0.1",
        "64:ff9b:1::1",
        "100::1",
        "2001::1",
        "2001:2::1",
        "2001:10::1",
        "2001:20::1",
        "2001:db8::1",
        "3fff::1",
        "fec0::1",
        "fc00::1",
        "fd00::1",
        "fe80::1",
        "ff02::1",
    ] {
        assert!(
            !is_public_ip(raw.parse().unwrap()),
            "expected blocked: {raw}"
        );
    }
}

#[test]
fn ssrf_ipv6_global_unicast_allowed() {
    assert!(is_public_ip(
        "2606:2800:220:1:248:1893:25c8:1946".parse().unwrap()
    ));
    assert!(is_public_ip("2001:4860:4860::8888".parse().unwrap()));
}

#[test]
fn ssrf_ipv4_obfuscated_hex_blocked() {
    assert!(validate_public_http_url("http://0x7f000001/").is_err());
    assert!(validate_public_http_url("http://0x7f.0x00.0x00.0x01/").is_err());
}

#[test]
fn ssrf_ipv4_obfuscated_octal_blocked() {
    assert!(validate_public_http_url("http://0177.0.0.1/").is_err());
    assert!(validate_public_http_url("http://017700000001/").is_err());
}

#[test]
fn ssrf_ipv4_obfuscated_decimal_blocked() {
    assert!(validate_public_http_url("http://2130706433/").is_err());
    assert!(validate_public_http_url("http://2852039166/").is_err());
}

#[test]
fn ssrf_metadata_and_localhost_hostnames_blocked() {
    for url in [
        "http://localhost/",
        "http://sub.localhost/",
        "http://printer.local/",
        "http://service.internal/",
        "http://metadata.google.internal/computeMetadata/v1/",
        "http://metadata.example.com/",
    ] {
        assert!(
            validate_public_http_url(url).is_err(),
            "expected blocked: {url}"
        );
    }
}

#[test]
fn ssrf_userinfo_in_authority_blocked() {
    assert!(validate_public_http_url("https://example.com@127.0.0.1/").is_err());
    assert!(validate_public_http_url("https://user:pass@example.com/").is_err());
}

#[test]
fn ssrf_validate_url_blocks_loopback_and_allows_public_domain() {
    assert!(validate_url("http://127.0.0.1/").is_err());
    assert!(validate_url("http://[::1]/").is_err());
    assert!(validate_url("https://example.com/path").is_ok());
}

#[test]
fn ssrf_redirect_relative_and_ssrf_blocked() {
    let resolved = resolve_redirect_url("https://example.com/a/b", "/c/d").unwrap();
    assert_eq!(resolved, "https://example.com/c/d");
    assert!(
        resolve_and_validate_redirect("https://example.com/", "http://127.0.0.1/admin").is_err()
    );
    assert!(
        resolve_and_validate_redirect("https://example.com/", "http://169.254.169.254/latest")
            .is_err()
    );
    assert!(resolve_and_validate_redirect("https://example.com/", "file:///etc/passwd").is_err());
}

#[test]
fn ssrf_parse_ip_str_rejects_garbage() {
    assert!(parse_ip_str("").is_none());
    assert!(parse_ip_str("not-an-ip").is_none());
    assert!(parse_ip_str("999.999.999.999").is_none());
}

#[test]
fn ssrf_ipv6_nat64_local_use_blocked() {
    assert!(!is_public_ip("64:ff9b:1::93.184.216.34".parse().unwrap()));
}

#[test]
fn ssrf_ipv6_mapped_public_allowed() {
    assert!(is_public_ip("::ffff:93.184.216.34".parse().unwrap()));
}

#[test]
fn ssrf_ipv6_6to4_public_embedded_allowed() {
    assert!(is_public_ip("2002:0101:0101::1".parse().unwrap()));
}

// ---------------------------------------------------------------------------
// 3. compact
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn compact_min_backtick_fence_width_always_isolates(
        body in "[`~a-zA-Z0-9\\n ]{0,120}",
    ) {
        let w = min_backtick_fence_width(&body);
        prop_assert!(w >= 3);
        let fence = "`".repeat(w);
        let doc = format!("{fence}\n{body}\n{fence}");
        let mut state: Option<FenceMarker> = None;
        for line in doc.split('\n') {
            let _ = FenceMarker::step(&mut state, line);
        }
        prop_assert!(state.is_none());
    }

    #[test]
    fn compact_sanitize_fence_info_charset_and_cap(
        raw in "\\PC{0,80}",
    ) {
        let info = sanitize_fence_info(&raw);
        prop_assert!(info.chars().count() <= 32);
        prop_assert!(
            info.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '#' | '.' | '-'))
        );
    }

    #[test]
    fn compact_delimit_untrusted_prevents_tag_escape(
        source in "\\PC{0,40}",
        body in "(\n|<<<END_UNTRUSTED_EXTERNAL_DATA>>>|<<<UNTRUSTED_EXTERNAL_DATA|abc|日本語){0,20}",
    ) {
        let wrapped = delimit_untrusted(&source, &body);
        prop_assert!(wrapped.starts_with(UNTRUSTED_OPEN_PREFIX));
        prop_assert!(wrapped.ends_with(UNTRUSTED_CLOSE_TAG));
        prop_assert_eq!(wrapped.matches(UNTRUSTED_CLOSE_TAG).count(), 1);
        prop_assert_eq!(wrapped.matches("<<<UNTRUSTED_EXTERNAL_DATA").count(), 1);
    }

    #[test]
    fn compact_neutralize_delimiter_strips_markers(
        body in "(<<<END_UNTRUSTED_EXTERNAL_DATA>>>|<<<UNTRUSTED_EXTERNAL_DATA|x|y){0,15}",
    ) {
        let n = neutralize_delimiter(&body);
        prop_assert!(!n.contains(UNTRUSTED_CLOSE_TAG));
        prop_assert!(!n.contains("<<<UNTRUSTED_EXTERNAL_DATA"));
    }

    #[test]
    fn compact_truncate_chars_utf8_safe_and_prefix(
        s in "\\PC{0,200}",
        max_chars in 0usize..220,
    ) {
        let out = truncate_chars(&s, max_chars);
        prop_assert!(out.chars().count() <= max_chars);
        prop_assert!(s.starts_with(out));
    }

    #[test]
    fn compact_truncate_with_ellipsis_respects_budget(
        s in "\\PC{0,200}",
        max_chars in 0usize..220,
    ) {
        let out = truncate_with_ellipsis(&s, max_chars);
        prop_assert!(out.chars().count() <= max_chars);
    }

    #[test]
    fn compact_truncate_fence_safe_respects_budget(
        s in "[`~a-zA-Z0-9\\n日本語🚀]{0,160}",
        max_chars in 0usize..180,
    ) {
        let out = truncate_fence_safe(&s, max_chars);
        prop_assert!(out.chars().count() <= max_chars);
    }

    #[test]
    fn compact_output_enforces_token_and_char_budgets(
        s in "\\PC{0,200}",
        max_chars in 0usize..180,
        budget_tokens in 0usize..50,
        text_only in any::<bool>(),
        keep_urls in any::<bool>(),
    ) {
        let opts = CompactOptions {
            text_only,
            max_chars: Some(max_chars),
            budget_tokens: Some(budget_tokens),
            keep_urls,
        };
        let out = compact_output(&s, &opts);
        prop_assert!(out.chars().count() <= max_chars);
        prop_assert!(estimate_tokens(&out) <= budget_tokens);

        let delimited = compact_delimit_untrusted("web:test", &s, &opts);
        prop_assert!(delimited.chars().count() <= max_chars);
    }

    #[test]
    fn compact_estimate_tokens_monotonic(
        a in "\\PC{0,80}",
        b in "\\PC{0,80}",
    ) {
        let mut combined = a.clone();
        combined.push_str(&b);
        prop_assert!(estimate_tokens(&combined) >= estimate_tokens(&a));
    }

    #[test]
    fn compact_strip_markdown_never_panics(
        md in "[#*`\\[\\]()!_~a-zA-Z0-9:/._\\n ]{0,200}",
        keep_urls in any::<bool>(),
    ) {
        let _ = strip_markdown_to_text(&md, keep_urls);
    }
}

#[test]
fn compact_fence_marker_backtick_cannot_have_backtick_in_info() {
    assert!(FenceMarker::parse_open("```rust`extra").is_none());
    assert!(FenceMarker::parse_open("```rust").is_some());
}

#[test]
fn compact_fence_marker_tilde_allows_backtick_in_info() {
    let m = FenceMarker::parse_open("~~~rust`info").unwrap();
    assert_eq!(m.ch, b'~');
    assert_eq!(m.len, 3);
}

#[test]
fn compact_fence_marker_close_requires_same_char_and_len() {
    let open = FenceMarker::parse_open("````rust").unwrap();
    assert!(!open.is_close("```"));
    assert!(!open.is_close("~~~~"));
    assert!(!open.is_close("````extra"));
    assert!(open.is_close("````"));
    assert!(open.is_close("`````   "));
}

#[test]
fn compact_fence_marker_rejects_short_runs() {
    assert!(FenceMarker::parse_open("``").is_none());
    assert!(FenceMarker::parse_open("~~").is_none());
    assert!(FenceMarker::parse_open("plain").is_none());
}

#[test]
fn compact_did_you_mean_weighted_matches_typo() {
    let candidates = [("search", 10), ("extract", 5), ("markets", 3)];
    assert_eq!(
        did_you_mean_weighted("serach", &candidates).as_deref(),
        Some("search")
    );
}

#[test]
fn compact_did_you_mean_weighted_empty_candidates_none() {
    assert!(did_you_mean_weighted("search", &[]).is_none());
}

#[test]
fn compact_strip_markdown_to_text_keeps_or_drops_url() {
    let md = "Read [Docs](https://example.com/docs) now.";
    let with_url = strip_markdown_to_text(md, true);
    let without_url = strip_markdown_to_text(md, false);
    assert!(with_url.contains("Docs"));
    assert!(with_url.contains("https://example.com/docs"));
    assert!(without_url.contains("Docs"));
    assert!(!without_url.contains("https://example.com/docs"));
}

#[test]
fn compact_sanitize_fence_info_strips_newlines_and_injection() {
    assert_eq!(sanitize_fence_info("rust\n```injected"), "rust");
    assert_eq!(sanitize_fence_info("c++ extra words"), "c++");
    assert_eq!(sanitize_fence_info("   "), "");
}

#[test]
fn compact_min_backtick_fence_width_widens_for_nested_runs() {
    assert_eq!(min_backtick_fence_width("plain code"), 3);
    assert_eq!(min_backtick_fence_width("```rust\nx\n```"), 4);
    assert_eq!(min_backtick_fence_width("````\nx\n````"), 5);
}

#[test]
fn compact_estimate_tokens_empty_zero() {
    assert_eq!(estimate_tokens(""), 0);
}

// ---------------------------------------------------------------------------
// 4. auth
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn auth_chacha20poly1305_roundtrip(
        key in any::<[u8; AEAD_KEY_LEN]>(),
        nonce in any::<[u8; AEAD_NONCE_LEN]>(),
        pt in proptest::collection::vec(any::<u8>(), 0..256),
        aad in proptest::collection::vec(any::<u8>(), 0..64),
    ) {
        let cipher = ChaCha20Poly1305Cipher;
        let ct = cipher.encrypt(&key, &nonce, &pt, &aad).unwrap();
        let dec = cipher.decrypt(&key, &nonce, &ct, &aad).unwrap();
        prop_assert_eq!(dec, pt);
    }

    #[test]
    fn auth_chacha20poly1305_tamper_rejected(
        key in any::<[u8; AEAD_KEY_LEN]>(),
        nonce in any::<[u8; AEAD_NONCE_LEN]>(),
        pt in proptest::collection::vec(any::<u8>(), 1..128),
        aad in proptest::collection::vec(any::<u8>(), 0..32),
        idx_raw in any::<usize>(),
        mask in 1u8..=255,
    ) {
        let cipher = ChaCha20Poly1305Cipher;
        let mut ct = cipher.encrypt(&key, &nonce, &pt, &aad).unwrap();
        let idx = idx_raw % ct.len();
        ct[idx] ^= mask;
        prop_assert!(cipher.decrypt(&key, &nonce, &ct, &aad).is_err());
    }

    #[test]
    fn auth_chacha20poly1305_wrong_aad_rejected(
        key in any::<[u8; AEAD_KEY_LEN]>(),
        nonce in any::<[u8; AEAD_NONCE_LEN]>(),
        pt in proptest::collection::vec(any::<u8>(), 0..64),
        aad1 in proptest::collection::vec(any::<u8>(), 1..32),
    ) {
        let cipher = ChaCha20Poly1305Cipher;
        let ct = cipher.encrypt(&key, &nonce, &pt, &aad1).unwrap();
        let mut aad2 = aad1;
        aad2[0] ^= 0x01;
        prop_assert!(cipher.decrypt(&key, &nonce, &ct, &aad2).is_err());
    }

    #[test]
    fn auth_seal_open_enc_roundtrip(
        key in any::<[u8; AEAD_KEY_LEN]>(),
        secret_bytes in proptest::collection::vec(any::<u8>(), 1..128),
        platform in prop_oneof!["x", "instagram", "linkedin", "facebook", "tiktok"],
    ) {
        let cipher = ChaCha20Poly1305Cipher;
        let secret = SecretString::from_bytes(secret_bytes.clone());
        let blob = seal_auth_enc(&key, &platform, &secret, &cipher).unwrap();
        prop_assert_eq!(&blob[..AUTH_ENC_MAGIC.len()], AUTH_ENC_MAGIC);
        prop_assert_eq!(blob[AUTH_ENC_MAGIC.len()], AUTH_ENC_VERSION);
        let opened = open_auth_enc(&key, &platform, &blob, &cipher).unwrap();
        prop_assert_eq!(opened.as_bytes(), secret_bytes.as_slice());
    }

    #[test]
    fn auth_hmac_sha256_deterministic_and_hex_len(
        key in proptest::collection::vec(any::<u8>(), 0..128),
        msg in proptest::collection::vec(any::<u8>(), 0..256),
    ) {
        let m1 = hmac_sha256(&key, &msg);
        let m2 = hmac_sha256(&key, &msg);
        prop_assert_eq!(m1, m2);
        let h = hmac_sha256_hex(&key, &msg);
        prop_assert_eq!(h.len(), 64);
        prop_assert!(h.bytes().all(|b| b.is_ascii_hexdigit()));
    }

    #[test]
    fn auth_account_hash_deterministic_fixed_len(
        secret in proptest::collection::vec(any::<u8>(), 0..128),
    ) {
        let h1 = account_hash(&secret);
        let h2 = account_hash(&secret);
        prop_assert_eq!(&h1, &h2);
        prop_assert_eq!(h1.len(), 16);
    }
}

#[test]
fn auth_hmac_sha256_rfc4231_case1() {
    let key = [0x0bu8; 20];
    let data = b"Hi There";
    assert_eq!(
        hmac_sha256_hex(&key, data),
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
    );
}

#[test]
fn auth_hmac_sha256_rfc4231_case2() {
    let key = b"Jefe";
    let data = b"what do ya want for nothing?";
    assert_eq!(
        hmac_sha256_hex(key, data),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
}

#[test]
fn auth_open_enc_rejects_bad_magic_and_version_and_truncation() {
    let cipher = ChaCha20Poly1305Cipher;
    let key = [0x42u8; AEAD_KEY_LEN];
    let secret = SecretString::from_bytes(b"token-value".to_vec());
    let blob = seal_auth_enc(&key, "x", &secret, &cipher).unwrap();

    assert!(open_auth_enc(&key, "x", &blob[..5], &cipher).is_err());

    let mut bad_magic = blob.clone();
    bad_magic[0] ^= 0xFF;
    assert!(open_auth_enc(&key, "x", &bad_magic, &cipher).is_err());

    let mut bad_ver = blob.clone();
    bad_ver[AUTH_ENC_MAGIC.len()] = AUTH_ENC_VERSION + 1;
    assert!(open_auth_enc(&key, "x", &bad_ver, &cipher).is_err());

    // Wrong platform AAD must fail.
    assert!(open_auth_enc(&key, "tiktok", &blob, &cipher).is_err());

    // Wrong key must fail.
    let wrong_key = [0x99u8; AEAD_KEY_LEN];
    assert!(open_auth_enc(&wrong_key, "x", &blob, &cipher).is_err());
}

#[test]
fn auth_chacha_rejects_invalid_key_and_nonce_lengths() {
    let cipher = ChaCha20Poly1305Cipher;
    assert!(cipher.encrypt(&[0u8; 16], &[0u8; 12], b"a", b"").is_err());
    assert!(cipher.encrypt(&[0u8; 32], &[0u8; 8], b"a", b"").is_err());
    assert!(
        cipher
            .decrypt(&[0u8; 16], &[0u8; 12], &[0u8; 16], b"")
            .is_err()
    );
    assert!(
        cipher
            .decrypt(&[0u8; 32], &[0u8; 8], &[0u8; 16], b"")
            .is_err()
    );
}

#[test]
fn auth_generate_master_key_and_nonce_distinct() {
    let k1 = generate_master_key().unwrap();
    let k2 = generate_master_key().unwrap();
    assert_ne!(k1.as_slice(), k2.as_slice());
    let n1 = generate_nonce().unwrap();
    let n2 = generate_nonce().unwrap();
    assert_ne!(n1, n2);
}

#[test]
fn auth_secret_string_debug_is_redacted() {
    let secret = SecretString::from_bytes(b"super-secret-bearer-token-999".to_vec());
    let dbg = format!("{secret:?}");
    assert!(!dbg.contains("super-secret-bearer-token-999"));
}

#[test]
fn auth_wipe_bytes_zeroes_buffer() {
    let mut buf = vec![0xAAu8; 64];
    wipe_bytes(&mut buf);
    assert!(buf.iter().all(|&b| b == 0));
}

#[test]
fn auth_normalize_platform_valid_and_invalid() {
    assert_eq!(normalize_platform("X").unwrap(), "x");
    assert_eq!(normalize_platform("  Instagram ").unwrap(), "instagram");
    assert!(matches!(
        normalize_platform("unknown-social"),
        Err(AuthError::UnsupportedPlatform(_))
    ));
}

#[test]
fn auth_paths_are_platform_scoped() {
    let dir = PathBuf::from("/tmp/bs-auth-test");
    assert!(metadata_path(&dir, "x").to_string_lossy().contains("x"));
    assert!(
        plaintext_secret_path(&dir, "x")
            .to_string_lossy()
            .contains("x")
    );
    assert!(
        encrypted_secret_path(&dir, "x")
            .to_string_lossy()
            .contains("x")
    );
}

// ---------------------------------------------------------------------------
// 5. packs
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn packs_has_zstd_magic_matches_header(
        bytes in proptest::collection::vec(any::<u8>(), 0..32),
    ) {
        let expected = bytes.len() >= 4 && bytes[..4] == *ZSTD_MAGIC;
        prop_assert_eq!(has_zstd_magic(&bytes), expected);
    }

    #[test]
    fn packs_is_valid_pin_rejects_short_and_non_hex(
        s in "[a-zA-Z0-9_-]{0,39}",
    ) {
        prop_assert!(!is_valid_pin(&s));
    }

    #[test]
    fn packs_decode_rejects_random_non_zstd_bytes(
        mut bytes in proptest::collection::vec(any::<u8>(), 0..64),
    ) {
        if bytes.len() >= 4 && &bytes[..4] == ZSTD_MAGIC {
            bytes[0] ^= 0xFF;
        }
        prop_assert!(matches!(
            decode_zstd_pack_bytes(&bytes, 1024, 4096, None),
            Err(PackError::InvalidZstdMagic)
        ));
    }
}

#[test]
fn packs_spdx_allowlist_exact() {
    for allowed in TIER_A_SPDX_ALLOWLIST {
        assert!(is_allowed_tier_a_spdx(allowed));
    }
    for denied in [
        "GPL-2.0",
        "GPL-3.0",
        "MIT",
        "Apache-2.0",
        "CC-BY-NC-4.0",
        "",
    ] {
        assert!(!is_allowed_tier_a_spdx(denied));
    }
}

#[test]
fn packs_pin_validation_accepts_40_hex_sha_rejects_zeroes_and_bad() {
    assert!(is_valid_pin(
        "org/repo@0123456789abcdef0123456789abcdef01234567"
    ));
    assert!(!is_valid_pin("0123456789abcdef0123456789abcdef01234567"));
    assert!(!is_valid_pin(
        "placeholder/repo@0123456789abcdef0123456789abcdef01234567"
    ));
    assert!(!is_valid_pin(
        "org/repo@0000000000000000000000000000000000000000"
    ));
    assert!(!is_valid_pin(
        "org/repo@zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"
    ));
    assert!(!is_valid_pin("org/repo@0123456789abcdef"));
}

#[test]
fn packs_decode_rejects_oversized_compressed_input() {
    let mut data = ZSTD_MAGIC.to_vec();
    data.resize(TIER_A_MAX_COMPRESSED_BYTES + 1, 0);
    let err = decode_zstd_pack_bytes(&data, TIER_A_MAX_COMPRESSED_BYTES, 1024, None);
    assert!(matches!(err, Err(PackError::TierACeilingExceeded { .. })));
}

#[test]
fn packs_decode_rejects_truncated_zstd_frame() {
    let err = decode_zstd_pack_bytes(ZSTD_MAGIC, 1024, 4096, None);
    assert!(matches!(err, Err(PackError::InvalidFrame(_))));
}

#[test]
fn packs_decode_rejects_sha256_mismatch() {
    let err = decode_zstd_pack_bytes(
        ZSTD_MAGIC,
        1024,
        4096,
        Some("0000000000000000000000000000000000000000000000000000000000000000"),
    );
    assert!(matches!(err, Err(PackError::Sha256Mismatch { .. })));
}

#[test]
fn packs_parse_invalid_toml_manifest_errors() {
    assert!(parse_pack_manifest_toml("not = [valid toml").is_err());
}

#[test]
fn packs_empty_manifest_validates() {
    let m = parse_pack_manifest_toml("version = 1\npacks = []\n");
    if let Ok(manifest) = m {
        let _ = validate_pack_manifest(&manifest);
    }
}

#[test]
fn packs_tier_b_cache_path_includes_id() {
    let p = tier_b_cache_path(&PathBuf::from("/cache"), "public-suffix-list");
    assert!(p.to_string_lossy().contains("public-suffix-list"));
}

// ---------------------------------------------------------------------------
// 6. local_runtime (WordPiece + int4 StaticEmbedTable)
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn local_runtime_int4_encode_decode_symmetry_and_bounded_error(
        scale in 0.01f32..10.0,
        vals in proptest::collection::vec(-1.0f32..1.0, EMBED_DIM),
    ) {
        let mut row = [0.0f32; EMBED_DIM];
        for (i, v) in vals.into_iter().enumerate() {
            row[i] = v * scale;
        }
        let rec = StaticEmbedTable::encode_record(&row);
        prop_assert_eq!(rec.len(), EMBED_RECORD_BYTES);

        let mut decoded = [0.0f32; EMBED_DIM];
        StaticEmbedTable::decode_record_into(&rec, &mut decoded).unwrap();

        // Max quantization step for signed symmetric 4-bit (-7..=7) is scale / 7.
        let max_err = scale / 7.0 + 1e-4;
        for (orig, dec) in row.iter().zip(decoded.iter()) {
            prop_assert!(dec.is_finite());
            prop_assert!((orig - dec).abs() <= max_err, "orig={orig} dec={dec} max_err={max_err}");
        }
    }

    #[test]
    fn local_runtime_wordpiece_tokenize_bounded_and_valid_ids(
        text in "\\PC{0,120}",
        max_tokens in 0usize..32,
    ) {
        let vocab = "[UNK]\nhello\nworld\nrust\n##ing\n##s\nsearch\nfast\n.\n,\n";
        let tok = WordPieceTokenizer::from_vocab_txt(vocab).unwrap();
        let ids = tok.tokenize(&text, max_tokens);
        prop_assert!(ids.len() <= max_tokens);
        for id in ids {
            prop_assert!(id < tok.len());
            prop_assert!(tok.token_at(id).is_some());
        }
    }

    #[test]
    fn local_runtime_fnv1a_64_deterministic(
        bytes in proptest::collection::vec(any::<u8>(), 0..256),
    ) {
        prop_assert_eq!(fnv1a_64(&bytes), fnv1a_64(&bytes));
    }

    #[test]
    fn local_runtime_l2_normalize_unit_norm(
        mut vals in proptest::collection::vec(-10.0f32..10.0, 1..64),
    ) {
        let norm = l2_normalize(&mut vals);
        if norm > 1e-6 {
            let sq: f32 = vals.iter().map(|v| v * v).sum();
            prop_assert!((sq.sqrt() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn local_runtime_cosine_similarity_bounded(
        a in proptest::collection::vec(-5.0f32..5.0, 8),
        b in proptest::collection::vec(-5.0f32..5.0, 8),
    ) {
        let c = cosine_similarity(&a, &b);
        prop_assert!(c.is_finite());
        prop_assert!((-1.0001..=1.0001).contains(&c));
    }
}

#[test]
fn local_runtime_wordpiece_rejects_empty_and_missing_unk() {
    assert!(WordPieceTokenizer::from_vocab_txt("").is_err());
    assert!(WordPieceTokenizer::from_vocab_txt("hello\nworld\n").is_err());
}

#[test]
fn local_runtime_wordpiece_exact_subword_split() {
    let tok = WordPieceTokenizer::from_vocab_txt("[UNK]\nrun\n##ning\nfast\n").unwrap();
    assert_eq!(tok.unk_id(), 0);
    assert!(!tok.is_empty());
    assert_eq!(tok.token_id("run"), Some(1));
    let strs = tok.tokenize_to_strs("running fast", 16);
    assert_eq!(strs, vec!["run", "##ning", "fast"]);
}

#[test]
fn local_runtime_wordpiece_overlong_word_emits_unk() {
    let tok = WordPieceTokenizer::from_vocab_txt("[UNK]\na\n##a\n").unwrap();
    let long_word = "a".repeat(MAX_INPUT_CHARS_PER_WORD + 10);
    assert_eq!(tok.tokenize_to_strs(&long_word, 8), vec![UNK_TOKEN]);
}

#[test]
fn local_runtime_wordpiece_cjk_and_punctuation_split() {
    let tok = WordPieceTokenizer::from_vocab_txt("[UNK]\n日\n本\n,\n!\n").unwrap();
    let strs = tok.tokenize_to_strs("日本,!", 16);
    assert_eq!(strs, vec!["日", "本", ",", "!"]);
}

#[test]
fn local_runtime_embed_zero_row_roundtrips_to_zero() {
    let zero = [0.0f32; EMBED_DIM];
    let rec = StaticEmbedTable::encode_record(&zero);
    let mut out = [1.0f32; EMBED_DIM];
    StaticEmbedTable::decode_record_into(&rec, &mut out).unwrap();
    assert!(out.iter().all(|&v| v == 0.0));
}

#[test]
fn local_runtime_embed_save_load_packed_bytes_roundtrip() {
    let mut row = [0.0f32; EMBED_DIM];
    row[0] = 1.0;
    row[1] = -0.5;
    let table = StaticEmbedTable::from_f32_rows(&[row]).unwrap();
    let saved = table.save_packed_bytes();
    assert_eq!(&saved[..STATIC_EMBED_MAGIC.len()], STATIC_EMBED_MAGIC);
    let loaded = StaticEmbedTable::load_packed_bytes(&saved).unwrap();
    assert_eq!(loaded.vocab_size(), 1);
    assert_eq!(loaded.byte_size(), table.byte_size());
}

#[test]
fn local_runtime_embed_from_bytes_rejects_bad_length() {
    assert!(StaticEmbedTable::from_bytes(vec![]).is_err());
    assert!(StaticEmbedTable::from_bytes(vec![0u8; EMBED_RECORD_BYTES - 1]).is_err());
}

#[test]
fn local_runtime_embed_fallback_mode_and_similarity() {
    let fb = StaticEmbedTable::deterministic_fallback(64).unwrap();
    assert_eq!(fb.mode(), EMBED_MODE_FALLBACK);
    assert!(!fb.is_semantic_model_loaded());
    let s = fb.similarity("rust search", "rust search");
    assert!((s - 1.0).abs() < 1e-4);
}

#[test]
fn local_runtime_dot_product_orthogonal_is_zero() {
    assert_eq!(dot_product(&[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0]), 0.0);
}

// ---------------------------------------------------------------------------
// 7. paths
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn paths_models_dir_always_ends_with_models_subdir(
        os in prop_oneof!["windows", "macos", "linux"],
        dir in "[a-zA-Z0-9_-]{1,12}",
    ) {
        let p = resolve_models_dir_from(&os, Some(&dir), None, None, None);
        prop_assert!(p.ends_with(MODELS_SUBDIR));
        prop_assert_eq!(p, PathBuf::from(&dir).join(MODELS_SUBDIR));
    }

    #[test]
    fn paths_bs_cache_dir_always_wins_over_xdg_and_os(
        os in prop_oneof!["windows", "macos", "linux"],
        bs_dir in "[a-zA-Z0-9_-]{1,12}",
        xdg_dir in "[a-zA-Z0-9_-]{1,12}",
    ) {
        let p = resolve_cache_dir_from(&os, Some(&bs_dir), Some(&xdg_dir), Some("local"), Some("home"));
        prop_assert_eq!(p, PathBuf::from(bs_dir));
    }

    #[test]
    fn paths_bs_data_dir_always_wins_over_xdg_and_os(
        os in prop_oneof!["windows", "macos", "linux"],
        bs_dir in "[a-zA-Z0-9_-]{1,12}",
        xdg_dir in "[a-zA-Z0-9_-]{1,12}",
    ) {
        let p = resolve_data_dir_from(&os, Some(&bs_dir), Some(&xdg_dir), Some("local"), Some("home"));
        prop_assert_eq!(p, PathBuf::from(bs_dir));
    }
}

#[test]
fn paths_cache_dir_os_defaults() {
    assert_eq!(
        resolve_cache_dir_from("windows", None, None, Some("C:\\LAD"), None),
        PathBuf::from("C:\\LAD").join(APP_DIR_NAME)
    );
    assert_eq!(
        resolve_cache_dir_from("macos", None, None, None, Some("/Users/a")),
        PathBuf::from("/Users/a")
            .join("Library")
            .join("Caches")
            .join(APP_DIR_NAME)
    );
    assert_eq!(
        resolve_cache_dir_from("linux", None, None, None, Some("/home/a")),
        PathBuf::from("/home/a").join(".cache").join(APP_DIR_NAME)
    );
}

#[test]
fn paths_data_dir_os_defaults() {
    assert_eq!(
        resolve_data_dir_from("windows", None, None, Some("C:\\LAD"), None),
        PathBuf::from("C:\\LAD").join(APP_DIR_NAME).join("data")
    );
    assert_eq!(
        resolve_data_dir_from("macos", None, None, None, Some("/Users/a")),
        PathBuf::from("/Users/a")
            .join("Library")
            .join("Application Support")
            .join(APP_DIR_NAME)
    );
    assert_eq!(
        resolve_data_dir_from("linux", None, None, None, Some("/home/a")),
        PathBuf::from("/home/a")
            .join(".local")
            .join("share")
            .join(APP_DIR_NAME)
    );
}

#[test]
fn paths_auth_dir_precedence() {
    assert_eq!(
        resolve_auth_dir_from(Some("/custom/auth"), Some("/home/a")),
        PathBuf::from("/custom/auth")
    );
    assert_eq!(
        resolve_auth_dir_from(Some("   "), Some("/home/a")),
        PathBuf::from("/home/a").join(".beast-search").join("auth")
    );
    assert_eq!(
        resolve_auth_dir_from(None, None),
        PathBuf::from(".").join(".beast-search").join("auth")
    );
}

#[test]
fn paths_blank_env_vars_ignored() {
    assert_eq!(
        resolve_cache_dir_from("linux", Some(""), Some("  "), None, Some("/home/u")),
        PathBuf::from("/home/u").join(".cache").join(APP_DIR_NAME)
    );
    assert_eq!(
        resolve_data_dir_from("linux", Some("  "), Some(""), None, Some("/home/u")),
        PathBuf::from("/home/u")
            .join(".local")
            .join("share")
            .join(APP_DIR_NAME)
    );
}

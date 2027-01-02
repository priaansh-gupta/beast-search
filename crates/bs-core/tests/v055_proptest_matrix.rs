//! v0.5.5 comprehensive matrix & property-based tests for `bs-core`.
//!
//! Zero network calls, deterministic, fast.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;

use async_trait::async_trait;
use proptest::prelude::*;

use bs_core::error::{BeastError, Result};
use bs_core::fs_atomic::is_transient_windows_lock;
use bs_core::resolver::{DnsLookup, PinnedResolver};
use bs_core::ssrf::{
    is_public_ip, parse_ip_str, redact_url, resolve_and_validate_redirect, strip_query_params,
    validate_public_http_url, validate_url_with,
};
use bs_core::url_norm::{canonicalize_url, host_key, normalize_url_strip_tracking, same_host};

struct StaticDns(Vec<IpAddr>);

#[async_trait]
impl DnsLookup for StaticDns {
    async fn lookup(&self, _host: &str, port: u16) -> Result<Vec<SocketAddr>> {
        Ok(self.0.iter().map(|ip| SocketAddr::new(*ip, port)).collect())
    }
}

struct EmptyDns;

#[async_trait]
impl DnsLookup for EmptyDns {
    async fn lookup(&self, _host: &str, _port: u16) -> Result<Vec<SocketAddr>> {
        Ok(Vec::new())
    }
}

// ---------------------------------------------------------------------------
// 1. SSRF: is_public_ip matrices (IPv4, IPv6, NAT64, 6to4, mapped, special)
// ---------------------------------------------------------------------------

macro_rules! non_public_ip_tests {
    ($($name:ident => $ip:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let ip: IpAddr = $ip.parse().expect("valid IP literal");
                assert!(!is_public_ip(ip), "expected non-public: {}", $ip);
            }
        )+
    };
}

macro_rules! public_ip_tests {
    ($($name:ident => $ip:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let ip: IpAddr = $ip.parse().expect("valid IP literal");
                assert!(is_public_ip(ip), "expected public: {}", $ip);
            }
        )+
    };
}

non_public_ip_tests! {
    ip_v4_unspecified_zero => "0.0.0.0",
    ip_v4_this_network_mid => "0.10.20.30",
    ip_v4_this_network_end => "0.255.255.255",
    ip_v4_rfc1918_10_start => "10.0.0.0",
    ip_v4_rfc1918_10_mid => "10.0.0.1",
    ip_v4_rfc1918_10_end => "10.255.255.255",
    ip_v4_cgnat_start => "100.64.0.0",
    ip_v4_cgnat_mid => "100.100.100.100",
    ip_v4_cgnat_end => "100.127.255.255",
    ip_v4_loopback_start => "127.0.0.0",
    ip_v4_loopback_std => "127.0.0.1",
    ip_v4_loopback_end => "127.255.255.255",
    ip_v4_azure_wireserver => "168.63.129.16",
    ip_v4_link_local_start => "169.254.0.1",
    ip_v4_cloud_metadata => "169.254.169.254",
    ip_v4_link_local_end => "169.254.255.254",
    ip_v4_rfc1918_172_start => "172.16.0.0",
    ip_v4_rfc1918_172_mid => "172.24.1.1",
    ip_v4_rfc1918_172_end => "172.31.255.255",
    ip_v4_ietf_protocol => "192.0.0.1",
    ip_v4_test_net_1 => "192.0.2.1",
    ip_v4_relay_6to4 => "192.88.99.1",
    ip_v4_rfc1918_192_start => "192.168.0.0",
    ip_v4_rfc1918_192_mid => "192.168.1.1",
    ip_v4_rfc1918_192_end => "192.168.255.255",
    ip_v4_benchmark_18 => "198.18.0.1",
    ip_v4_benchmark_19 => "198.19.255.254",
    ip_v4_test_net_2 => "198.51.100.1",
    ip_v4_test_net_3 => "203.0.113.1",
    ip_v4_multicast_start => "224.0.0.1",
    ip_v4_multicast_end => "239.255.255.255",
    ip_v4_reserved => "240.0.0.1",
    ip_v4_broadcast => "255.255.255.255",
    // IPv6 special / mapped / NAT64 / 6to4
    ip_v6_unspecified => "::",
    ip_v6_loopback => "::1",
    ip_v6_compat_deprecated => "::93.184.215.14",
    ip_v6_mapped_zero => "::ffff:0.0.0.0",
    ip_v6_mapped_10 => "::ffff:10.0.0.1",
    ip_v6_mapped_cgnat => "::ffff:100.64.0.1",
    ip_v6_mapped_loopback => "::ffff:127.0.0.1",
    ip_v6_mapped_azure => "::ffff:168.63.129.16",
    ip_v6_mapped_metadata => "::ffff:169.254.169.254",
    ip_v6_mapped_172 => "::ffff:172.16.0.1",
    ip_v6_mapped_192 => "::ffff:192.168.1.1",
    ip_v6_mapped_multicast => "::ffff:224.0.0.1",
    ip_v6_mapped_broadcast => "::ffff:255.255.255.255",
    ip_v6_nat64_zero => "64:ff9b::0.0.0.0",
    ip_v6_nat64_loopback => "64:ff9b::7f00:1",
    ip_v6_nat64_10 => "64:ff9b::a00:1",
    ip_v6_nat64_azure => "64:ff9b::a83f:8110",
    ip_v6_nat64_metadata => "64:ff9b::a9fe:a9fe",
    ip_v6_nat64_192 => "64:ff9b::c0a8:101",
    ip_v6_nat64_local_use => "64:ff9b:1::1",
    ip_v6_discard => "100::1",
    ip_v6_teredo => "2001::1",
    ip_v6_benchmark => "2001:2::1",
    ip_v6_orchid => "2001:10::1",
    ip_v6_orchid_v2 => "2001:20::1",
    ip_v6_docs_db8 => "2001:db8::1",
    ip_v6_docs_3fff_start => "3fff::",
    ip_v6_docs_3fff_end => "3fff:0fff:ffff::1",
    ip_v6_6to4_loopback => "2002:7f00:1::1",
    ip_v6_6to4_azure => "2002:a83f:8110::1",
    ip_v6_6to4_metadata => "2002:a9fe:a9fe::1",
    ip_v6_6to4_192 => "2002:c0a8:101::1",
    ip_v6_ula_fc => "fc00::1",
    ip_v6_ula_fd => "fd12:3456::1",
    ip_v6_link_local => "fe80::1",
    ip_v6_site_local => "fec0::1",
    ip_v6_multicast => "ff02::1",
}

public_ip_tests! {
    pub_v4_cloudflare => "1.1.1.1",
    pub_v4_google => "8.8.8.8",
    pub_v4_before_10 => "9.255.255.255",
    pub_v4_after_10 => "11.0.0.0",
    pub_v4_example => "93.184.215.14",
    pub_v4_before_cgnat => "100.63.255.255",
    pub_v4_after_cgnat => "100.128.0.0",
    pub_v4_before_azure => "168.63.129.15",
    pub_v4_after_azure => "168.63.129.17",
    pub_v4_before_ll => "169.253.255.255",
    pub_v4_after_ll => "169.255.0.0",
    pub_v4_before_172 => "172.15.255.255",
    pub_v4_after_172 => "172.32.0.0",
    pub_v4_last_unicast => "223.255.255.254",
    pub_v6_after_orchid => "2001:30::1",
    pub_v6_google => "2001:4860:4860::8888",
    pub_v6_cloudflare => "2606:4700:4700::1111",
    pub_v6_after_3fff_docs => "3fff:1000::1",
    pub_v6_mapped_cloudflare => "::ffff:1.1.1.1",
    pub_v6_mapped_google => "::ffff:8.8.8.8",
    pub_v6_mapped_example => "::ffff:93.184.215.14",
    pub_v6_nat64_cloudflare => "64:ff9b::101:101",
    pub_v6_nat64_google => "64:ff9b::808:808",
    pub_v6_6to4_google => "2002:0808:0808::1",
}

// ---------------------------------------------------------------------------
// 2. SSRF: parse_ip_str matrix
// ---------------------------------------------------------------------------

macro_rules! parse_ip_tests {
    ($($name:ident => ($raw:expr, $expected:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let expected: Option<IpAddr> = $expected.map(|s: &str| s.parse().unwrap());
                assert_eq!(parse_ip_str($raw), expected, "raw={:?}", $raw);
            }
        )+
    };
}

parse_ip_tests! {
    parse_ip_v4_plain => ("93.184.215.14", Some("93.184.215.14")),
    parse_ip_v4_trimmed => ("  127.0.0.1  ", Some("127.0.0.1")),
    parse_ip_v6_plain => ("2606:4700:4700::1111", Some("2606:4700:4700::1111")),
    parse_ip_v6_bracketed => ("[2606:4700:4700::1111]", Some("2606:4700:4700::1111")),
    parse_ip_v6_zone_id => ("fe80::1%eth0", Some("fe80::1")),
    parse_ip_v6_bracketed_zone => ("[fe80::1%lo0]", Some("fe80::1")),
    parse_ip_v6_loopback_bracketed => ("[::1]", Some("::1")),
    parse_ip_v6_mapped => ("::ffff:8.8.8.8", Some("::ffff:8.8.8.8")),
    parse_ip_invalid_empty => ("", None::<&str>),
    parse_ip_invalid_hostname => ("example.com", None::<&str>),
    parse_ip_invalid_port_suffix => ("127.0.0.1:8080", None::<&str>),
    parse_ip_invalid_overflow => ("256.0.0.1", None::<&str>),
    parse_ip_invalid_zone_only => ("%eth0", None::<&str>),
    parse_ip_invalid_whitespace => ("   ", None::<&str>),
}

// ---------------------------------------------------------------------------
// 3. SSRF: validate_public_http_url rejection & acceptance matrices
// ---------------------------------------------------------------------------

macro_rules! reject_public_url_tests {
    ($($name:ident => $url:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(
                    validate_public_http_url($url).is_err(),
                    "expected rejection for {}",
                    $url
                );
            }
        )+
    };
}

macro_rules! accept_public_url_tests {
    ($($name:ident => ($url:expr, $host:expr, $port:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let v = validate_public_http_url($url)
                    .unwrap_or_else(|e| panic!("expected acceptance for {}: {e}", $url));
                assert_eq!(v.host, $host);
                assert_eq!(v.port, $port);
            }
        )+
    };
}

reject_public_url_tests! {
    reject_url_empty => "",
    reject_url_spaces => "   ",
    reject_url_file => "file:///etc/passwd",
    reject_url_ftp => "ftp://example.com/file",
    reject_url_gopher => "gopher://127.0.0.1:6379/",
    reject_url_javascript => "javascript:alert(1)",
    reject_url_data => "data:text/html,hi",
    reject_url_ws => "ws://example.com/socket",
    reject_url_userinfo_user_pass => "http://user:pass@example.com/",
    reject_url_userinfo_spoof => "https://example.com@8.8.8.8/",
    reject_url_userinfo_empty => "https://@example.com/",
    reject_url_localhost => "http://localhost/",
    reject_url_localhost_dot => "http://localhost./",
    reject_url_sub_localhost => "http://api.localhost/v1",
    reject_url_local_tld => "http://printer.local/",
    reject_url_internal_tld => "http://svc.internal/health",
    reject_url_metadata_bare => "http://metadata/",
    reject_url_metadata_google => "http://metadata.google.internal/computeMetadata/v1/",
    reject_url_metadata_prefix => "http://metadata.example.com/",
    reject_url_metadata_mid => "http://v1.metadata.example.com/",
    reject_url_obf_hex_int => "http://0x7f000001/",
    reject_url_obf_hex_octets => "http://0x7f.0.0.1/",
    reject_url_obf_octal => "http://0177.0.0.1/",
    reject_url_obf_dec_int => "http://2130706433/",
    reject_url_obf_short => "http://127.1/",
    reject_url_loopback_v4 => "http://127.0.0.1:8080/",
    reject_url_azure_ip => "http://168.63.129.16/",
    reject_url_imds_ip => "http://169.254.169.254/latest/meta-data/",
    reject_url_loopback_v6 => "http://[::1]/",
    reject_url_mapped_v6_loopback => "http://[::ffff:127.0.0.1]/",
    reject_url_nat64_loopback => "http://[64:ff9b::7f00:1]/",
}

accept_public_url_tests! {
    accept_url_https_default => ("https://example.com/path", "example.com", 443),
    accept_url_http_default => ("http://example.com/", "example.com", 80),
    accept_url_uppercase_scheme => ("HTTPS://Example.COM/a", "example.com", 443),
    accept_url_public_v4_port => ("http://93.184.215.14:8080/feed", "93.184.215.14", 8080),
    accept_url_public_v6 => ("https://[2606:4700:4700::1111]/", "2606:4700:4700::1111", 443),
    accept_url_public_v4_trailing_dot => ("https://example.com./ok", "example.com", 443),
}

// ---------------------------------------------------------------------------
// 4. SSRF: validate_url_with custom predicate matrix
// ---------------------------------------------------------------------------

#[test]
fn validate_url_with_allow_all_permits_loopback_and_localhost() {
    let allow_all = |_ip: IpAddr| true;
    for url in [
        "http://127.0.0.1:8080/api",
        "http://localhost:3000/",
        "http://[::1]:9000/",
        "http://10.0.0.5/",
    ] {
        assert!(validate_url_with(url, &allow_all).is_ok(), "url={url}");
    }
}

#[test]
fn validate_url_with_allow_all_still_rejects_bad_scheme_and_userinfo() {
    let allow_all = |_ip: IpAddr| true;
    assert!(validate_url_with("ftp://127.0.0.1/", &allow_all).is_err());
    assert!(validate_url_with("file:///etc/passwd", &allow_all).is_err());
    assert!(validate_url_with("http://user:pw@127.0.0.1/", &allow_all).is_err());
    assert!(validate_url_with("https://", &allow_all).is_err());
}

#[test]
fn validate_url_with_deny_all_rejects_public_ips_and_localhost() {
    let deny_all = |_ip: IpAddr| false;
    assert!(matches!(
        validate_url_with("https://93.184.215.14/", &deny_all),
        Err(BeastError::NonPublicAddress(_))
    ));
    assert!(matches!(
        validate_url_with("https://[2606:4700:4700::1111]/", &deny_all),
        Err(BeastError::NonPublicAddress(_))
    ));
    assert!(matches!(
        validate_url_with("http://localhost/", &deny_all),
        Err(BeastError::NonPublicAddress(_))
    ));
}

#[test]
fn validate_url_with_domain_allowed_when_ip_predicate_denies() {
    let deny_all = |_ip: IpAddr| false;
    let v = validate_url_with("https://example.com/ok", &deny_all).unwrap();
    assert_eq!(v.literal_ip, None);
    assert_eq!(v.host, "example.com");
}

// ---------------------------------------------------------------------------
// 5. SSRF: resolve_and_validate_redirect matrix
// ---------------------------------------------------------------------------

macro_rules! redirect_ok_tests {
    ($($name:ident => ($base:expr, $loc:expr, $expected:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                let v = resolve_and_validate_redirect($base, $loc).unwrap();
                assert_eq!(v.as_str(), $expected);
            }
        )+
    };
}

macro_rules! redirect_err_tests {
    ($($name:ident => ($base:expr, $loc:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(
                    resolve_and_validate_redirect($base, $loc).is_err(),
                    "expected redirect error: base={} loc={}",
                    $base,
                    $loc
                );
            }
        )+
    };
}

redirect_ok_tests! {
    redir_relative_sibling => ("https://example.com/a/b", "c", "https://example.com/a/c"),
    redir_relative_parent => ("https://example.com/a/b", "../d", "https://example.com/d"),
    redir_root_relative => ("https://example.com/a/b", "/next", "https://example.com/next"),
    redir_protocol_relative => ("https://example.com/a", "//cdn.example.com/x", "https://cdn.example.com/x"),
    redir_query_only => ("https://example.com/search", "?q=rust", "https://example.com/search?q=rust"),
    redir_abs_public => ("https://example.com/a", "https://93.184.215.14/ok", "https://93.184.215.14/ok"),
}

redirect_err_tests! {
    redir_to_loopback => ("https://example.com/a", "http://127.0.0.1/secret"),
    redir_to_imds => ("https://example.com/a", "http://169.254.169.254/latest/meta-data/"),
    redir_to_internal => ("https://example.com/a", "http://metadata.google.internal/"),
    redir_to_file => ("https://example.com/a", "file:///etc/passwd"),
    redir_to_userinfo => ("https://example.com/a", "https://user:pass@example.com/"),
    redir_to_obfuscated => ("https://example.com/a", "http://0x7f000001/"),
    redir_bad_base => ("not a url", "/next"),
}

// ---------------------------------------------------------------------------
// 6. SSRF: strip_query_params & redact_url matrices
// ---------------------------------------------------------------------------

macro_rules! strip_params_tests {
    ($($name:ident => ($url:expr, $params:expr, $expected:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(strip_query_params($url, $params).as_deref(), $expected);
            }
        )+
    };
}

strip_params_tests! {
    strip_empty_params_preserves => ("https://example.com/p?a=1&b=2", &[], Some("https://example.com/p?a=1&b=2")),
    strip_empty_params_no_query => ("https://example.com/p", &[], Some("https://example.com/p")),
    strip_empty_params_malformed => ("not a url", &[], None),
    strip_malformed_with_params => ("://bad", &["token"], None),
    strip_no_query_with_params => ("https://example.com/p", &["token"], Some("https://example.com/p")),
    strip_case_insensitive => ("https://example.com/p?q=hi&API_KEY=sec&ok=1", &["api_key"], Some("https://example.com/p?q=hi&ok=1")),
    strip_removes_all_query => ("https://example.com/p?token=abc", &["token"], Some("https://example.com/p")),
    strip_ignores_empty_param_name => ("https://example.com/p?a=1&b=2", &["", "b"], Some("https://example.com/p?a=1")),
    strip_multiple_occurrences => ("https://example.com/p?k=1&keep=yes&K=2", &["k"], Some("https://example.com/p?keep=yes")),
}

macro_rules! redact_url_tests {
    ($($name:ident => ($raw:expr, $expected:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(redact_url($raw), $expected);
            }
        )+
    };
}

redact_url_tests! {
    redact_userinfo_query_frag => ("http://alice:s3cr3t@example.com:8080/p?tok=xyz#top", "http://***@example.com:8080/p?<redacted>"),
    redact_empty_userinfo => ("http://@example.com/p", "http://@example.com/p"),
    redact_query_only => ("https://example.com/p?api_key=123", "https://example.com/p?<redacted>"),
    redact_fragment_only => ("https://example.com/p#secret", "https://example.com/p"),
    redact_clean => ("https://example.com/clean", "https://example.com/clean"),
    redact_malformed_userinfo => ("http://user:pw@bad host:8080/p?k=v", "http://***@bad host:8080/p"),
    redact_malformed_no_scheme => ("not/a/url?secret=1#frag", "not/a/url"),
}

// ---------------------------------------------------------------------------
// 7. url_norm matrix
// ---------------------------------------------------------------------------

macro_rules! canonicalize_tests {
    ($($name:ident => ($raw:expr, $keep_frag:expr, $expected:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(canonicalize_url($raw, $keep_frag).as_deref(), $expected);
            }
        )+
    };
}

canonicalize_tests! {
    canon_default_https_port => ("HTTPS://Example.COM:443/path?b=2&a=1#frag", false, Some("https://example.com/path?a=1&b=2")),
    canon_default_http_port => ("HTTP://Example.COM:80/x?z=9&a=0", false, Some("http://example.com/x?a=0&z=9")),
    canon_keep_fragment => ("https://example.com/doc?b=2&a=1#sec", true, Some("https://example.com/doc?a=1&b=2#sec")),
    canon_non_default_port => ("https://example.com:8443/api", false, Some("https://example.com:8443/api")),
    canon_reject_file => ("file:///etc/passwd", false, None),
    canon_reject_javascript => ("javascript:void(0)", false, None),
    canon_reject_dot_host => ("https://./path", false, None),
    canon_reject_malformed => ("not a url", false, None),
}

macro_rules! host_key_tests {
    ($($name:ident => ($raw:expr, $expected:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(host_key($raw).as_deref(), $expected);
            }
        )+
    };
}

host_key_tests! {
    hkey_lowercase => ("HTTPS://Example.COM/p", Some("example.com")),
    hkey_trailing_dot => ("https://example.com./p", Some("example.com")),
    hkey_ipv6_brackets => ("https://[2606:4700:4700::1111]/", Some("2606:4700:4700::1111")),
    hkey_dot_only => ("https://./", None),
    hkey_invalid => ("no-scheme", None),
}

#[test]
fn same_host_matrix() {
    assert!(same_host("https://EXAMPLE.com./a", "http://example.com/b"));
    assert!(same_host(
        "https://[2606:4700:4700::1111]/a",
        "http://[2606:4700:4700::1111]:8080/b"
    ));
    assert!(!same_host("https://a.example/", "https://b.example/"));
    assert!(!same_host("not a url", "https://example.com/"));
    assert!(!same_host("https://example.com/", "not a url"));
    assert!(!same_host("https://./", "https://./"));
}

macro_rules! strip_tracking_tests {
    ($($name:ident => ($raw:expr, $expected:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(normalize_url_strip_tracking($raw).as_deref(), $expected);
            }
        )+
    };
}

strip_tracking_tests! {
    norm_strips_utm_and_slash => ("https://Example.com/post/?utm_source=x&id=7#top", Some("https://example.com/post?id=7")),
    norm_strips_fbclid_gclid => ("https://example.com/a?fbclid=1&gclid=2&keep=3", Some("https://example.com/a?keep=3")),
    norm_strips_all_tracking => ("https://example.com/blog/?utm_medium=rss&msclkid=9", Some("https://example.com/blog")),
    norm_preserves_root_slash => ("https://example.com/?utm_campaign=x", Some("https://example.com/")),
    norm_rejects_ftp => ("ftp://example.com/file", None),
}

// ---------------------------------------------------------------------------
// 8. fs_atomic::is_transient_windows_lock matrix
// ---------------------------------------------------------------------------

macro_rules! win_lock_tests {
    ($($name:ident => ($err:expr, $expected:expr)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(is_transient_windows_lock(&$err), $expected);
            }
        )+
    };
}

win_lock_tests! {
    win_lock_code_5_access_denied => (std::io::Error::from_raw_os_error(5), true),
    win_lock_code_32_sharing => (std::io::Error::from_raw_os_error(32), true),
    win_lock_code_33_lock => (std::io::Error::from_raw_os_error(33), true),
    win_lock_kind_permission_denied => (std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"), true),
    // On Unix/macOS, raw OS error 1 is EPERM (ErrorKind::PermissionDenied).
    // On Windows, raw OS error 1 is ERROR_INVALID_FUNCTION.
    win_lock_code_1_invalid_fn => (std::io::Error::from_raw_os_error(1), cfg!(unix)),
    win_lock_code_2_not_found => (std::io::Error::from_raw_os_error(2), false),
    win_lock_code_3_path_not_found => (std::io::Error::from_raw_os_error(3), false),
    win_lock_code_183_already_exists => (std::io::Error::from_raw_os_error(183), false),
    win_lock_kind_not_found => (std::io::Error::new(std::io::ErrorKind::NotFound, "missing"), false),
    win_lock_kind_invalid_input => (std::io::Error::new(std::io::ErrorKind::InvalidInput, "bad"), false),
}

// ---------------------------------------------------------------------------
// 9. PinnedResolver matrix
// ---------------------------------------------------------------------------

#[test]
fn pinned_resolver_validate_url_uses_policy() {
    let pub_res = PinnedResolver::new();
    assert!(pub_res.validate_url("https://example.com/").is_ok());
    assert!(pub_res.validate_url("http://127.0.0.1/").is_err());

    let custom = PinnedResolver::with_policy(Arc::new(EmptyDns), Arc::new(|_| true));
    assert!(custom.validate_url("http://127.0.0.1:8080/").is_ok());
    assert!(custom.validate_url("file:///etc/passwd").is_err());
}

#[tokio::test]
async fn pinned_resolver_pins_distinct_host_port_keys() {
    let ip = IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34));
    let resolver =
        PinnedResolver::with_policy(Arc::new(StaticDns(vec![ip])), Arc::new(is_public_ip));
    resolver
        .validate_and_pin("https://multi.example:443/a")
        .await
        .unwrap();
    resolver
        .validate_and_pin("http://multi.example:8080/b")
        .await
        .unwrap();

    assert_eq!(
        resolver.pinned_addrs_for("MULTI.EXAMPLE.", 443),
        Some(vec![SocketAddr::new(ip, 443)])
    );
    assert_eq!(
        resolver.pinned_addrs_for("multi.example", 8080),
        Some(vec![SocketAddr::new(ip, 8080)])
    );
    assert_eq!(resolver.pinned_addrs_for("multi.example", 80), None);
}

#[tokio::test]
async fn pinned_resolver_prefers_ipv4_and_dedups() {
    let v6 = IpAddr::V6("2606:4700:4700::1111".parse().unwrap());
    let v4 = IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1));
    let resolver = PinnedResolver::with_policy(
        Arc::new(StaticDns(vec![v6, v4, v6, v4])),
        Arc::new(is_public_ip),
    );
    let (_, addrs) = resolver
        .validate_and_pin("https://cf.example/")
        .await
        .unwrap();
    assert_eq!(addrs.len(), 2);
    assert!(addrs[0].is_ipv4());
    assert!(addrs[1].is_ipv6());
}

#[tokio::test]
async fn pinned_resolver_rejects_empty_and_private_dns() {
    let empty = PinnedResolver::with_policy(Arc::new(EmptyDns), Arc::new(is_public_ip));
    assert!(matches!(
        empty.validate_and_pin("https://ghost.example/").await,
        Err(BeastError::DnsResolutionFailed { .. })
    ));

    let rebind = PinnedResolver::with_policy(
        Arc::new(StaticDns(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)])),
        Arc::new(is_public_ip),
    );
    assert!(matches!(
        rebind.validate_and_pin("https://rebind.example/").await,
        Err(BeastError::NonPublicAddress(_))
    ));
    assert_eq!(rebind.pinned_addrs("rebind.example"), None);
}

#[tokio::test]
async fn pinned_resolver_literal_ip_does_not_hit_dns() {
    let resolver = PinnedResolver::with_policy(Arc::new(EmptyDns), Arc::new(is_public_ip));
    let (v, addrs) = resolver
        .validate_and_pin("https://93.184.215.14:8443/")
        .await
        .unwrap();
    assert_eq!(v.port, 8443);
    assert_eq!(
        addrs,
        vec![SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(93, 184, 215, 14)),
            8443
        )]
    );
}

#[tokio::test]
async fn pinned_resolver_proxy_is_isolated_from_target_pins() {
    let ip = IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34));
    let resolver =
        PinnedResolver::with_policy(Arc::new(StaticDns(vec![ip])), Arc::new(is_public_ip));
    resolver
        .register_proxy_url("http://proxy.example:3128")
        .await
        .unwrap();
    assert_eq!(
        resolver.proxy_addrs_for("proxy.example", 3128),
        Some(vec![SocketAddr::new(ip, 3128)])
    );
    assert_eq!(resolver.pinned_addrs("proxy.example"), None);
    assert_eq!(resolver.pinned_addrs_for("proxy.example", 3128), None);
}

// ---------------------------------------------------------------------------
// 10. Property-based tests (proptest!)
// ---------------------------------------------------------------------------

fn arb_public_host() -> impl Strategy<Value = String> {
    "[a-z]{3,10}\\.[a-z]{2,4}"
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_mapped_ipv6_matches_ipv4_publicity(a in any::<u8>(), b in any::<u8>(), c in any::<u8>(), d in any::<u8>()) {
        let v4 = Ipv4Addr::new(a, b, c, d);
        let v6 = v4.to_ipv6_mapped();
        prop_assert_eq!(is_public_ip(IpAddr::V6(v6)), is_public_ip(IpAddr::V4(v4)));
    }

    #[test]
    fn prop_nat64_matches_ipv4_publicity(a in any::<u8>(), b in any::<u8>(), c in any::<u8>(), d in any::<u8>()) {
        let v4 = Ipv4Addr::new(a, b, c, d);
        let hi = u16::from_be_bytes([a, b]);
        let lo = u16::from_be_bytes([c, d]);
        let v6 = Ipv6Addr::new(0x0064, 0xff9b, 0, 0, 0, 0, hi, lo);
        prop_assert_eq!(is_public_ip(IpAddr::V6(v6)), is_public_ip(IpAddr::V4(v4)));
    }

    #[test]
    fn prop_rfc1918_and_loopback_never_public(b in any::<u8>(), c in any::<u8>(), d in any::<u8>()) {
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(10, b, c, d))));
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(127, b, c, d))));
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(169, 254, c, d))));
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(192, 168, c, d))));
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(172, 16 + (b % 16), c, d))));
        prop_assert!(!is_public_ip(IpAddr::V4(Ipv4Addr::new(100, 64 + (b % 64), c, d))));
    }

    #[test]
    fn prop_parse_ip_str_roundtrips_ipv4(a in any::<u8>(), b in any::<u8>(), c in any::<u8>(), d in any::<u8>()) {
        let v4 = Ipv4Addr::new(a, b, c, d);
        let s = v4.to_string();
        prop_assert_eq!(parse_ip_str(&s), Some(IpAddr::V4(v4)));
    }

    #[test]
    fn prop_parse_ip_str_roundtrips_ipv6_with_brackets_and_zone(segs in any::<[u16; 8]>()) {
        let v6 = Ipv6Addr::from(segs);
        let plain = v6.to_string();
        let wrapped = format!("[{plain}%eth0]");
        prop_assert_eq!(parse_ip_str(&plain), Some(IpAddr::V6(v6)));
        prop_assert_eq!(parse_ip_str(&wrapped), Some(IpAddr::V6(v6)));
    }

    #[test]
    fn prop_canonicalize_url_is_idempotent(
        host in arb_public_host(),
        path in "[a-z0-9]{1,8}",
        k1 in "[a-z]{1,4}",
        k2 in "[a-z]{1,4}",
        keep_frag in any::<bool>(),
    ) {
        let url = format!("HTTPS://{host}:443/{path}?{k2}=2&{k1}=1#sec");
        let once = canonicalize_url(&url, keep_frag).unwrap();
        let twice = canonicalize_url(&once, keep_frag).unwrap();
        prop_assert_eq!(once, twice);
    }

    #[test]
    fn prop_normalize_strip_tracking_is_idempotent(
        host in arb_public_host(),
        path in "[a-z0-9]{1,8}",
        utm_key in "[a-z]{1,6}",
        utm_val in "[a-z0-9]{1,6}",
    ) {
        let url = format!("https://{host}/{path}/?utm_{utm_key}={utm_val}&id=1#frag");
        let once = normalize_url_strip_tracking(&url).unwrap();
        let twice = normalize_url_strip_tracking(&once).unwrap();
        prop_assert_eq!(&once, &twice);
        prop_assert!(!once.contains("utm_"));
        prop_assert!(!once.contains("#frag"));
    }

    #[test]
    fn prop_same_host_reflexive_and_symmetric(
        h1 in arb_public_host(),
        h2 in arb_public_host(),
    ) {
        let u1 = format!("https://{h1}/a");
        let u2 = format!("http://{h2}/b");
        prop_assert!(same_host(&u1, &u1));
        prop_assert_eq!(same_host(&u1, &u2), same_host(&u2, &u1));
    }

    #[test]
    fn prop_host_key_normalized(host in "[A-Za-z]{3,10}\\.[A-Za-z]{2,4}") {
        let url = format!("https://{host}./x");
        let key = host_key(&url).unwrap();
        prop_assert_eq!(key.as_str(), key.to_ascii_lowercase());
        prop_assert!(!key.ends_with('.'));
        prop_assert!(!key.starts_with('['));
    }

    #[test]
    fn prop_strip_query_params_case_insensitive(
        host in arb_public_host(),
        secret in "[A-Za-z0-9]{4,10}",
    ) {
        let url = format!("https://{host}/api?KEEP=1&ToKeN={secret}");
        let stripped = strip_query_params(&url, &["token"]).unwrap();
        prop_assert!(!stripped.contains(&secret));
        prop_assert!(stripped.contains("KEEP=1"));
    }

    #[test]
    fn prop_redact_url_never_leaks_credentials_or_query(
        host in arb_public_host(),
        pw in "[a-zA-Z0-9]{6,12}",
        tok in "[a-zA-Z0-9]{6,12}",
    ) {
        let raw = format!("https://admin:{pw}@{host}/p?token={tok}#frag");
        let redacted = redact_url(&raw);
        prop_assert!(!redacted.contains(&pw));
        prop_assert!(!redacted.contains(&tok));
        prop_assert!(!redacted.contains("#frag"));
    }

    #[test]
    fn prop_validate_public_http_url_rejects_userinfo(
        host in arb_public_host(),
        user in "[a-z]{2,6}",
        pw in "[a-z]{2,6}",
    ) {
        let raw = format!("https://{user}:{pw}@{host}/");
        prop_assert!(validate_public_http_url(&raw).is_err());
    }
}

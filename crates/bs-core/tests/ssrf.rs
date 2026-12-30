#![forbid(unsafe_code)]
//! SSRF guard and IP-pinning integration tests against `testdata/ssrf_cases.json`.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Arc,
};

use async_trait::async_trait;
use bs_core::{
    BeastError, BeastFetcher, DnsLookup, FetchRequest, Fetcher, PinnedResolver,
    fallback::count_valid_links,
    ssrf::{is_public_ip, parse_ip_str, validate_url},
};
use serde::Deserialize;
use wreq::dns::{Name, Resolve};

#[derive(Deserialize)]
struct SsrfCases {
    rejected_non_public_urls: Vec<String>,
    accepted_public_ips: Vec<String>,
    rejected_non_http_urls: Vec<String>,
    link_count_fixture: LinkCountFixture,
}

#[derive(Deserialize)]
struct LinkCountFixture {
    html: String,
    expected_links: usize,
}

fn load_cases() -> SsrfCases {
    let raw = include_str!("../../../testdata/ssrf_cases.json");
    serde_json::from_str(raw).expect("valid ssrf_cases.json fixture")
}

struct MockDns {
    addrs: Vec<SocketAddr>,
}

#[async_trait]
impl DnsLookup for MockDns {
    async fn lookup(&self, _host: &str, port: u16) -> bs_core::Result<Vec<SocketAddr>> {
        Ok(self
            .addrs
            .iter()
            .map(|a| SocketAddr::new(a.ip(), port))
            .collect())
    }
}

#[tokio::test]
async fn rejects_all_non_public_urls_from_fixture() {
    let cases = load_cases();
    let fetcher = BeastFetcher::new().expect("fetcher builds");

    for url in &cases.rejected_non_public_urls {
        let err = fetcher
            .fetch(FetchRequest::get(url))
            .await
            .expect_err(&format!("expected SSRF rejection for {url}"));
        assert!(
            matches!(err, BeastError::NonPublicAddress(_)),
            "unexpected error for {url}: {err:?}"
        );
        assert!(
            err.to_string().contains("is not a public address"),
            "unexpected message for {url}: {err}"
        );
    }
}

#[test]
fn accepts_all_public_ips_from_fixture() {
    let cases = load_cases();
    for raw_ip in &cases.accepted_public_ips {
        let ip = parse_ip_str(raw_ip).expect("valid IP in fixture");
        assert!(is_public_ip(ip), "expected public IP: {raw_ip}");
    }
}

#[tokio::test]
async fn rejects_all_non_http_urls_from_fixture() {
    let cases = load_cases();
    let fetcher = BeastFetcher::new().expect("fetcher builds");

    for url in &cases.rejected_non_http_urls {
        let validate_err =
            validate_url(url).expect_err(&format!("validate_url should fail: {url}"));
        assert!(
            matches!(validate_err, BeastError::InvalidUrl(_)),
            "unexpected validate_url error for {url}: {validate_err:?}"
        );

        let fetch_err = fetcher
            .fetch(FetchRequest::get(url))
            .await
            .expect_err(&format!("fetch should fail: {url}"));
        assert!(
            matches!(fetch_err, BeastError::InvalidUrl(_)),
            "unexpected fetch error for {url}: {fetch_err:?}"
        );
        assert!(
            fetch_err.to_string().contains("not an http(s) URL"),
            "unexpected error text for {url}: {fetch_err}"
        );
    }
}

#[test]
fn link_count_fixture_matches_expected() {
    let cases = load_cases();
    assert_eq!(
        count_valid_links(cases.link_count_fixture.html.as_bytes()),
        cases.link_count_fixture.expected_links
    );
}

#[tokio::test]
async fn pinned_resolver_sorts_ipv4_first_and_rejects_mixed_non_public_dns() {
    let v6_public: IpAddr = "2606:4700:4700::1111".parse().unwrap();
    let v4_public: IpAddr = "93.184.215.14".parse().unwrap();

    let resolver = PinnedResolver::with_policy(
        Arc::new(MockDns {
            addrs: vec![
                SocketAddr::new(v6_public, 443),
                SocketAddr::new(v4_public, 443),
            ],
        }),
        Arc::new(is_public_ip),
    );

    let (_, pinned) = resolver
        .validate_and_pin("https://dualstack.example/page")
        .await
        .expect("dual-stack public host pins");
    assert_eq!(pinned[0].ip(), v4_public);
    assert_eq!(pinned[1].ip(), v6_public);

    let mut resolved = resolver
        .resolve(Name::from("dualstack.example"))
        .await
        .expect("pinned host resolves via wreq::dns::Resolve");
    assert_eq!(resolved.next().map(|a| a.ip()), Some(v4_public));

    // Unpinned host must NEVER fall back to system DNS.
    let unpinned = resolver.resolve(Name::from("unverified.example")).await;
    assert!(unpinned.is_err());

    // DNS response containing even one private IP must be rejected.
    let mixed = PinnedResolver::with_policy(
        Arc::new(MockDns {
            addrs: vec![
                SocketAddr::new(v4_public, 80),
                SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 80),
            ],
        }),
        Arc::new(is_public_ip),
    );
    let err = mixed
        .validate_and_pin("http://rebind.example/")
        .await
        .expect_err("mixed public+loopback DNS must fail");
    assert!(matches!(err, BeastError::NonPublicAddress(_)));

    // IPv6 loopback literal rejected.
    let v6_lo = IpAddr::V6(Ipv6Addr::LOCALHOST);
    assert!(!is_public_ip(v6_lo));
}

#[test]
fn rejects_azure_wireserver_rfc9637_orchidv2_and_mapped_ipv4() {
    for raw in [
        "168.63.129.16",
        "::ffff:168.63.129.16",
        "::ffff:a83f:8110",
        "::ffff:127.0.0.1",
        "::ffff:169.254.169.254",
        "::ffff:10.0.0.1",
        "64:ff9b::a83f:8110",
        "2002:a83f:8110::1",
        "3fff::",
        "3fff::1",
        "3fff:0fff:ffff:ffff:ffff:ffff:ffff:ffff",
        "2001:20::",
        "2001:20::1",
        "2001:2f:ffff::1",
    ] {
        let ip = parse_ip_str(raw).expect("valid ip");
        assert!(!is_public_ip(ip), "expected non-public IP: {raw}");
    }

    // Adjacent boundary addresses outside blocked prefixes remain public.
    for raw in [
        "168.63.129.15",
        "168.63.129.17",
        "3fff:1000::1",
        "2001:30::1",
    ] {
        let ip = parse_ip_str(raw).expect("valid ip");
        assert!(is_public_ip(ip), "expected public boundary IP: {raw}");
    }

    for url in [
        "http://168.63.129.16/machine/?comp=goalstate",
        "http://[::ffff:168.63.129.16]/machine/",
        "http://[::ffff:127.0.0.1]/admin",
        "http://[3fff::1]/docs",
        "http://[2001:20::1]/orchidv2",
    ] {
        let err = validate_url(url).expect_err(&format!("expected rejection for {url}"));
        assert!(
            matches!(err, BeastError::NonPublicAddress(_)),
            "unexpected error for {url}: {err:?}"
        );
    }
}

#[tokio::test]
async fn pinned_resolver_rejects_wireserver_mapped_and_rfc9637_dns() {
    for raw in [
        "::ffff:168.63.129.16",
        "168.63.129.16",
        "3fff::1",
        "2001:20::1",
    ] {
        let ip: IpAddr = raw.parse().unwrap();
        let resolver = PinnedResolver::with_policy(
            Arc::new(MockDns {
                addrs: vec![SocketAddr::new(ip, 80)],
            }),
            Arc::new(is_public_ip),
        );
        let err = resolver
            .validate_and_pin("http://rebinding.example/")
            .await
            .expect_err(&format!("expected DNS rejection for {raw}"));
        assert!(
            matches!(err, BeastError::NonPublicAddress(_)),
            "unexpected DNS error for {raw}: {err:?}"
        );
    }
}

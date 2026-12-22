#![forbid(unsafe_code)]
//! Live 30-query search accuracy and latency benchmark (`CP-4.2` gate).
//! Opt-in network run: `cargo test -p bs-search --features live-tests --test live_search_30 -- --nocapture`

use bs_search::url_norm::normalized_host;

struct QueryCase {
    query: &'static str,
    expected_domains: &'static [&'static str],
}

const CASES: &[QueryCase] = &[
    QueryCase {
        query: "rust programming language",
        expected_domains: &["rust-lang.org"],
    },
    QueryCase {
        query: "python programming language",
        expected_domains: &["python.org"],
    },
    QueryCase {
        query: "tokio rust async runtime",
        expected_domains: &["tokio.rs", "docs.rs", "crates.io"],
    },
    QueryCase {
        query: "serde rust json",
        expected_domains: &["serde.rs", "docs.rs", "crates.io"],
    },
    QueryCase {
        query: "mozilla developer network fetch api",
        expected_domains: &["developer.mozilla.org"],
    },
    QueryCase {
        query: "kubernetes official documentation",
        expected_domains: &["kubernetes.io"],
    },
    QueryCase {
        query: "postgresql documentation",
        expected_domains: &["postgresql.org"],
    },
    QueryCase {
        query: "sqlite documentation",
        expected_domains: &["sqlite.org"],
    },
    QueryCase {
        query: "git documentation",
        expected_domains: &["git-scm.com"],
    },
    QueryCase {
        query: "docker documentation",
        expected_domains: &["docs.docker.com", "docker.com"],
    },
    QueryCase {
        query: "linux kernel documentation",
        expected_domains: &["kernel.org", "docs.kernel.org"],
    },
    QueryCase {
        query: "rfc 9110 http semantics",
        expected_domains: &["rfc-editor.org", "datatracker.ietf.org", "httpwg.org"],
    },
    QueryCase {
        query: "openai api documentation",
        expected_domains: &["platform.openai.com", "openai.com", "developers.openai.com"],
    },
    QueryCase {
        query: "anthropic claude documentation",
        expected_domains: &[
            "docs.anthropic.com",
            "anthropic.com",
            "docs.claude.com",
            "platform.claude.com",
        ],
    },
    QueryCase {
        query: "typescript handbook",
        expected_domains: &["typescriptlang.org"],
    },
    QueryCase {
        query: "go programming language",
        expected_domains: &["go.dev"],
    },
    QueryCase {
        query: "llvm compiler infrastructure",
        expected_domains: &["llvm.org"],
    },
    QueryCase {
        query: "nginx documentation",
        expected_domains: &["nginx.org", "nginx.com"],
    },
    QueryCase {
        query: "redis documentation",
        expected_domains: &["redis.io"],
    },
    QueryCase {
        query: "prometheus monitoring",
        expected_domains: &["prometheus.io"],
    },
    QueryCase {
        query: "cloudflare workers docs",
        expected_domains: &["developers.cloudflare.com", "cloudflare.com"],
    },
    QueryCase {
        query: "github actions documentation",
        expected_domains: &["docs.github.com", "github.com"],
    },
    QueryCase {
        query: "openssl documentation",
        expected_domains: &["openssl.org", "docs.openssl.org", "openssl-library.org"],
    },
    QueryCase {
        query: "curl command line tool",
        expected_domains: &["curl.se"],
    },
    QueryCase {
        query: "w3c html specification",
        expected_domains: &["w3.org", "html.spec.whatwg.org"],
    },
    QueryCase {
        query: "alan turing",
        expected_domains: &["en.wikipedia.org", "britannica.com"],
    },
    QueryCase {
        query: "fastapi python framework",
        expected_domains: &["fastapi.tiangolo.com"],
    },
    QueryCase {
        query: "pytorch documentation",
        expected_domains: &["pytorch.org"],
    },
    QueryCase {
        query: "cmake documentation",
        expected_domains: &["cmake.org"],
    },
    QueryCase {
        query: "zig programming language",
        expected_domains: &["ziglang.org"],
    },
];

fn host_matches(url: &str, expected: &[&str]) -> bool {
    let Some(host) = normalized_host(url) else {
        return false;
    };
    expected.iter().any(|dom| {
        let dom_clean = dom.strip_prefix("www.").unwrap_or(dom);
        host == dom_clean || host.ends_with(&format!(".{dom_clean}"))
    })
}

#[test]
fn search_30_cases_and_matcher_are_valid() {
    assert_eq!(CASES.len(), 30);
    for case in CASES {
        assert!(!case.query.trim().is_empty());
        assert!(!case.expected_domains.is_empty());
    }
    assert!(host_matches(
        "https://www.rust-lang.org/learn",
        &["rust-lang.org"]
    ));
    assert!(host_matches(
        "https://doc.rust-lang.org/std/",
        &["rust-lang.org"]
    ));
    assert!(!host_matches(
        "https://evil-rust-lang.org/",
        &["rust-lang.org"]
    ));
}

#[cfg(feature = "live-tests")]
#[tokio::test]
async fn live_30_query_search_gate() {
    use bs_core::{BeastFetcher, SearchProvider};
    use bs_search::MetaSearchEngine;
    use std::{sync::Arc, time::Instant};
    let fetcher = Arc::new(BeastFetcher::new().expect("fetcher builds"));
    let engine = MetaSearchEngine::new(fetcher);

    // Warm up connection pool once before timing the 30-query suite.
    let _ = engine.search("rust lang", 8).await;

    let mut passed = 0usize;
    let mut latencies_ms: Vec<u128> = Vec::with_capacity(CASES.len());

    for (idx, case) in CASES.iter().enumerate() {
        let t0 = Instant::now();
        let res = engine.search(case.query, 8).await.expect("search succeeds");
        let elapsed_ms = t0.elapsed().as_millis();
        latencies_ms.push(elapsed_ms);

        let top5: Vec<&str> = res.hits.iter().take(5).map(|h| h.url.as_str()).collect();
        let matched = top5.iter().any(|u| host_matches(u, case.expected_domains));
        if matched {
            passed += 1;
        }
        println!(
            "[{:02}/30] {:4}ms | hit={} | hits={} | q={:?} | top1={:?}",
            idx + 1,
            elapsed_ms,
            if matched { "PASS" } else { "MISS" },
            res.hits.len(),
            case.query,
            top5.first().copied().unwrap_or("<none>")
        );
        if !matched {
            println!(
                "         expected={:?} top5={:?} failed={:?}",
                case.expected_domains, top5, res.unresponsive_engines
            );
        }
    }

    latencies_ms.sort_unstable();
    let median_ms = latencies_ms[latencies_ms.len() / 2];
    let p95_ms = latencies_ms[(latencies_ms.len() * 95) / 100];
    println!(
        "SUMMARY: {passed}/{} passed, median={:.3}s ({median_ms}ms), p95={:.3}s ({p95_ms}ms)",
        CASES.len(),
        median_ms as f64 / 1000.0,
        p95_ms as f64 / 1000.0
    );

    assert!(
        passed >= 29,
        "expected >= 29/30 authoritative hits in top 5, got {passed}/30"
    );
    assert!(
        median_ms <= 650,
        "expected median latency <= 650ms, got {median_ms}ms"
    );
}

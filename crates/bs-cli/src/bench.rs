#![forbid(unsafe_code)]
//! Live `bs bench` runner for the bot-detection suite and 30-query search suite.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use bs_core::error::{BeastError, Result};
use bs_core::traits::{FetchRequest, Fetcher, SearchProvider};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

pub use crate::smoke::run_smoke;
use crate::wire::build_services;

/// Options controlling `bs bench`.
#[derive(Debug, Clone)]
pub struct BenchOptions {
    /// Run the bot-detection fetch suite.
    pub bots: bool,
    /// Run the 30-query search accuracy/latency suite.
    pub search: bool,
    /// Path to `bots_sites.json` (defaults to `fixtures/bots_sites.json`).
    pub bots_file: Option<PathBuf>,
    /// Optional cap on items executed per suite.
    pub limit: Option<usize>,
    /// Maximum concurrent tasks.
    pub concurrency: usize,
    /// Output JSON summary.
    pub json: bool,
}

#[derive(Debug, Deserialize)]
struct BotSiteEntry {
    system: String,
    url: String,
    expected_phrase: String,
}

/// Summary metrics emitted by `bs bench`.
#[derive(Debug, Clone, Serialize)]
pub struct BenchReport {
    /// Optional bots benchmark metrics.
    pub bots: Option<SuiteSummary>,
    /// Optional search benchmark metrics.
    pub search: Option<SuiteSummary>,
    /// Observed OS Peak Working Set / RSS in bytes when available.
    pub peak_rss_bytes: Option<u64>,
}

/// Per-suite pass/fail and latency distribution.
#[derive(Debug, Clone, Serialize)]
pub struct SuiteSummary {
    /// Total cases executed.
    pub total: usize,
    /// Cases meeting expectation.
    pub passed: usize,
    /// Pass rate percentage.
    pub pass_rate_pct: f64,
    /// Median latency in seconds.
    pub median_secs: f64,
    /// 95th percentile latency in seconds.
    pub p95_secs: f64,
    /// Failed item identifiers / reasons.
    pub failures: Vec<String>,
}

const DEFAULT_BOTS_JSON: &str = include_str!("../fixtures/bots_sites.json");

const SEARCH_QUERIES: [(&str, &str); 30] = [
    ("rust programming language", "rust-lang.org"),
    ("python documentation", "python.org"),
    ("tokio async rust", "tokio.rs"),
    ("mozilla developer network fetch", "developer.mozilla.org"),
    ("wikipedia alan turing", "wikipedia.org"),
    ("rfc 9110 http semantics", "rfc-editor.org"),
    ("git version control documentation", "git-scm.com"),
    ("sqlite documentation", "sqlite.org"),
    ("postgresql documentation", "postgresql.org"),
    ("docker engine documentation", "docs.docker.com"),
    ("kubernetes concepts", "kubernetes.io"),
    ("linux kernel archives", "kernel.org"),
    ("llvm compiler infrastructure", "llvm.org"),
    ("openssl documentation", "openssl.org"),
    ("nginx documentation", "nginx.org"),
    ("nodejs documentation", "nodejs.org"),
    ("typescript handbook", "typescriptlang.org"),
    ("go programming language", "go.dev"),
    ("crates io rust packages", "crates.io"),
    ("github rest api", "docs.github.com"),
    ("cloudflare workers docs", "developers.cloudflare.com"),
    ("webassembly specification", "webassembly.org"),
    ("w3c html specification", "w3.org"),
    ("unicode standard", "unicode.org"),
    ("ietf json rfc 8259", "ietf.org"),
    ("arch linux wiki", "archlinux.org"),
    ("debian linux", "debian.org"),
    ("apache http server", "apache.org"),
    ("gnu compiler collection", "gnu.org"),
    ("mit license opensource", "opensource.org"),
];

/// Runs the requested benchmark suites and prints a human-readable or JSON report.
pub async fn run_bench(opts: BenchOptions) -> Result<()> {
    let svc = build_services(true)?;

    let bots_summary = if opts.bots {
        let raw = match &opts.bots_file {
            Some(path) => tokio::fs::read_to_string(path).await?,
            None => DEFAULT_BOTS_JSON.to_string(),
        };
        let mut sites: Vec<BotSiteEntry> = serde_json::from_str(&raw)
            .map_err(|e| BeastError::Config(format!("invalid bots JSON: {e}")))?;
        if let Some(cap) = opts.limit {
            sites.truncate(cap);
        }
        Some(run_bots_suite(svc.fetcher, sites, opts.concurrency).await)
    } else {
        None
    };

    let search_summary = if opts.search {
        let mut queries: Vec<(&str, &str)> = SEARCH_QUERIES.to_vec();
        if let Some(cap) = opts.limit {
            queries.truncate(cap);
        }
        Some(run_search_suite(svc.search, queries, opts.concurrency).await)
    } else {
        None
    };

    let report = BenchReport {
        bots: bots_summary,
        search: search_summary,
        peak_rss_bytes: query_peak_rss_bytes(),
    };

    if opts.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else {
        if let Some(b) = &report.bots {
            println!(
                "Bots: {}/{} ({:.2}%), median {:.4}s, p95 {:.4}s",
                b.passed, b.total, b.pass_rate_pct, b.median_secs, b.p95_secs
            );
        }
        if let Some(s) = &report.search {
            println!(
                "Search: {}/{} ({:.2}%), median {:.4}s, p95 {:.4}s",
                s.passed, s.total, s.pass_rate_pct, s.median_secs, s.p95_secs
            );
        }
        if let Some(rss) = report.peak_rss_bytes {
            println!(
                "Peak RSS: {:.2} MiB ({rss} bytes)",
                rss as f64 / 1_048_576.0
            );
        }
    }
    Ok(())
}

async fn run_bots_suite(
    fetcher: Arc<dyn Fetcher>,
    sites: Vec<BotSiteEntry>,
    concurrency: usize,
) -> SuiteSummary {
    let total = sites.len();
    let sem = Arc::new(Semaphore::new(concurrency.max(1)));
    let mut set = JoinSet::new();

    for site in sites {
        let f = Arc::clone(&fetcher);
        let permit = Arc::clone(&sem);
        set.spawn(async move {
            let _guard = permit.acquire_owned().await.expect("sem open");
            let started = Instant::now();
            let res = f.fetch(FetchRequest::get(&site.url)).await;
            let elapsed = started.elapsed().as_secs_f64();
            let needle = site.expected_phrase.to_ascii_lowercase();
            let ok = match &res {
                Ok(resp) => {
                    let hay = resp.text.as_deref().unwrap_or("");
                    hay.to_ascii_lowercase().contains(&needle)
                }
                Err(_) => false,
            };
            let err_label = (!ok).then(|| match res {
                Ok(_) => format!(
                    "[{}] {} (missing '{}')",
                    site.system, site.url, site.expected_phrase
                ),
                Err(e) => format!("[{}] {}: {e}", site.system, site.url),
            });
            (ok, elapsed, err_label)
        });
    }

    collect_suite(total, set).await
}

async fn run_search_suite(
    engine: Arc<dyn SearchProvider>,
    queries: Vec<(&'static str, &'static str)>,
    concurrency: usize,
) -> SuiteSummary {
    let total = queries.len();
    // Serialize search-engine queries so all queries share the same rate-limit budget
    // without tripping concurrent per-engine CAPTCHA/429 cooldowns.
    let sem = Arc::new(Semaphore::new(concurrency.clamp(1, 1)));
    let mut set = JoinSet::new();

    for (query, expected_domain) in queries {
        let s = Arc::clone(&engine);
        let permit = Arc::clone(&sem);
        set.spawn(async move {
            let _guard = permit.acquire_owned().await.expect("sem open");
            let started = Instant::now();
            let res = s.search(query, 5).await;
            let elapsed = started.elapsed().as_secs_f64();
            let ok = match &res {
                Ok(sr) => sr
                    .hits
                    .iter()
                    .take(5)
                    .any(|h| h.url.to_ascii_lowercase().contains(expected_domain)),
                Err(_) => false,
            };
            let err_label = (!ok).then(|| format!("{query} (expected {expected_domain})"));
            (ok, elapsed, err_label)
        });
    }

    collect_suite(total, set).await
}

async fn collect_suite(
    total: usize,
    mut set: JoinSet<(bool, f64, Option<String>)>,
) -> SuiteSummary {
    let mut passed = 0usize;
    let mut latencies = Vec::with_capacity(total);
    let mut failures = Vec::new();
    while let Some(joined) = set.join_next().await {
        if let Ok((ok, secs, err)) = joined {
            if ok {
                passed += 1;
            }
            if let Some(msg) = err {
                failures.push(msg);
            }
            latencies.push(secs);
        }
    }
    let (median_secs, p95_secs) = percentile_stats(&mut latencies);
    let pass_rate_pct = if total == 0 {
        0.0
    } else {
        (passed as f64 / total as f64) * 100.0
    };
    SuiteSummary {
        total,
        passed,
        pass_rate_pct,
        median_secs,
        p95_secs,
        failures,
    }
}

/// Computes `(median, p95)` from a slice of sample durations in seconds.
#[must_use]
pub fn percentile_stats(samples: &mut [f64]) -> (f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    samples.sort_by(f64::total_cmp);
    let mid = samples.len() / 2;
    let median = if samples.len().is_multiple_of(2) {
        (samples[mid - 1] + samples[mid]) * 0.5
    } else {
        samples[mid]
    };
    let p95_idx = ((samples.len() as f64) * 0.95).ceil() as usize;
    let p95 = samples[p95_idx.saturating_sub(1).min(samples.len() - 1)];
    (median, p95)
}

#[cfg(windows)]
fn query_peak_rss_bytes() -> Option<u64> {
    let pid = std::process::id();
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!("(Get-Process -Id {pid}).PeakWorkingSet64"),
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<u64>()
        .ok()
}

#[cfg(target_os = "linux")]
fn query_peak_rss_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kb = rest.split_whitespace().next()?.parse::<u64>().ok()?;
            return Some(kb * 1024);
        }
    }
    None
}

#[cfg(not(any(windows, target_os = "linux")))]
fn query_peak_rss_bytes() -> Option<u64> {
    None
}

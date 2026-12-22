#![forbid(unsafe_code)]
//! Live `bs bench` runner for the bot-detection suite and 30-query search suite.

use std::collections::BTreeSet;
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
    /// Minimum distinct engines observed across search queries (when applicable).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_engines: Option<usize>,
    /// Detailed per-miss diagnostics for search queries.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<SearchMissDiagnostic>,
}

/// Diagnostic breakdown emitted when a search benchmark query misses.
#[derive(Debug, Clone, Serialize)]
pub struct SearchMissDiagnostic {
    /// Executed query text.
    pub query: String,
    /// Accepted authoritative domains.
    pub expected_domains: Vec<String>,
    /// Distinct engines present in returned hits.
    pub engines_seen: Vec<String>,
    /// Number of returned hits.
    pub hit_count: usize,
    /// Top hit URLs returned (up to 5).
    pub top_urls: Vec<String>,
    /// Engines that reported errors/timeouts.
    pub unresponsive_engines: Vec<(String, String)>,
}

const DEFAULT_BOTS_JSON: &str = include_str!("../fixtures/bots_sites.json");

struct SearchBenchCase {
    query: &'static str,
    expected_domains: &'static [&'static str],
}

const SEARCH_QUERIES: [SearchBenchCase; 30] = [
    SearchBenchCase {
        query: "rust programming language",
        expected_domains: &["rust-lang.org"],
    },
    SearchBenchCase {
        query: "python documentation",
        expected_domains: &["python.org"],
    },
    SearchBenchCase {
        query: "tokio async rust",
        expected_domains: &["tokio.rs"],
    },
    SearchBenchCase {
        query: "mozilla developer network fetch",
        expected_domains: &["developer.mozilla.org"],
    },
    SearchBenchCase {
        query: "wikipedia alan turing",
        expected_domains: &["wikipedia.org"],
    },
    SearchBenchCase {
        query: "rfc 9110 http semantics",
        expected_domains: &["rfc-editor.org"],
    },
    SearchBenchCase {
        query: "git version control documentation",
        expected_domains: &["git-scm.com"],
    },
    SearchBenchCase {
        query: "sqlite documentation",
        expected_domains: &["sqlite.org"],
    },
    SearchBenchCase {
        query: "postgresql documentation",
        expected_domains: &["postgresql.org"],
    },
    SearchBenchCase {
        query: "docker engine documentation",
        expected_domains: &["docs.docker.com"],
    },
    SearchBenchCase {
        query: "kubernetes concepts",
        expected_domains: &["kubernetes.io"],
    },
    SearchBenchCase {
        query: "linux kernel archives",
        expected_domains: &["kernel.org"],
    },
    SearchBenchCase {
        query: "llvm compiler infrastructure",
        expected_domains: &["llvm.org"],
    },
    SearchBenchCase {
        query: "openssl documentation",
        expected_domains: &["openssl.org"],
    },
    SearchBenchCase {
        query: "nginx documentation",
        expected_domains: &["nginx.org"],
    },
    SearchBenchCase {
        query: "nodejs documentation",
        expected_domains: &["nodejs.org"],
    },
    SearchBenchCase {
        query: "typescript handbook",
        expected_domains: &["typescriptlang.org"],
    },
    SearchBenchCase {
        query: "go programming language",
        expected_domains: &["go.dev"],
    },
    SearchBenchCase {
        query: "crates io rust packages",
        expected_domains: &["crates.io"],
    },
    SearchBenchCase {
        query: "github rest api",
        expected_domains: &["docs.github.com"],
    },
    SearchBenchCase {
        query: "cloudflare workers docs",
        expected_domains: &["developers.cloudflare.com"],
    },
    SearchBenchCase {
        query: "webassembly specification",
        expected_domains: &["webassembly.org"],
    },
    SearchBenchCase {
        query: "w3c html specification",
        expected_domains: &["w3.org"],
    },
    SearchBenchCase {
        query: "unicode standard",
        expected_domains: &["unicode.org"],
    },
    SearchBenchCase {
        query: "ietf json rfc 8259",
        expected_domains: &["ietf.org", "rfc-editor.org"],
    },
    SearchBenchCase {
        query: "arch linux wiki",
        expected_domains: &["archlinux.org"],
    },
    SearchBenchCase {
        query: "debian linux",
        expected_domains: &["debian.org"],
    },
    SearchBenchCase {
        query: "apache http server",
        expected_domains: &["apache.org"],
    },
    SearchBenchCase {
        query: "gnu compiler collection",
        expected_domains: &["gnu.org"],
    },
    SearchBenchCase {
        query: "mit license opensource",
        expected_domains: &["opensource.org"],
    },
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
        let mut queries: Vec<&'static SearchBenchCase> = SEARCH_QUERIES.iter().collect();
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
            let min_eng = s
                .min_engines
                .map_or_else(String::new, |n| format!(", min_engines {n}"));
            println!(
                "Search: {}/{} ({:.2}%), median {:.4}s, p95 {:.4}s{min_eng}",
                s.passed, s.total, s.pass_rate_pct, s.median_secs, s.p95_secs
            );
            for d in &s.diagnostics {
                println!(
                    "  MISS {:?}: hits={} engines={:?} expected={:?} failed={:?}",
                    d.query,
                    d.hit_count,
                    d.engines_seen,
                    d.expected_domains,
                    d.unresponsive_engines
                );
            }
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
    queries: Vec<&'static SearchBenchCase>,
    concurrency: usize,
) -> SuiteSummary {
    let total = queries.len();
    // Serialize search-engine queries so all queries share the same rate-limit budget
    // without tripping concurrent per-engine CAPTCHA/429 cooldowns.
    let sem = Arc::new(Semaphore::new(concurrency.clamp(1, 1)));
    let mut set = JoinSet::new();

    for case in queries {
        let s = Arc::clone(&engine);
        let permit = Arc::clone(&sem);
        set.spawn(async move {
            let _guard = permit.acquire_owned().await.expect("sem open");
            let started = Instant::now();
            let res = s.search(case.query, 5).await;
            let elapsed = started.elapsed().as_secs_f64();
            let (ok, err_label, engines_count, diag) = match &res {
                Ok(sr) => {
                    let engines_seen: Vec<String> = sr
                        .hits
                        .iter()
                        .map(|h| h.engine.clone())
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect();
                    let engine_count = engines_seen.len();
                    let matched = sr.hits.iter().take(5).any(|h| {
                        let url_lower = h.url.to_ascii_lowercase();
                        case.expected_domains
                            .iter()
                            .any(|dom| url_lower.contains(dom))
                    });
                    if matched {
                        (true, None, engine_count, None)
                    } else {
                        let expected_str = case.expected_domains.join("|");
                        let msg = format!(
                            "{} (expected {expected_str}, engines={engine_count}, hits={})",
                            case.query,
                            sr.hits.len()
                        );
                        let diag = SearchMissDiagnostic {
                            query: case.query.to_string(),
                            expected_domains: case
                                .expected_domains
                                .iter()
                                .map(|d| (*d).to_string())
                                .collect(),
                            engines_seen,
                            hit_count: sr.hits.len(),
                            top_urls: sr.hits.iter().take(5).map(|h| h.url.clone()).collect(),
                            unresponsive_engines: sr.unresponsive_engines.clone(),
                        };
                        (false, Some(msg), engine_count, Some(diag))
                    }
                }
                Err(e) => {
                    let expected_str = case.expected_domains.join("|");
                    let msg = format!("{} (expected {expected_str}, err={e})", case.query);
                    let diag = SearchMissDiagnostic {
                        query: case.query.to_string(),
                        expected_domains: case
                            .expected_domains
                            .iter()
                            .map(|d| (*d).to_string())
                            .collect(),
                        engines_seen: Vec::new(),
                        hit_count: 0,
                        top_urls: Vec::new(),
                        unresponsive_engines: vec![("search".to_string(), e.to_string())],
                    };
                    (false, Some(msg), 0, Some(diag))
                }
            };
            (ok, elapsed, err_label, engines_count, diag)
        });
    }

    let mut passed = 0usize;
    let mut latencies = Vec::with_capacity(total);
    let mut failures = Vec::new();
    let mut diagnostics = Vec::new();
    let mut min_engines: Option<usize> = None;
    while let Some(joined) = set.join_next().await {
        if let Ok((ok, secs, err, eng_count, diag)) = joined {
            if ok {
                passed += 1;
            }
            if let Some(msg) = err {
                failures.push(msg);
            }
            if let Some(d) = diag {
                diagnostics.push(d);
            }
            min_engines = Some(min_engines.map_or(eng_count, |prev| prev.min(eng_count)));
            latencies.push(secs);
        }
    }
    failures.sort();
    diagnostics.sort_by(|a, b| a.query.cmp(&b.query));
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
        min_engines,
        diagnostics,
    }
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
        min_engines: None,
        diagnostics: Vec::new(),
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

/// Threshold configuration for `bs bench --smoke --ci` regression gates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CiGateConfig {
    /// Maximum allowed peak RSS in MiB (`None` disables the check).
    pub max_rss_mib: Option<f64>,
    /// Maximum allowed extraction latency in microseconds (`None` disables the check).
    pub max_extract_us: Option<f64>,
}

impl Default for CiGateConfig {
    fn default() -> Self {
        Self {
            max_rss_mib: Some(64.0),
            max_extract_us: Some(50_000.0),
        }
    }
}

/// Structured violation emitted when a CI regression gate threshold is exceeded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CiGateViolation {
    /// Metric identifier (`"peak_rss_mib"` or `"extract_us"`).
    pub metric: String,
    /// Observed metric value.
    pub actual: f64,
    /// Configured upper bound.
    pub limit: f64,
    /// Human-readable violation description.
    pub message: String,
}

/// Structured pass/fail result of evaluating CI regression gates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CiGateReport {
    /// `true` when no thresholds were violated.
    pub passed: bool,
    /// Observed peak RSS in MiB when available.
    pub peak_rss_mib: Option<f64>,
    /// Observed extraction latency in microseconds when available.
    pub extract_us: Option<f64>,
    /// All threshold violations encountered.
    pub violations: Vec<CiGateViolation>,
}

/// Evaluates observed smoke/bench metrics against configured CI regression thresholds.
#[must_use]
pub fn evaluate_ci_gates(
    config: &CiGateConfig,
    peak_rss_bytes: Option<u64>,
    extract_us: Option<f64>,
) -> CiGateReport {
    let peak_rss_mib = peak_rss_bytes.map(|b| b as f64 / 1_048_576.0);
    let mut violations = Vec::new();

    if let (Some(limit), Some(actual)) = (config.max_rss_mib, peak_rss_mib)
        && (!actual.is_finite() || actual > limit)
    {
        violations.push(CiGateViolation {
            metric: "peak_rss_mib".to_string(),
            actual,
            limit,
            message: format!("peak RSS {actual:.2} MiB exceeded limit {limit:.2} MiB"),
        });
    }

    if let (Some(limit), Some(actual)) = (config.max_extract_us, extract_us)
        && (!actual.is_finite() || actual > limit)
    {
        violations.push(CiGateViolation {
            metric: "extract_us".to_string(),
            actual,
            limit,
            message: format!("extract latency {actual:.1} us exceeded limit {limit:.1} us"),
        });
    }

    CiGateReport {
        passed: violations.is_empty(),
        peak_rss_mib,
        extract_us,
        violations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ci_gates_pass_within_limits() {
        let cfg = CiGateConfig {
            max_rss_mib: Some(64.0),
            max_extract_us: Some(50_000.0),
        };
        let report = evaluate_ci_gates(&cfg, Some(32 * 1_048_576), Some(12_500.0));
        assert!(report.passed);
        assert!(report.violations.is_empty());
        assert_eq!(report.peak_rss_mib, Some(32.0));
        assert_eq!(report.extract_us, Some(12_500.0));
    }

    #[test]
    fn ci_gates_fail_on_rss_and_extract_violations() {
        let cfg = CiGateConfig {
            max_rss_mib: Some(40.0),
            max_extract_us: Some(10_000.0),
        };
        let report = evaluate_ci_gates(&cfg, Some(50 * 1_048_576), Some(15_000.0));
        assert!(!report.passed);
        assert_eq!(report.violations.len(), 2);
        assert_eq!(report.violations[0].metric, "peak_rss_mib");
        assert_eq!(report.violations[1].metric, "extract_us");
    }

    #[test]
    fn ci_gates_skip_missing_metrics_and_disabled_limits() {
        let cfg = CiGateConfig {
            max_rss_mib: None,
            max_extract_us: Some(1_000.0),
        };
        let report = evaluate_ci_gates(&cfg, Some(512 * 1_048_576), None);
        assert!(report.passed);
        assert!(report.violations.is_empty());
    }
}

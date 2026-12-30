#![forbid(unsafe_code)]
//! Live `bs bench` runner for the bot-detection suite and 30-query search suite.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bs_core::error::{BeastError, Result};
use bs_core::traits::{FetchRequest, Fetcher, SearchProvider, SearchResult};
use bs_search::health::EngineHealth;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

pub use crate::smoke::run_smoke;
use crate::wire::build_services;

/// Default polite delay (ms) inserted between consecutive live benchmark queries.
pub const DEFAULT_DELAY_MS: u64 = 1_200;

/// Maximum deterministic jitter (ms) added on top of `delay_ms` (`0..=400` ms).
pub const MAX_JITTER_MS: u64 = 400;

static RECORD_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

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
    /// Polite delay in milliseconds between live search queries (`1200` ms default).
    pub delay_ms: u64,
    /// Honor persisted circuit-breaker cooldowns from `engine_health.json` (`true` default).
    pub cooldown_aware: bool,
    /// Optional explicit cap on search queries executed.
    pub max_queries: Option<usize>,
    /// Optional comma-separated engine allowlist used when evaluating search hits.
    pub engines: Option<Vec<String>>,
    /// Directory to save live search responses once (and replay if already recorded).
    pub record_dir: Option<PathBuf>,
    /// Directory to replay search responses offline with zero outbound HTTP calls.
    pub replay_dir: Option<PathBuf>,
}

impl Default for BenchOptions {
    fn default() -> Self {
        Self {
            bots: false,
            search: true,
            bots_file: None,
            limit: None,
            concurrency: 6,
            json: false,
            delay_ms: DEFAULT_DELAY_MS,
            cooldown_aware: true,
            max_queries: None,
            engines: None,
            record_dir: None,
            replay_dir: None,
        }
    }
}

/// Recorded search response persisted to disk for deterministic offline replay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordedSearchResponse {
    /// Normalized query string executed.
    pub query: String,
    /// Unix epoch timestamp (ms) when recorded.
    pub recorded_epoch_ms: u64,
    /// Observed wall-clock latency in seconds.
    pub elapsed_secs: f64,
    /// Captured [`SearchResult`] payload.
    pub result: SearchResult,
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
    /// Number of queries served from offline record/replay files.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replayed_queries: Option<usize>,
    /// Number of live responses newly written to `--record-dir`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recorded_queries: Option<usize>,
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
        expected_domains: &["rfc-editor.org", "datatracker.ietf.org", "httpwg.org"],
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
        expected_domains: &["openssl.org", "docs.openssl.org", "openssl-library.org"],
    },
    SearchBenchCase {
        query: "nginx documentation",
        expected_domains: &["nginx.org", "nginx.com"],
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
        expected_domains: &["w3.org", "html.spec.whatwg.org"],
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

/// Parses a comma-separated engine allowlist into trimmed, lowercased unique names.
#[must_use]
pub fn parse_engines_csv(raw: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for part in raw.split(',') {
        let norm = part.trim().to_ascii_lowercase();
        if !norm.is_empty() && seen.insert(norm.clone()) {
            out.push(norm);
        }
    }
    out
}

/// Computes deterministic polite jitter in `0..=400` ms for a benchmark query.
#[must_use]
pub fn polite_jitter_ms(query: &str, index: usize) -> u64 {
    let mut hasher = Sha256::new();
    hasher.update(query.as_bytes());
    hasher.update(index.to_le_bytes());
    let digest = hasher.finalize();
    let sample = u64::from_le_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ]);
    sample % (MAX_JITTER_MS + 1)
}

/// Computes the deterministic record/replay JSON file path for `query` under `dir`.
#[must_use]
pub fn record_file_path(dir: &Path, query: &str) -> PathBuf {
    let normalized = query.trim().to_ascii_lowercase();
    let mut slug = String::with_capacity(normalized.len().min(48));
    let mut prev_dash = false;
    for ch in normalized.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
        if slug.len() >= 40 {
            break;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        slug.push_str("query");
    }

    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    let digest = hasher.finalize();
    let short_hash = format!(
        "{:02x}{:02x}{:02x}{:02x}",
        digest[0], digest[1], digest[2], digest[3]
    );
    dir.join(format!("{slug}-{short_hash}.json"))
}

/// Loads a recorded search response from `dir`, returning `None` if absent or unreadable.
#[must_use]
pub fn load_search_record(dir: &Path, query: &str) -> Option<RecordedSearchResponse> {
    let path = record_file_path(dir, query);
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Atomically writes a recorded search response JSON file into `dir`.
pub fn save_search_record(dir: &Path, record: &RecordedSearchResponse) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = record_file_path(dir, &record.query);
    let json = serde_json::to_vec_pretty(record)
        .map_err(|e| BeastError::Config(format!("failed to serialize search record: {e}")))?;
    let seq = RECORD_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("record.json");
    let tmp_path = dir.join(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));
    std::fs::write(&tmp_path, &json)?;
    if let Err(err) = std::fs::rename(&tmp_path, &path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(path)
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis()
        .min(u128::from(u64::MAX)) as u64
}

/// Runs the requested benchmark suites and prints a human-readable or JSON report.
pub async fn run_bench(opts: BenchOptions) -> Result<()> {
    let needs_live_services = opts.bots || (opts.search && opts.replay_dir.is_none());
    let svc = if needs_live_services {
        Some(build_services(true)?)
    } else {
        None
    };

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
        let fetcher = svc
            .as_ref()
            .expect("live services built for bots")
            .fetcher
            .clone();
        Some(run_bots_suite(fetcher, sites, opts.concurrency).await)
    } else {
        None
    };

    let search_summary = if opts.search {
        let mut queries: Vec<&'static SearchBenchCase> = SEARCH_QUERIES.iter().collect();
        if let Some(cap) = opts.limit {
            queries.truncate(cap);
        }
        if let Some(cap) = opts.max_queries {
            queries.truncate(cap);
        }
        let provider: Option<Arc<dyn SearchProvider>> = svc
            .as_ref()
            .map(|s| Arc::clone(&s.search) as Arc<dyn SearchProvider>);
        let active_cooldowns = if opts.cooldown_aware {
            let health = EngineHealth::with_default_persistence(Duration::from_secs(60));
            let now_ms = now_epoch_ms();
            let snap = health.snapshot().await;
            snap.into_iter()
                .filter(|(_, entry)| entry.until_epoch_ms > now_ms)
                .map(|(engine, entry)| (engine, entry.reason))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        Some(run_search_suite_with_options(provider, queries, &opts, &active_cooldowns).await)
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
            let replay_info = match (s.replayed_queries, s.recorded_queries) {
                (Some(rep), Some(rec)) if rep > 0 || rec > 0 => {
                    format!(", replayed {rep}, recorded {rec}")
                }
                _ => String::new(),
            };
            println!(
                "Search: {}/{} ({:.2}%), median {:.4}s, p95 {:.4}s{min_eng}{replay_info}",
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
                Ok(resp) => {
                    let hay = resp.text.as_deref().unwrap_or("");
                    let class = classify_missing_phrase(resp.status, hay);
                    format!(
                        "[{}] {} (missing '{}' | HTTP {}, {} B, class={class})",
                        site.system,
                        site.url,
                        site.expected_phrase,
                        resp.status,
                        hay.len()
                    )
                }
                Err(e) => format!("[{}] {}: {e}", site.system, site.url),
            });
            (ok, elapsed, err_label)
        });
    }

    collect_suite(total, set).await
}

fn classify_missing_phrase(status: u16, body: &str) -> &'static str {
    let low = body.to_ascii_lowercase();
    if status == 429 {
        return "rate-limit";
    }
    if status == 401 || status == 403 {
        return "waf-block";
    }
    if [
        "cf-chl",
        "challenges.cloudflare.com",
        "datadome",
        "incapsula",
        "perimeterx",
        "px-captcha",
        "verify you are human",
        "are you a robot",
        "our systems have detected unusual traffic",
        "captcha",
        "access denied",
        "attention required",
    ]
    .iter()
    .any(|m| low.contains(m))
    {
        return "waf-challenge";
    }
    if [
        "before you continue",
        "consent.google",
        "accept all cookies",
        "cookie preferences",
        "manage consent",
    ]
    .iter()
    .any(|m| low.contains(m))
    {
        return "consent-interstitial";
    }
    if body.trim().is_empty() || body.len() < 1_000 {
        return "empty-or-tiny";
    }
    if low.contains("enable javascript") || low.contains("noscript") {
        return "js-required";
    }
    "layout-or-stale-needle"
}

async fn run_search_suite_with_options(
    engine: Option<Arc<dyn SearchProvider>>,
    queries: Vec<&'static SearchBenchCase>,
    opts: &BenchOptions,
    active_cooldowns: &[(String, String)],
) -> SuiteSummary {
    let total = queries.len();
    let engine_allowlist: Option<BTreeSet<String>> = opts
        .engines
        .as_ref()
        .filter(|list| !list.is_empty())
        .map(|list| {
            list.iter()
                .map(|e| e.trim().to_ascii_lowercase())
                .filter(|e| !e.is_empty())
                .collect()
        });

    let all_requested_cooling = opts.cooldown_aware
        && engine_allowlist.as_ref().is_some_and(|allowed| {
            !allowed.is_empty()
                && allowed.iter().all(|eng| {
                    active_cooldowns
                        .iter()
                        .any(|(cool, _)| cool.eq_ignore_ascii_case(eng))
                })
        });

    let mut passed = 0usize;
    let mut replayed_queries = 0usize;
    let mut recorded_queries = 0usize;
    let mut latencies = Vec::with_capacity(total);
    let mut failures = Vec::new();
    let mut diagnostics = Vec::new();
    let mut min_engines: Option<usize> = None;
    let mut prev_was_live = false;

    for (idx, case) in queries.into_iter().enumerate() {
        // Check offline replay first (`--replay-dir`, or existing file in `--record-dir`).
        let replay_hit = opts
            .replay_dir
            .as_deref()
            .and_then(|dir| load_search_record(dir, case.query))
            .or_else(|| {
                if opts.replay_dir.is_none() {
                    opts.record_dir
                        .as_deref()
                        .and_then(|dir| load_search_record(dir, case.query))
                } else {
                    None
                }
            });

        let (res, elapsed) = if let Some(recorded) = replay_hit {
            replayed_queries += 1;
            prev_was_live = false;
            (Ok(recorded.result), recorded.elapsed_secs)
        } else if opts.replay_dir.is_some() {
            prev_was_live = false;
            (
                Err(BeastError::Config(format!(
                    "missing replay record for {:?}",
                    case.query
                ))),
                0.0,
            )
        } else if all_requested_cooling {
            prev_was_live = false;
            let cooling_desc = active_cooldowns
                .iter()
                .map(|(e, r)| format!("{e}:{r}"))
                .collect::<Vec<_>>()
                .join(", ");
            (
                Err(BeastError::SearchFailed(format!(
                    "all requested engines in cooldown ({cooling_desc})"
                ))),
                0.0,
            )
        } else {
            // Polite pacing delay + deterministic jitter strictly between live queries.
            if prev_was_live && (opts.delay_ms > 0 || MAX_JITTER_MS > 0) {
                let jitter = polite_jitter_ms(case.query, idx);
                let sleep_ms = opts.delay_ms.saturating_add(jitter);
                if sleep_ms > 0 {
                    tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
                }
            }
            prev_was_live = true;

            let Some(provider) = &engine else {
                let expected_str = case.expected_domains.join("|");
                failures.push(format!(
                    "{} (expected {expected_str}, err=no search provider)",
                    case.query
                ));
                latencies.push(0.0);
                continue;
            };

            let started = Instant::now();
            let live_res = provider.search(case.query, 5).await;
            let secs = started.elapsed().as_secs_f64();

            if let (Ok(sr), Some(record_dir)) = (&live_res, opts.record_dir.as_deref()) {
                let rec = RecordedSearchResponse {
                    query: case.query.to_string(),
                    recorded_epoch_ms: now_epoch_ms(),
                    elapsed_secs: secs,
                    result: sr.clone(),
                };
                if save_search_record(record_dir, &rec).is_ok() {
                    recorded_queries += 1;
                }
            }
            (live_res, secs)
        };

        let (ok, err_label, engines_count, diag) = match &res {
            Ok(sr) => {
                let filtered_hits: Vec<_> = match &engine_allowlist {
                    Some(allowed) => sr
                        .hits
                        .iter()
                        .filter(|h| allowed.contains(&h.engine.to_ascii_lowercase()))
                        .collect(),
                    None => sr.hits.iter().collect(),
                };
                let engines_seen: Vec<String> = filtered_hits
                    .iter()
                    .map(|h| h.engine.clone())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                let engine_count = engines_seen.len();
                let matched = filtered_hits.iter().take(5).any(|h| {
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
                        filtered_hits.len()
                    );
                    let diag = SearchMissDiagnostic {
                        query: case.query.to_string(),
                        expected_domains: case
                            .expected_domains
                            .iter()
                            .map(|d| (*d).to_string())
                            .collect(),
                        engines_seen,
                        hit_count: filtered_hits.len(),
                        top_urls: filtered_hits
                            .iter()
                            .take(5)
                            .map(|h| h.url.clone())
                            .collect(),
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

        if ok {
            passed += 1;
        }
        if let Some(msg) = err_label {
            failures.push(msg);
        }
        if let Some(d) = diag {
            diagnostics.push(d);
        }
        min_engines = Some(min_engines.map_or(engines_count, |prev| prev.min(engines_count)));
        latencies.push(elapsed);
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
        replayed_queries: (replayed_queries > 0 || opts.replay_dir.is_some())
            .then_some(replayed_queries),
        recorded_queries: (recorded_queries > 0 || opts.record_dir.is_some())
            .then_some(recorded_queries),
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
        replayed_queries: None,
        recorded_queries: None,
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

    #[test]
    fn parse_engines_csv_trims_lowercases_and_dedups() {
        assert_eq!(
            parse_engines_csv(" DuckDuckGo , mojeek, duckduckgo, , WIKIPEDIA "),
            vec!["duckduckgo", "mojeek", "wikipedia"]
        );
        assert!(parse_engines_csv(" , , ").is_empty());
    }

    #[test]
    fn polite_jitter_is_deterministic_and_bounded() {
        let a = polite_jitter_ms("rust programming language", 0);
        let b = polite_jitter_ms("rust programming language", 0);
        assert_eq!(a, b);
        assert!(a <= MAX_JITTER_MS);
        for (i, spec) in SEARCH_QUERIES.iter().enumerate() {
            assert!(polite_jitter_ms(spec.query, i) <= MAX_JITTER_MS);
        }
    }

    struct CountingFakeProvider {
        calls: AtomicU64,
    }

    #[async_trait::async_trait]
    impl SearchProvider for CountingFakeProvider {
        fn name(&self) -> &'static str {
            "fake"
        }

        async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(SearchResult {
                query: query.to_string(),
                answers: Vec::new(),
                infoboxes: Vec::new(),
                hits: vec![bs_core::traits::SearchHit {
                    title: "Rust".to_string(),
                    url: "https://www.rust-lang.org/".to_string(),
                    snippet: "A language empowering everyone.".to_string(),
                    engine: "wiby".to_string(),
                    score: 1.0,
                }],
                unresponsive_engines: Vec::new(),
                elapsed_ms: 12,
            })
        }
    }

    #[tokio::test]
    async fn record_then_replay_uses_zero_extra_network_calls() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Arc::new(CountingFakeProvider {
            calls: AtomicU64::new(0),
        });
        let queries = vec![&SEARCH_QUERIES[0]];

        // First run with --record-dir calls provider once and persists fixture.
        let rec_opts = BenchOptions {
            record_dir: Some(dir.path().to_path_buf()),
            delay_ms: 0,
            cooldown_aware: false,
            ..BenchOptions::default()
        };
        let s1 = run_search_suite_with_options(
            Some(Arc::clone(&fake) as Arc<dyn SearchProvider>),
            queries.clone(),
            &rec_opts,
            &[],
        )
        .await;
        assert_eq!(s1.passed, 1);
        assert_eq!(s1.recorded_queries, Some(1));
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);

        // Second run with same --record-dir hits existing file on disk (0 extra calls).
        let s2 = run_search_suite_with_options(
            Some(Arc::clone(&fake) as Arc<dyn SearchProvider>),
            queries.clone(),
            &rec_opts,
            &[],
        )
        .await;
        assert_eq!(s2.passed, 1);
        assert_eq!(s2.replayed_queries, Some(1));
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);

        // Explicit --replay-dir works with no provider at all.
        let rep_opts = BenchOptions {
            replay_dir: Some(dir.path().to_path_buf()),
            delay_ms: 0,
            cooldown_aware: false,
            ..BenchOptions::default()
        };
        let s3 = run_search_suite_with_options(None, queries, &rep_opts, &[]).await;
        assert_eq!(s3.passed, 1);
        assert_eq!(s3.replayed_queries, Some(1));
    }

    #[tokio::test]
    async fn cooldown_aware_skips_when_all_requested_engines_are_cooling() {
        let fake = Arc::new(CountingFakeProvider {
            calls: AtomicU64::new(0),
        });
        let opts = BenchOptions {
            cooldown_aware: true,
            engines: Some(vec!["duckduckgo".to_string(), "mojeek".to_string()]),
            delay_ms: 0,
            ..BenchOptions::default()
        };
        let cooling = vec![
            ("duckduckgo".to_string(), "HTTP 202".to_string()),
            ("mojeek".to_string(), "CAPTCHA".to_string()),
        ];
        let summary = run_search_suite_with_options(
            Some(Arc::clone(&fake) as Arc<dyn SearchProvider>),
            vec![&SEARCH_QUERIES[0]],
            &opts,
            &cooling,
        )
        .await;
        assert_eq!(summary.passed, 0);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
        assert!(summary.failures[0].contains("cooldown"));
    }

    #[tokio::test]
    async fn engine_allowlist_filters_scored_hits() {
        let dir = tempfile::tempdir().unwrap();
        let rec = RecordedSearchResponse {
            query: SEARCH_QUERIES[0].query.to_string(),
            recorded_epoch_ms: 1_700_000_000_000,
            elapsed_secs: 0.05,
            result: SearchResult {
                query: SEARCH_QUERIES[0].query.to_string(),
                answers: Vec::new(),
                infoboxes: Vec::new(),
                hits: vec![bs_core::traits::SearchHit {
                    title: "Rust".to_string(),
                    url: "https://www.rust-lang.org/".to_string(),
                    snippet: "Systems programming.".to_string(),
                    engine: "wiby".to_string(),
                    score: 1.0,
                }],
                unresponsive_engines: Vec::new(),
                elapsed_ms: 50,
            },
        };
        save_search_record(dir.path(), &rec).unwrap();

        let opts = BenchOptions {
            replay_dir: Some(dir.path().to_path_buf()),
            engines: Some(vec!["mojeek".to_string()]),
            cooldown_aware: false,
            ..BenchOptions::default()
        };
        let summary =
            run_search_suite_with_options(None, vec![&SEARCH_QUERIES[0]], &opts, &[]).await;
        assert_eq!(summary.passed, 0);
        assert_eq!(summary.diagnostics[0].hit_count, 0);
    }

    #[tokio::test]
    async fn docs_nginx_com_matches_nginx_documentation() {
        let case = SEARCH_QUERIES
            .iter()
            .find(|c| c.query == "nginx documentation")
            .expect("nginx documentation case present");
        let dir = tempfile::tempdir().unwrap();
        let rec = RecordedSearchResponse {
            query: case.query.to_string(),
            recorded_epoch_ms: 1_700_000_000_000,
            elapsed_secs: 0.05,
            result: SearchResult {
                query: case.query.to_string(),
                answers: Vec::new(),
                infoboxes: Vec::new(),
                hits: vec![bs_core::traits::SearchHit {
                    title: "NGINX Documentation".to_string(),
                    url: "https://docs.nginx.com/nginx/admin-guide/web-server".to_string(),
                    snippet: "Official NGINX documentation.".to_string(),
                    engine: "duckduckgo".to_string(),
                    score: 1.0,
                }],
                unresponsive_engines: Vec::new(),
                elapsed_ms: 50,
            },
        };
        save_search_record(dir.path(), &rec).unwrap();

        let opts = BenchOptions {
            replay_dir: Some(dir.path().to_path_buf()),
            cooldown_aware: false,
            ..BenchOptions::default()
        };
        let summary = run_search_suite_with_options(None, vec![case], &opts, &[]).await;
        assert_eq!(summary.passed, 1);
        assert!(summary.failures.is_empty());
    }
}

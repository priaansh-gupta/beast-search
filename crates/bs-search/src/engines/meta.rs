#![forbid(unsafe_code)]
//! Concurrent meta-search execution loop, DDG fallback, and infobox deduplication.

use std::sync::Arc;

use bs_core::{Fetcher, ImpersonateProfile, Result, traits::SearchInfobox, traits::SearchResult};
use tokio::{task::JoinSet, time::Instant};

use super::{
    ENGINE_SPECS, EngineKind, EngineMode, EngineOutput, EngineSpec, fetch_serp, fetch_serp_post,
    run_html_engine,
};
use crate::{
    MetaSearchConfig,
    format::MAX_LIMIT,
    health::EngineHealth,
    rrf::{EngineBatch, fuse_rrf, has_rrf_consensus},
    url_norm::{extract_site_filters, matches_any_site_filter},
};

/// Grace window applied when two web engines returned with zero URL overlap yet
/// so fast responses wait briefly for corroboration without stalling until `soft_timeout`.
const QUORUM_WAIT_GRACE: std::time::Duration = std::time::Duration::from_millis(250);

/// Longer grace window applied when only a single web engine has returned while
/// other web engines are still in flight (e.g., slower Yahoo corroborating Bing).
const SINGLE_ENGINE_GRACE: std::time::Duration = std::time::Duration::from_millis(650);

#[derive(Debug)]
struct EngineOutcome {
    engine: &'static str,
    kind: EngineKind,
    weight: f64,
    result: std::result::Result<EngineOutput, String>,
}

async fn query_single_engine(
    spec: EngineSpec,
    query: String,
    fetcher: Arc<dyn Fetcher>,
    health: Arc<EngineHealth>,
    deadline: Instant,
) -> EngineOutcome {
    let f = &*fetcher;
    let result = match spec.mode {
        EngineMode::Ddg => query_ddg(f, &health, &query, deadline).await,
        EngineMode::Html {
            url_fn,
            parse_fn,
            profile,
        } => run_html_engine(
            f,
            &health,
            spec.name,
            url_fn(&query),
            profile,
            deadline,
            parse_fn,
        )
        .await
        .and_then(|out| {
            if matches!(spec.name, "bing" | "yahoo")
                && super::bing::looks_like_poisoned_serp(&query, &out.hits)
            {
                Err("poisoned SERP".to_string())
            } else {
                Ok(out)
            }
        }),
        EngineMode::Json { url_fn, parse_fn } => fetch_serp(
            f,
            &health,
            spec.name,
            url_fn(&query),
            ImpersonateProfile::Safari,
            deadline,
        )
        .await
        .map(|resp| parse_fn(&resp.body)),
    };

    EngineOutcome {
        engine: spec.name,
        kind: spec.kind,
        weight: spec.weight,
        result,
    }
}

async fn query_ddg(
    fetcher: &dyn Fetcher,
    health: &EngineHealth,
    query: &str,
    deadline: Instant,
) -> std::result::Result<EngineOutput, String> {
    let html_url = super::ddg::ddg_html_url(query);
    if let Ok(out) = run_html_engine(
        fetcher,
        health,
        "duckduckgo",
        html_url,
        ImpersonateProfile::Safari,
        deadline,
        super::ddg::parse_ddg_html,
    )
    .await
    {
        return Ok(out);
    }

    let form_body = super::ddg::ddg_lite_form_body(query).into_bytes();
    let resp = fetch_serp_post(
        fetcher,
        health,
        "duckduckgo_lite",
        super::ddg::DDG_LITE_POST_URL.to_string(),
        form_body,
        ImpersonateProfile::Firefox,
        deadline,
    )
    .await?;
    let html = String::from_utf8_lossy(&resp.body);
    let hits = super::ddg::parse_ddg_lite(&html, &resp.url);
    if hits.is_empty() {
        Err("no results".to_string())
    } else {
        health.record_success("duckduckgo_lite").await;
        Ok(EngineOutput {
            hits,
            ..EngineOutput::default()
        })
    }
}

async fn query_searxng(
    base_url: String,
    query: String,
    fetcher: Arc<dyn Fetcher>,
    health: Arc<EngineHealth>,
    deadline: Instant,
) -> EngineOutcome {
    let url = super::searxng::searxng_search_url(&base_url, &query);
    let result = fetch_serp(
        &*fetcher,
        &health,
        "searxng",
        url,
        ImpersonateProfile::Safari,
        deadline,
    )
    .await
    .map(|resp| super::searxng::parse_searxng_json(&resp.body));
    EngineOutcome {
        engine: "searxng",
        kind: EngineKind::Web,
        weight: 1.3,
        result,
    }
}

/// Runs concurrent meta-search across all adapters with soft/hard timeouts and RRF fusion.
///
/// # Errors
///
/// Never fails with transport errors from individual engines; individual failures
/// are recorded in [`SearchResult::unresponsive_engines`].
pub async fn run_meta_search(
    query: String,
    limit: usize,
    fetcher: Arc<dyn Fetcher>,
    health: Arc<EngineHealth>,
    config: &MetaSearchConfig,
) -> Result<SearchResult> {
    run_meta_search_filtered(query, limit, fetcher, health, config, None).await
}

/// Runs concurrent meta-search restricted to an optional engine allowlist.
///
/// When `engines` is `Some(allowlist)` and non-empty, only the listed engines are spawned,
/// early web-engine grace cutoffs are disabled so slower specialty engines finish within
/// `hard_timeout`, and every requested engine either finishes cleanly or is recorded in
/// [`SearchResult::unresponsive_engines`].
///
/// # Errors
///
/// Never fails with transport errors from individual engines; individual failures
/// are recorded in [`SearchResult::unresponsive_engines`].
pub async fn run_meta_search_filtered(
    query: String,
    limit: usize,
    fetcher: Arc<dyn Fetcher>,
    health: Arc<EngineHealth>,
    config: &MetaSearchConfig,
    engines: Option<&[String]>,
) -> Result<SearchResult> {
    let started = Instant::now();
    let soft_deadline = started + config.soft_timeout;
    let hard_deadline = started + config.hard_timeout;
    let site_filters = extract_site_filters(&query);
    let searxng_url = super::searxng::configured_searxng_url();

    let allowlist: Option<Vec<String>> = engines.and_then(|list| {
        let mut norm = Vec::new();
        for name in list {
            let trimmed = name.trim().to_ascii_lowercase();
            if !trimmed.is_empty() && !norm.contains(&trimmed) {
                norm.push(trimmed);
            }
        }
        (!norm.is_empty()).then_some(norm)
    });
    let is_filtered = allowlist.is_some();
    let is_allowed = |name: &str| match &allowlist {
        Some(list) => list.iter().any(|allowed| allowed == name),
        None => true,
    };

    let selected_specs: Vec<EngineSpec> = ENGINE_SPECS
        .iter()
        .copied()
        .filter(|s| is_allowed(s.name))
        .collect();
    let include_searxng = searxng_url.is_some() && is_allowed("searxng");
    let web_engine_total = selected_specs
        .iter()
        .filter(|s| s.kind == EngineKind::Web)
        .count()
        + usize::from(include_searxng);

    let mut set = JoinSet::new();
    let mut spawned_engines: Vec<String> = Vec::new();
    for spec in selected_specs {
        spawned_engines.push(spec.name.to_string());
        let q = query.clone();
        let f = Arc::clone(&fetcher);
        let h = Arc::clone(&health);
        set.spawn(async move { query_single_engine(spec, q, f, h, hard_deadline).await });
    }
    let mut unresponsive: Vec<(String, String)> = Vec::new();
    if include_searxng {
        if let Some(base_url) = searxng_url {
            spawned_engines.push("searxng".to_string());
            let q = query.clone();
            let f = Arc::clone(&fetcher);
            let h = Arc::clone(&health);
            set.spawn(async move { query_searxng(base_url, q, f, h, hard_deadline).await });
        }
    } else if is_filtered && is_allowed("searxng") {
        unresponsive.push(("searxng".to_string(), "not configured".to_string()));
    }

    let mut batches: Vec<EngineBatch> = Vec::new();
    let mut answers: Vec<String> = Vec::new();
    let mut infoboxes: Vec<SearchInfobox> = Vec::new();
    let mut completed_engines: Vec<String> = Vec::new();
    let mut web_successes = 0usize;
    let mut web_failures = 0usize;
    let mut total_hits = 0usize;
    let mut total_web_hits = 0usize;
    let mut grace_deadline: Option<Instant> = None;

    loop {
        let current_cutoff = if is_filtered {
            hard_deadline
        } else if let Some(grace) = grace_deadline {
            grace.min(soft_deadline).min(hard_deadline)
        } else if total_hits > 0 {
            soft_deadline.min(hard_deadline)
        } else {
            hard_deadline
        };

        if Instant::now() >= current_cutoff {
            break;
        }

        match tokio::time::timeout_at(current_cutoff, set.join_next()).await {
            Ok(Some(Ok(outcome))) => {
                completed_engines.push(outcome.engine.to_string());
                match outcome.result {
                    Ok(mut out) => {
                        if !site_filters.is_empty() {
                            out.hits
                                .retain(|hit| matches_any_site_filter(&hit.url, &site_filters));
                        }
                        if outcome.kind == EngineKind::Web && !out.hits.is_empty() {
                            web_successes += 1;
                            total_web_hits += out.hits.len();
                        } else if outcome.kind == EngineKind::Web {
                            web_failures += 1;
                        }
                        if !out.hits.is_empty() {
                            health.record_success(outcome.engine).await;
                        }
                        total_hits += out.hits.len();
                        for ans in out.answers {
                            if !answers.contains(&ans) {
                                answers.push(ans);
                            }
                        }
                        for ib in out.infoboxes {
                            push_dedup_infobox(&mut infoboxes, ib);
                        }
                        if !out.hits.is_empty() {
                            batches.push(EngineBatch {
                                engine: outcome.engine,
                                weight: outcome.weight,
                                hits: out.hits,
                            });
                        }
                    }
                    Err(reason) => {
                        if outcome.kind == EngineKind::Web {
                            web_failures += 1;
                        }
                        unresponsive.push((outcome.engine.to_string(), reason));
                    }
                }

                if !is_filtered && let Some(grace) = config.quorum_grace {
                    let all_web_done = web_successes + web_failures >= web_engine_total;
                    let has_consensus = has_rrf_consensus(&batches);
                    if web_successes >= 3 || (web_successes >= 1 && all_web_done) {
                        let tail = Instant::now() + grace.min(std::time::Duration::from_millis(15));
                        grace_deadline = Some(grace_deadline.map_or(tail, |prev| prev.min(tail)));
                    } else if web_successes >= 2 && has_consensus {
                        let tail = Instant::now() + grace;
                        grace_deadline = Some(grace_deadline.map_or(tail, |prev| prev.min(tail)));
                    } else if grace_deadline.is_none() && web_successes >= 2 {
                        grace_deadline = Some(Instant::now() + grace.max(QUORUM_WAIT_GRACE));
                    } else if grace_deadline.is_none()
                        && web_successes >= 1
                        && total_web_hits >= 5
                        && web_failures >= 3
                    {
                        grace_deadline = Some(Instant::now() + grace.max(SINGLE_ENGINE_GRACE));
                    }
                }
            }
            Ok(Some(Err(join_err))) => {
                unresponsive.push(("meta".to_string(), join_err.to_string()));
            }
            Ok(None) | Err(_) => break,
        }
    }

    set.abort_all();

    if is_filtered {
        for eng in spawned_engines {
            let accounted = completed_engines.iter().any(|c| c == &eng)
                || unresponsive.iter().any(|(u, _)| u == &eng);
            if !accounted {
                unresponsive.push((eng, "timed out".to_string()));
            }
        }
    }

    let mut fused = fuse_rrf(&batches, config.rrf_k);
    if !site_filters.is_empty() {
        fused.retain(|hit| matches_any_site_filter(&hit.url, &site_filters));
    }
    fused.truncate(limit.clamp(1, MAX_LIMIT));

    Ok(SearchResult {
        query,
        answers,
        infoboxes,
        hits: fused,
        unresponsive_engines: unresponsive,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

fn push_dedup_infobox(dest: &mut Vec<SearchInfobox>, candidate: SearchInfobox) {
    let cand_title = candidate.title.to_ascii_lowercase();
    let duplicate = dest.iter().any(|existing| {
        let ex_title = existing.title.to_ascii_lowercase();
        (!ex_title.is_empty()
            && (ex_title == cand_title
                || cand_title.contains(&ex_title)
                || ex_title.contains(&cand_title)))
            || existing.content == candidate.content
    });
    if !duplicate && dest.len() < 2 {
        dest.push(candidate);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use async_trait::async_trait;
    use bs_core::{BeastError, FetchRequest, FetchResponse, HttpMethod};
    use tokio::sync::Mutex;

    use super::*;

    struct RecordingFetcher {
        requests: Mutex<Vec<FetchRequest>>,
        ddg_html_status: u16,
    }

    #[async_trait]
    impl Fetcher for RecordingFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            self.requests.lock().await.push(req.clone());
            if req.url.contains("html.duckduckgo.com") {
                return Ok(FetchResponse {
                    url: req.url,
                    status: self.ddg_html_status,
                    content_type: "text/html".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: bytes::Bytes::from_static(b"<title>Captcha</title>"),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                });
            }
            if req.url == super::super::ddg::DDG_LITE_POST_URL {
                let html = r#"<table>
                  <tr><td><a class="result-link" href="https://www.linkedin.com/jobs/view/999">Rust Job</a></td></tr>
                  <tr><td class="result-snippet">Senior Rust role.</td></tr>
                  <tr><td><a class="result-link" href="https://www.geeksforgeeks.org/rust-tutorial/">Offsite Tutorial</a></td></tr>
                  <tr><td class="result-snippet">Not on LinkedIn.</td></tr>
                </table>"#;
                return Ok(FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "text/html".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: bytes::Bytes::from(html),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                });
            }
            if req.url.contains("en.wikipedia.org") {
                let json = r#"{"query":{"pages":{"1":{"index":1,"title":"Geeks","fullurl":"https://www.geeksforgeeks.org/wiki/rust","extract":"Offsite wiki."}}}}"#;
                return Ok(FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "application/json".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: bytes::Bytes::from(json),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                });
            }
            if req.url.contains("www.bing.com") {
                let html = r#"<li class="b_algo"><h2><a href="https://www.geeksforgeeks.org/rust/">GFG</a></h2><div class="b_caption"><p>Offsite Bing hit.</p></div></li>"#;
                return Ok(FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "text/html".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: bytes::Bytes::from(html),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                });
            }
            Err(BeastError::Transport("unmocked".to_string()))
        }
    }

    #[tokio::test]
    async fn ddg_falls_back_to_lite_post_when_primary_blocked_and_cooling() {
        let fetcher = Arc::new(RecordingFetcher {
            requests: Mutex::new(Vec::new()),
            ddg_html_status: 429,
        });
        let health = Arc::new(EngineHealth::new(Duration::from_secs(60)));
        let deadline = Instant::now() + Duration::from_secs(2);

        let first = query_ddg(&*fetcher, &health, "rust site:linkedin.com/jobs", deadline)
            .await
            .expect("lite POST fallback should succeed after 429");
        assert_eq!(first.hits.len(), 2);

        // Second call sees primary duckduckgo in cooldown and still succeeds via lite POST.
        let second = query_ddg(&*fetcher, &health, "rust site:linkedin.com/jobs", deadline)
            .await
            .expect("lite POST fallback should succeed while primary is cooling down");
        assert_eq!(second.hits.len(), 2);

        let reqs = fetcher.requests.lock().await;
        let post_reqs: Vec<&FetchRequest> = reqs
            .iter()
            .filter(|r| r.url == super::super::ddg::DDG_LITE_POST_URL)
            .collect();
        assert_eq!(post_reqs.len(), 2);
        for post in post_reqs {
            assert_eq!(post.method, HttpMethod::Post);
            assert_eq!(
                post.content_type.as_deref(),
                Some("application/x-www-form-urlencoded")
            );
            let body = std::str::from_utf8(post.body.as_deref().unwrap()).unwrap();
            assert!(body.starts_with("q="));
        }
    }

    #[tokio::test]
    async fn meta_search_strictly_filters_offsite_hits_for_site_operator() {
        let fetcher = Arc::new(RecordingFetcher {
            requests: Mutex::new(Vec::new()),
            ddg_html_status: 429,
        });
        let health = Arc::new(EngineHealth::new(Duration::from_secs(60)));
        let cfg = MetaSearchConfig {
            soft_timeout: Duration::from_millis(500),
            hard_timeout: Duration::from_millis(1000),
            quorum_grace: Some(Duration::from_millis(15)),
            circuit_breaker_cooldown: Duration::from_secs(60),
            rrf_k: 60.0,
        };

        let res = run_meta_search(
            "rust site:linkedin.com/jobs".to_string(),
            10,
            fetcher,
            health,
            &cfg,
        )
        .await
        .expect("meta search succeeds");

        assert_eq!(res.hits.len(), 1);
        assert_eq!(res.hits[0].url, "https://www.linkedin.com/jobs/view/999");
        assert!(!res.hits.iter().any(|h| h.url.contains("geeksforgeeks.org")));
    }

    struct DelayedSecondEngineFetcher;

    #[async_trait]
    impl Fetcher for DelayedSecondEngineFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            if req.url.contains("www.bing.com") {
                let html = (1..=6)
                    .map(|i| {
                        format!(
                            r#"<li class="b_algo"><h2><a href="https://noise.example/{i}">Noise {i}</a></h2><div class="b_caption"><p>n</p></div></li>"#
                        )
                    })
                    .collect::<String>();
                return Ok(FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "text/html".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: bytes::Bytes::from(html),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                });
            }
            if req.url.contains("html.duckduckgo.com") {
                tokio::time::sleep(Duration::from_millis(80)).await;
                let html = r#"<div class="web-result">
                    <a class="result__a" href="https://www.openssl.org/docs/">OpenSSL Docs</a>
                    <a class="result__snippet">Official OpenSSL documentation.</a>
                </div>"#;
                return Ok(FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "text/html".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: bytes::Bytes::from_static(html.as_bytes()),
                    title: None,
                    text: None,
                    elapsed_ms: 80,
                });
            }
            Err(BeastError::Transport("fast failure".to_string()))
        }
    }

    #[tokio::test]
    async fn single_engine_waits_quorum_grace_for_corroboration() {
        let fetcher = Arc::new(DelayedSecondEngineFetcher);
        let health = Arc::new(EngineHealth::new(Duration::from_secs(60)));
        let cfg = MetaSearchConfig {
            soft_timeout: Duration::from_millis(1_000),
            hard_timeout: Duration::from_millis(1_500),
            quorum_grace: Some(Duration::from_millis(15)),
            circuit_breaker_cooldown: Duration::from_secs(60),
            rrf_k: 60.0,
        };

        let res = run_meta_search(
            "openssl documentation".to_string(),
            5,
            fetcher,
            health,
            &cfg,
        )
        .await
        .expect("meta search succeeds");

        assert!(
            res.hits.iter().any(|h| h.url.contains("openssl.org")),
            "expected slower duckduckgo result to join within quorum grace, got: {:?}",
            res.hits
        );
        assert_eq!(res.hits[0].engine, "duckduckgo");
    }

    #[tokio::test]
    async fn meta_search_filtered_spawns_only_allowlisted_engines() {
        let fetcher = Arc::new(RecordingFetcher {
            requests: Mutex::new(Vec::new()),
            ddg_html_status: 200,
        });
        let health = Arc::new(EngineHealth::new(Duration::from_secs(60)));
        let cfg = MetaSearchConfig {
            soft_timeout: Duration::from_millis(500),
            hard_timeout: Duration::from_millis(1_000),
            quorum_grace: Some(Duration::from_millis(15)),
            circuit_breaker_cooldown: Duration::from_secs(60),
            rrf_k: 60.0,
        };
        let allowlist = vec!["wikipedia".to_string(), "wikidata".to_string()];

        let res = run_meta_search_filtered(
            "rust".to_string(),
            5,
            Arc::clone(&fetcher) as Arc<dyn Fetcher>,
            health,
            &cfg,
            Some(&allowlist),
        )
        .await
        .expect("filtered meta search succeeds");

        let reqs = fetcher.requests.lock().await;
        assert!(!reqs.is_empty());
        for req in reqs.iter() {
            assert!(
                req.url.contains("wikipedia.org") || req.url.contains("wikidata.org"),
                "unexpected request to unrequested engine: {}",
                req.url
            );
        }
        assert!(
            res.unresponsive_engines
                .iter()
                .all(|(name, _)| name == "wikipedia" || name == "wikidata"),
            "unexpected unresponsive engines: {:?}",
            res.unresponsive_engines
        );
        assert!(
            res.unresponsive_engines
                .iter()
                .any(|(name, _)| name == "wikidata"),
            "failing requested engine must appear in unresponsive_engines: {:?}",
            res.unresponsive_engines
        );
    }

    #[tokio::test]
    async fn meta_search_filtered_records_timed_out_engine() {
        struct SlowEngineFetcher;

        #[async_trait]
        impl Fetcher for SlowEngineFetcher {
            async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
                if req.url.contains("wikipedia.org") {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                }
                Err(BeastError::Transport("unmocked".to_string()))
            }
        }

        let health = Arc::new(EngineHealth::new(Duration::from_secs(60)));
        let cfg = MetaSearchConfig {
            soft_timeout: Duration::from_millis(50),
            hard_timeout: Duration::from_millis(80),
            quorum_grace: Some(Duration::from_millis(10)),
            circuit_breaker_cooldown: Duration::from_secs(60),
            rrf_k: 60.0,
        };
        let allowlist = vec!["wikipedia".to_string()];

        let res = run_meta_search_filtered(
            "rust".to_string(),
            5,
            Arc::new(SlowEngineFetcher),
            health,
            &cfg,
            Some(&allowlist),
        )
        .await
        .expect("filtered meta search handles timeout");

        assert!(
            res.unresponsive_engines
                .iter()
                .any(|(name, _)| name == "wikipedia"),
            "timed-out requested engine must appear in unresponsive_engines: {:?}",
            res.unresponsive_engines
        );
    }

    #[test]
    fn known_engine_names_matches_engine_specs() {
        let mut expected: Vec<&str> = ENGINE_SPECS.iter().map(|s| s.name).collect();
        expected.push("searxng");
        let mut actual: Vec<&str> = super::super::KNOWN_ENGINE_NAMES.to_vec();
        expected.sort_unstable();
        actual.sort_unstable();
        assert_eq!(actual, expected);
    }
}

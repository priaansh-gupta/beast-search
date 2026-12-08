#![forbid(unsafe_code)]
//! Concurrent meta-search execution loop, DDG fallback, and infobox deduplication.

use std::sync::Arc;

use bs_core::{Fetcher, ImpersonateProfile, Result, traits::SearchInfobox, traits::SearchResult};
use tokio::{task::JoinSet, time::Instant};

use super::{
    ENGINE_SPECS, EngineKind, EngineMode, EngineOutput, EngineSpec, fetch_serp, run_html_engine,
};
use crate::{
    MetaSearchConfig,
    format::MAX_LIMIT,
    health::EngineHealth,
    rrf::{EngineBatch, fuse_rrf},
};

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
        } => {
            run_html_engine(
                f,
                &health,
                spec.name,
                url_fn(&query),
                profile,
                deadline,
                parse_fn,
            )
            .await
        }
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
    match run_html_engine(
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
        Ok(out) => return Ok(out),
        Err(err)
            if err.contains("CAPTCHA")
                || err.contains("429")
                || err.contains("blocked")
                || err.contains("cooldown") =>
        {
            return Err(err);
        }
        Err(_) => {}
    }

    run_html_engine(
        fetcher,
        health,
        "duckduckgo",
        super::ddg::ddg_lite_url(query),
        ImpersonateProfile::Firefox,
        deadline,
        super::ddg::parse_ddg_lite,
    )
    .await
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
    let started = Instant::now();
    let soft_deadline = started + config.soft_timeout;
    let hard_deadline = started + config.hard_timeout;
    let web_engine_total = ENGINE_SPECS
        .iter()
        .filter(|s| s.kind == EngineKind::Web)
        .count();

    let mut set = JoinSet::new();
    for &spec in ENGINE_SPECS {
        let q = query.clone();
        let f = Arc::clone(&fetcher);
        let h = Arc::clone(&health);
        set.spawn(async move { query_single_engine(spec, q, f, h, hard_deadline).await });
    }

    let mut batches: Vec<EngineBatch> = Vec::new();
    let mut answers: Vec<String> = Vec::new();
    let mut infoboxes: Vec<SearchInfobox> = Vec::new();
    let mut unresponsive: Vec<(String, String)> = Vec::new();
    let mut web_successes = 0usize;
    let mut web_failures = 0usize;
    let mut total_hits = 0usize;
    let mut total_web_hits = 0usize;
    let mut grace_deadline: Option<Instant> = None;

    loop {
        let current_cutoff = if let Some(grace) = grace_deadline {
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
                match outcome.result {
                    Ok(out) => {
                        if outcome.kind == EngineKind::Web && !out.hits.is_empty() {
                            web_successes += 1;
                            total_web_hits += out.hits.len();
                        } else if outcome.kind == EngineKind::Web {
                            web_failures += 1;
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

                if let Some(grace) = config.quorum_grace {
                    let all_web_done = web_successes + web_failures >= web_engine_total;
                    if web_successes >= 3 || (web_successes >= 1 && all_web_done) {
                        let tail = Instant::now() + grace.min(std::time::Duration::from_millis(15));
                        grace_deadline = Some(grace_deadline.map_or(tail, |prev| prev.min(tail)));
                    } else if grace_deadline.is_none()
                        && (web_successes >= 2
                            || (web_successes >= 1 && total_web_hits >= 5 && web_failures >= 3))
                    {
                        grace_deadline = Some(Instant::now() + grace);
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

    let mut fused = fuse_rrf(&batches, config.rrf_k);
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

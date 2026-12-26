//! Per-request worker execution, scratch buffer pool, and atomic crawl metrics.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bs_core::{
    error::BeastError,
    fallback::detect_bot_check,
    traits::{ExtractOptions, Extractor, FetchRequest, FetchResponse, Fetcher},
};
use tokio::{
    sync::{Mutex, Semaphore, mpsc},
    time::Instant,
};
use url::Url;

use crate::{
    frontier::{Frontier, FrontierEntry, url_hash_hex},
    links::{ScratchPool, filter_links},
    robots::RobotsCache,
    throttle::{AutoThrottle, parse_retry_after},
    types::{CrawlItem, CrawlStats, SpiderConfig},
};

pub(crate) struct CrawlContext {
    pub(crate) config: SpiderConfig,
    pub(crate) fetcher: Arc<dyn Fetcher>,
    pub(crate) extractor: Arc<dyn Extractor>,
    pub(crate) frontier: Arc<Frontier>,
    pub(crate) throttle: Arc<AutoThrottle>,
    pub(crate) robots: Option<Arc<RobotsCache>>,
    pub(crate) export_tx: mpsc::Sender<CrawlItem>,
    pub(crate) domain_semaphores: Mutex<HashMap<String, Arc<Semaphore>>>,
    pub(crate) scratch_pool: ScratchPool,
    pub(crate) metrics: Arc<AtomicStats>,
    pub(crate) pause_requested: Arc<AtomicBool>,
    pub(crate) pages_reserved: AtomicUsize,
}

impl CrawlContext {
    async fn domain_semaphore(&self, domain: &str) -> Option<Arc<Semaphore>> {
        let cap = self.config.concurrent_requests_per_domain;
        if cap == 0 {
            return None;
        }
        let mut guard = self.domain_semaphores.lock().await;
        if guard.len() > 4096 {
            guard.retain(|_, sem| Arc::strong_count(sem) > 1);
        }
        Some(
            guard
                .entry(domain.to_ascii_lowercase())
                .or_insert_with(|| Arc::new(Semaphore::new(cap)))
                .clone(),
        )
    }
}

pub(crate) async fn process_entry(ctx: Arc<CrawlContext>, entry: FrontierEntry) {
    if ctx
        .frontier
        .is_exported(&entry.idempotency_key)
        .await
        .unwrap_or(false)
    {
        ctx.pages_reserved.fetch_sub(1, Ordering::AcqRel);
        ctx.metrics
            .items_skipped_idempotent
            .fetch_add(1, Ordering::Relaxed);
        let _ = ctx
            .frontier
            .finish_entry(&entry.idempotency_key, false)
            .await;
        return;
    }

    let mut robots_floor = Duration::ZERO;
    if let Some(robots) = &ctx.robots {
        let (allowed, min_delay) = robots.check(&entry.url).await;
        if !allowed {
            ctx.pages_reserved.fetch_sub(1, Ordering::AcqRel);
            ctx.metrics
                .robots_disallowed
                .fetch_add(1, Ordering::Relaxed);
            let _ = ctx
                .frontier
                .finish_entry(&entry.idempotency_key, false)
                .await;
            return;
        }
        robots_floor = min_delay.unwrap_or(Duration::ZERO);
    }

    let domain = Url::parse(&entry.url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
        .unwrap_or_default();

    let domain_sem = ctx.domain_semaphore(&domain).await;
    let _domain_permit = match &domain_sem {
        Some(sem) => sem.acquire().await.ok(),
        None => None,
    };

    ctx.throttle.acquire(&domain, robots_floor).await;

    let mut req = FetchRequest::get(entry.url.clone());
    req.impersonate = ctx.config.impersonate;
    if !ctx.config.user_agent.is_empty() {
        req.headers
            .push(("User-Agent".to_string(), ctx.config.user_agent.clone()));
    }

    let started = Instant::now();
    let fetch_res = ctx.fetcher.fetch(req).await;
    let latency = started.elapsed();

    match fetch_res {
        Ok(resp) => handle_response(&ctx, &entry, &domain, robots_floor, latency, resp).await,
        Err(err) => handle_fetch_error(&ctx, &entry, &domain, robots_floor, latency, err).await,
    }
}

async fn handle_response(
    ctx: &CrawlContext,
    entry: &FrontierEntry,
    domain: &str,
    robots_floor: Duration,
    latency: Duration,
    resp: FetchResponse,
) {
    let status = resp.status;
    let retry_after = parse_retry_after(&resp.headers, SystemTime::now());
    let bot_check = detect_bot_check(&resp.body).is_some();
    let blocked = bot_check || matches!(status, 401 | 403 | 407 | 429 | 500 | 502 | 503 | 504);

    let (_delay, _soft_reason) = ctx
        .throttle
        .record_with_body(
            domain,
            latency,
            status,
            &resp.body,
            blocked,
            retry_after,
            robots_floor,
        )
        .await;

    ctx.metrics.pages_crawled.fetch_add(1, Ordering::Relaxed);
    ctx.metrics
        .response_bytes
        .fetch_add(resp.body.len() as u64, Ordering::Relaxed);
    ctx.metrics.record_status(status).await;

    if blocked {
        ctx.metrics.blocked_requests.fetch_add(1, Ordering::Relaxed);
        maybe_requeue_blocked(ctx, entry).await;
        let _ = ctx
            .frontier
            .finish_entry(&entry.idempotency_key, false)
            .await;
        return;
    }

    if !(200..300).contains(&status) {
        let _ = ctx
            .frontier
            .finish_entry(&entry.idempotency_key, false)
            .await;
        return;
    }

    let is_html = resp.content_type.is_empty()
        || matches!(
            resp.content_type.as_str(),
            "text/html" | "application/xhtml+xml"
        );

    let (title, content, links_count, raw_links) = if is_html {
        let mut scratch = ctx.scratch_pool.checkout().await;
        let opts = ExtractOptions {
            base_url: resp.url.clone(),
            charset: resp.charset.clone(),
            format: ctx.config.extract_format,
            css_selector: ctx.config.css_selector.clone(),
            main_content_only: ctx.config.main_content_only,
            ..ExtractOptions::markdown(entry.url.clone())
        };
        let (extracted, raw_links) = if entry.depth < ctx.config.max_depth {
            let doc =
                bs_extract::Document::parse(&resp.body, &opts.base_url, opts.charset.as_deref());
            match doc.extract_markdown_and_links(&opts, &mut scratch) {
                Ok((page, links)) => (Ok(page), links),
                Err(err) => (Err(err), Vec::new()),
            }
        } else {
            (
                ctx.extractor.extract_into(&resp.body, &opts, &mut scratch),
                Vec::new(),
            )
        };
        ctx.scratch_pool.checkin(scratch).await;

        match extracted {
            Ok(page) => (page.title, page.text, page.link_count, raw_links),
            Err(_) => (
                resp.title.unwrap_or_default(),
                resp.text.unwrap_or_default(),
                0,
                raw_links,
            ),
        }
    } else {
        (
            resp.title.unwrap_or_default(),
            resp.text
                .unwrap_or_else(|| String::from_utf8_lossy(&resp.body).into_owned()),
            0,
            Vec::new(),
        )
    };

    if is_html && entry.depth < ctx.config.max_depth && !raw_links.is_empty() {
        let (links, offsite) = filter_links(raw_links, &ctx.config.allowed_domains);
        if offsite > 0 {
            ctx.metrics
                .offsite_filtered
                .fetch_add(offsite as u64, Ordering::Relaxed);
        }
        if !links.is_empty() {
            let next_depth = entry.depth + 1;
            let batch = links.into_iter().map(|u| (u, next_depth, 0_usize, false));
            if let Ok((_, dups)) = ctx.frontier.enqueue_batch(batch).await {
                ctx.metrics
                    .duplicates_filtered
                    .fetch_add(dups as u64, Ordering::Relaxed);
            }
        }
    }

    let should_export = ctx
        .frontier
        .finish_entry(&entry.idempotency_key, true)
        .await
        .unwrap_or(false);
    if !should_export {
        ctx.metrics
            .items_skipped_idempotent
            .fetch_add(1, Ordering::Relaxed);
        return;
    }

    let fetched_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let item = CrawlItem {
        url: resp.url,
        canonical_url: entry.canonical_url.clone(),
        idempotency_key: url_hash_hex(&entry.idempotency_key),
        status,
        depth: entry.depth,
        title,
        content,
        links_count,
        fetched_at_ms,
    };
    let _ = ctx.export_tx.send(item).await;
}

async fn handle_fetch_error(
    ctx: &CrawlContext,
    entry: &FrontierEntry,
    domain: &str,
    robots_floor: Duration,
    latency: Duration,
    err: BeastError,
) {
    match err {
        BeastError::Blocked { status, .. } => {
            let code = status.unwrap_or(429);
            record_blocked_error(ctx, entry, domain, robots_floor, latency, code).await;
        }
        BeastError::NonPublicAddress(_) | BeastError::InvalidUrl(_) => {
            ctx.metrics.blocked_requests.fetch_add(1, Ordering::Relaxed);
        }
        BeastError::HttpStatus(code) if matches!(code, 429 | 500 | 502 | 503 | 504) => {
            record_blocked_error(ctx, entry, domain, robots_floor, latency, code).await;
        }
        BeastError::HttpStatus(code) => {
            ctx.metrics.pages_crawled.fetch_add(1, Ordering::Relaxed);
            ctx.metrics.record_status(code).await;
        }
        _ => {
            ctx.metrics.failed_requests.fetch_add(1, Ordering::Relaxed);
        }
    }
    let _ = ctx
        .frontier
        .finish_entry(&entry.idempotency_key, false)
        .await;
}

async fn record_blocked_error(
    ctx: &CrawlContext,
    entry: &FrontierEntry,
    domain: &str,
    robots_floor: Duration,
    latency: Duration,
    code: u16,
) {
    ctx.throttle
        .record(domain, latency, code, true, None, robots_floor)
        .await;
    ctx.metrics.pages_crawled.fetch_add(1, Ordering::Relaxed);
    ctx.metrics.blocked_requests.fetch_add(1, Ordering::Relaxed);
    ctx.metrics.record_status(code).await;
    maybe_requeue_blocked(ctx, entry).await;
}

async fn maybe_requeue_blocked(ctx: &CrawlContext, entry: &FrontierEntry) {
    if entry.retry_count < ctx.config.max_blocked_retries
        && !ctx.pause_requested.load(Ordering::Acquire)
    {
        let _ = ctx
            .frontier
            .enqueue_batch([(entry.url.clone(), entry.depth, entry.retry_count + 1, true)])
            .await;
    }
}

#[derive(Default)]
pub(crate) struct AtomicStats {
    pub(crate) pages_crawled: AtomicU64,
    pub(crate) items_skipped_idempotent: AtomicU64,
    pub(crate) failed_requests: AtomicU64,
    pub(crate) blocked_requests: AtomicU64,
    pub(crate) robots_disallowed: AtomicU64,
    pub(crate) offsite_filtered: AtomicU64,
    pub(crate) duplicates_filtered: AtomicU64,
    pub(crate) response_bytes: AtomicU64,
    status_counts: Mutex<BTreeMap<u16, u64>>,
}

impl AtomicStats {
    async fn record_status(&self, status: u16) {
        let mut guard = self.status_counts.lock().await;
        *guard.entry(status).or_insert(0) += 1;
    }

    pub(crate) fn snapshot(
        &self,
        items_exported: u64,
        elapsed_ms: u64,
        paused: bool,
        resumed_from_checkpoint: bool,
    ) -> CrawlStats {
        let status_counts = self
            .status_counts
            .try_lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        CrawlStats {
            pages_crawled: self.pages_crawled.load(Ordering::Relaxed),
            items_exported,
            items_skipped_idempotent: self.items_skipped_idempotent.load(Ordering::Relaxed),
            failed_requests: self.failed_requests.load(Ordering::Relaxed),
            blocked_requests: self.blocked_requests.load(Ordering::Relaxed),
            robots_disallowed: self.robots_disallowed.load(Ordering::Relaxed),
            offsite_filtered: self.offsite_filtered.load(Ordering::Relaxed),
            duplicates_filtered: self.duplicates_filtered.load(Ordering::Relaxed),
            response_bytes: self.response_bytes.load(Ordering::Relaxed),
            elapsed_ms,
            paused,
            resumed_from_checkpoint,
            status_counts,
            autothrottle_delays_ms: BTreeMap::new(),
        }
    }
}

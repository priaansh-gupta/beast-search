//! Bounded concurrent [`Spider`] orchestrator connecting frontier, AutoThrottle,
//! `robots.txt` compliance, extraction, and streaming disk export.

use std::{
    collections::HashMap,
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use bs_core::{
    error::Result,
    traits::{Extractor, Fetcher},
};
use tokio::{
    sync::{Mutex, Notify},
    task::JoinSet,
    time::Instant,
};

use crate::{
    export::ExportHandle,
    frontier::Frontier,
    links::ScratchPool,
    robots::RobotsCache,
    throttle::AutoThrottle,
    types::{CrawlStats, SpiderConfig},
    worker::{AtomicStats, CrawlContext, process_entry},
};

/// Bounded concurrent web crawler and spider.
///
/// Coordinates a capped `VecDeque` + optional `redb` frontier, per-domain
/// [`AutoThrottle`], optional `robots.txt` enforcement, reusable extraction
/// scratch buffers, and bounded `mpsc` disk streaming so memory remains under
/// the `< 100 MB` budget.
pub struct Spider {
    config: SpiderConfig,
    fetcher: Arc<dyn Fetcher>,
    extractor: Arc<dyn Extractor>,
    pause_requested: Arc<AtomicBool>,
    force_stop: Arc<AtomicBool>,
    pause_notify: Arc<Notify>,
}

impl Spider {
    /// Creates a new [`Spider`] with `config`, `fetcher`, and `extractor`.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::sync::Arc;
    /// use bs_core::BeastFetcher;
    /// use bs_crawl::{Spider, SpiderConfig};
    /// use bs_extract::BeastExtractor;
    ///
    /// # async fn demo() -> bs_core::Result<()> {
    /// let config = SpiderConfig::for_url("https://example.com/");
    /// let fetcher = Arc::new(BeastFetcher::new()?);
    /// let extractor = Arc::new(BeastExtractor::new());
    /// let spider = Spider::new(config, fetcher, extractor);
    /// let stats = spider.run().await?;
    /// println!("exported {} items", stats.items_exported);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn new(
        config: SpiderConfig,
        fetcher: Arc<dyn Fetcher>,
        extractor: Arc<dyn Extractor>,
    ) -> Self {
        Self {
            config,
            fetcher,
            extractor,
            pause_requested: Arc::new(AtomicBool::new(false)),
            force_stop: Arc::new(AtomicBool::new(false)),
            pause_notify: Arc::new(Notify::new()),
        }
    }

    /// Returns a reference to the [`SpiderConfig`].
    #[must_use]
    pub const fn config(&self) -> &SpiderConfig {
        &self.config
    }

    /// Requests a graceful pause of an active crawl (or force-stop on a second call).
    pub fn request_pause(&self) {
        if self.pause_requested.swap(true, Ordering::AcqRel) {
            self.force_stop.store(true, Ordering::Release);
        }
        self.pause_notify.notify_waiters();
    }

    /// Runs the crawl to completion or until `Ctrl+C` (`SIGINT`) triggers a graceful pause.
    ///
    /// # Errors
    ///
    /// Returns [`bs_core::BeastError::Config`] if `config` is invalid or I/O/`redb`
    /// errors if checkpointing or disk export fails.
    pub async fn run(&self) -> Result<CrawlStats> {
        let pause_req = Arc::clone(&self.pause_requested);
        let force = Arc::clone(&self.force_stop);
        let notify = Arc::clone(&self.pause_notify);

        let sig_handle = tokio::spawn(async move {
            while tokio::signal::ctrl_c().await.is_ok() {
                if pause_req.swap(true, Ordering::AcqRel) {
                    force.store(true, Ordering::Release);
                }
                notify.notify_waiters();
                if force.load(Ordering::Acquire) {
                    break;
                }
            }
        });

        let result = self.run_internal().await;
        sig_handle.abort();
        result
    }

    /// Runs the crawl until completion or until `shutdown` resolves, triggering a graceful pause.
    ///
    /// Useful for deterministic pause/resume orchestration in tests and embedded callers.
    pub async fn run_until<F>(&self, shutdown: F) -> Result<CrawlStats>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let pause_req = Arc::clone(&self.pause_requested);
        let notify = Arc::clone(&self.pause_notify);
        let shutdown_task = tokio::spawn(async move {
            shutdown.await;
            pause_req.store(true, Ordering::Release);
            notify.notify_waiters();
        });

        let result = self.run_internal().await;
        shutdown_task.abort();
        result
    }

    async fn run_internal(&self) -> Result<CrawlStats> {
        self.config.validate()?;
        self.pause_requested.store(false, Ordering::Release);
        self.force_stop.store(false, Ordering::Release);
        let started = Instant::now();

        let frontier = Arc::new(Frontier::open(
            self.config.max_in_memory_urls,
            self.config.keep_fragments,
            self.config.crawldir.as_deref(),
        )?);
        let resumed = frontier.resumed();

        let exporter = ExportHandle::spawn(
            self.config.output_path.clone(),
            self.config.format,
            self.config.export_channel_capacity,
            resumed,
        )?;
        let export_tx = exporter.sender();

        let throttle = Arc::new(AutoThrottle::new(
            self.config.autothrottle_enabled,
            Duration::from_millis(self.config.autothrottle_start_delay_ms),
            Duration::from_millis(self.config.autothrottle_max_delay_ms),
            Duration::from_millis(self.config.download_delay_ms),
            self.config.autothrottle_target_concurrency,
            self.config.autothrottle_block_backoff,
        ));

        let robots = self.config.robots_txt_obey.then(|| {
            Arc::new(RobotsCache::new(
                Arc::clone(&self.fetcher),
                self.config.user_agent.clone(),
                self.config.impersonate,
            ))
        });

        let metrics = Arc::new(AtomicStats::default());
        if !resumed {
            let seeds = self
                .config
                .start_urls
                .iter()
                .cloned()
                .map(|u| (u, 0_usize, 0_usize, false));
            let (_, dups) = frontier.enqueue_batch(seeds).await?;
            metrics
                .duplicates_filtered
                .fetch_add(dups as u64, Ordering::Relaxed);
        }

        let ctx = Arc::new(CrawlContext {
            config: self.config.clone(),
            fetcher: Arc::clone(&self.fetcher),
            extractor: Arc::clone(&self.extractor),
            frontier: Arc::clone(&frontier),
            throttle: Arc::clone(&throttle),
            robots,
            export_tx,
            domain_semaphores: Mutex::new(HashMap::new()),
            scratch_pool: ScratchPool::new(self.config.concurrent_requests),
            metrics: Arc::clone(&metrics),
            pause_requested: Arc::clone(&self.pause_requested),
            pages_reserved: AtomicUsize::new(0),
        });

        self.drive_workers(&ctx).await?;

        let paused = self.pause_requested.load(Ordering::Acquire);
        drop(ctx);
        let exported_count = exporter.finish().await?;
        frontier.checkpoint(!paused).await?;

        let mut stats = metrics.snapshot(
            exported_count,
            started.elapsed().as_millis() as u64,
            paused,
            resumed,
        );
        stats.autothrottle_delays_ms = throttle.snapshot_delays_ms().await;
        Ok(stats)
    }

    async fn drive_workers(&self, ctx: &Arc<CrawlContext>) -> Result<()> {
        let mut join_set = JoinSet::new();

        loop {
            while let Some(res) = join_set.try_join_next() {
                let _ = res;
            }

            if self.force_stop.load(Ordering::Acquire) {
                join_set.abort_all();
                while join_set.join_next().await.is_some() {}
                break;
            }

            if self.pause_requested.load(Ordering::Acquire) {
                if join_set.is_empty() {
                    break;
                }
                tokio::select! {
                    _ = join_set.join_next() => {}
                    _ = self.pause_notify.notified() => {}
                }
                continue;
            }

            while join_set.len() < self.config.concurrent_requests {
                if ctx.pages_reserved.load(Ordering::Acquire) >= self.config.max_pages {
                    break;
                }
                let Some(entry) = ctx.frontier.pop_next().await? else {
                    break;
                };
                if ctx.pages_reserved.fetch_add(1, Ordering::AcqRel) >= self.config.max_pages {
                    ctx.pages_reserved.fetch_sub(1, Ordering::AcqRel);
                    let _ = ctx
                        .frontier
                        .finish_entry(&entry.idempotency_key, false)
                        .await;
                    break;
                }
                let task_ctx = Arc::clone(ctx);
                join_set.spawn(async move {
                    process_entry(task_ctx, entry).await;
                });
            }

            if join_set.is_empty() {
                if ctx.pages_reserved.load(Ordering::Acquire) >= self.config.max_pages
                    || ctx.frontier.is_empty().await?
                {
                    break;
                }
                continue;
            }

            tokio::select! {
                _ = join_set.join_next() => {}
                _ = self.pause_notify.notified() => {}
            }
        }
        Ok(())
    }
}

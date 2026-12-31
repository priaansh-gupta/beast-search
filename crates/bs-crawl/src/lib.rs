#![forbid(unsafe_code)]
//! Bounded-memory async web crawler and spider for Beast Search.
//!
//! Provides [`Spider`] with:
//! - Capped in-memory `VecDeque` frontier (`max_in_memory_urls = 5000`) plus
//!   optional `redb` ACID disk spill & idempotent checkpointing (`crawldir`).
//! - Per-domain [`throttle::AutoThrottle`] and `TokenBucket` pacing with
//!   exponential backoff on `429`/`503`/bot-block signals and `Retry-After`.
//! - Optional RFC 9309 `robots.txt` compliance (`robots_txt_obey`).
//! - Bounded `tokio::sync::mpsc` streaming export to JSONL, CSV, or Markdown.
//!
//! # Examples
//!
//! ```no_run
//! use std::sync::Arc;
//! use bs_core::BeastFetcher;
//! use bs_crawl::{CrawlFormat, Spider, SpiderConfig};
//! use bs_extract::BeastExtractor;
//!
//! # async fn run_crawl() -> bs_core::Result<()> {
//! let mut config = SpiderConfig::for_url("https://example.com/");
//! config.max_depth = 2;
//! config.max_pages = 500;
//! config.format = CrawlFormat::Jsonl;
//! config.output_path = Some("corpus.jsonl".into());
//!
//! let spider = Spider::new(
//!     config,
//!     Arc::new(BeastFetcher::new()?),
//!     Arc::new(BeastExtractor::new()),
//! );
//! let stats = spider.run().await?;
//! assert!(stats.pages_crawled <= 500);
//! # Ok(())
//! # }
//! ```

pub mod clearurls;
pub mod discover;
pub mod drill;
pub mod export;
pub mod frontier;
mod frontier_store;
mod links;
pub mod map;
pub mod robots;
pub mod simhash;
pub mod spider;
pub mod throttle;
pub mod types;
mod worker;

pub use clearurls::{ClearUrlsRuleset, ClearUrlsStats, MAX_RULESET_BYTES};
pub use discover::{FormEndpoint, is_spa_shell, mine_form_endpoints, mine_js_endpoints};
pub use frontier::FrontierPeekStats;
pub use links::{detect_pagination_links, is_pagination_control};
pub use map::{MapConfig, MapResult, SiteDiscovery, discover_site, map_site, probe_agents_md};
pub use simhash::{
    DEFAULT_SIMHASH_HAMMING_THRESHOLD, SimHashFilter, hamming_distance, is_near_duplicate,
    simhash64,
};
pub use spider::Spider;
pub use throttle::{SoftBlockReason, detect_soft_429};
pub use types::{
    CrawlFormat, CrawlItem, CrawlStats, DEFAULT_EXPORT_CHANNEL_CAPACITY,
    DEFAULT_MAX_IN_MEMORY_URLS, SpiderConfig,
};

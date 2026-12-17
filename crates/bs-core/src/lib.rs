#![forbid(unsafe_code)]
//! Core traits, error types, SSRF guard, and stealth HTTP client for Beast Search.

pub mod builder;
pub mod coalesce;
pub mod error;
pub mod fallback;
pub mod fetcher;
pub mod http_util;
pub mod md_sanitize;
pub mod profiles;
pub mod ratelimit;
pub mod resolver;
pub mod ssrf;
pub mod traits;

pub use builder::BeastFetcherBuilder;
pub use coalesce::{CoalesceKey, Coalescer};
pub use error::{BeastError, Result};
pub use fallback::{FallbackAgent, ProxyRotator, detect_bot_check, is_refusal_status};
pub use fetcher::BeastFetcher;
pub use ratelimit::{HostRateLimiter, TokenBucket};
pub use resolver::{DnsLookup, PinnedResolver, SystemDnsLookup};
pub use ssrf::{ValidatedUrl, is_public_ip, parse_ip_str, validate_url};
pub use traits::{
    ChallengeOutcome, ChallengeRequest, ChallengeSolver, ExtractFormat, ExtractOptions,
    ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher, HttpMethod, ImpersonateProfile,
    PruneMode, SearchHit, SearchInfobox, SearchProvider, SearchResult,
};

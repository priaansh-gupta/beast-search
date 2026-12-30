#![forbid(unsafe_code)]
//! Core traits, error types, SSRF guard, and stealth HTTP client for Beast Search.

/// Default `User-Agent` header value derived from the crate version.
pub const USER_AGENT: &str = concat!("beast-search/", env!("CARGO_PKG_VERSION"));

pub mod auth;
pub mod builder;
pub mod cache;
pub mod coalesce;
pub mod compact;
pub mod download_verify;
pub mod error;
pub mod error_envelope;
pub mod fallback;
pub mod fetcher;
pub mod fs_atomic;
pub mod http_util;
pub mod local_runtime;
pub mod md_sanitize;
pub mod overlay;
pub mod packs;
pub mod paths;
pub mod profiles;
pub mod ratelimit;
pub mod resolver;
pub mod ssrf;
pub mod store;
pub mod traits;
pub mod url_norm;

pub use builder::BeastFetcherBuilder;
pub use cache::{FileCache, TtlLruCache};
pub use coalesce::{CoalesceKey, Coalescer};
pub use compact::{
    CompactOptions, compact_delimit_untrusted, compact_output, delimit_untrusted, estimate_tokens,
    neutralize_delimiter, strip_markdown_to_text, truncate_chars, truncate_fence_safe,
    truncate_with_ellipsis,
};
pub use download_verify::{
    DownloadOutcome, DownloadSpec, DownloadStatus, DownloadVerifyError, FetchLockGuard,
    download_and_verify, sha256_hex,
};
pub use error::{BeastError, Result};
pub use fallback::{FallbackAgent, ProxyRotator, detect_bot_check, is_refusal_status};
pub use fetcher::BeastFetcher;
pub use ratelimit::{HostRateLimiter, MAX_CONCURRENT_PER_HOST, TokenBucket};
pub use resolver::{DnsLookup, PinnedResolver, SystemDnsLookup};
pub use ssrf::{
    ValidatedUrl, is_public_ip, parse_ip_str, resolve_and_validate_redirect,
    validate_public_http_url, validate_url,
};
pub use traits::{
    ChallengeOutcome, ChallengeRequest, ChallengeSolver, ExtractFormat, ExtractOptions,
    ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher, HttpMethod, ImpersonateProfile,
    PruneMode, SearchHit, SearchInfobox, SearchProvider, SearchResult,
};
pub use url_norm::{canonicalize_url, host_key, normalize_url_strip_tracking, same_host};

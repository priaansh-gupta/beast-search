#![forbid(unsafe_code)]
//! Builder for configuring [`BeastFetcher`](crate::BeastFetcher) dependencies.

use std::sync::Arc;

use crate::{
    coalesce::Coalescer,
    error::{BeastError, Result},
    fallback::ProxyRotator,
    fetcher::BeastFetcher,
    ratelimit::HostRateLimiter,
    resolver::PinnedResolver,
    traits::{ChallengeSolver, Extractor},
};

/// Builder for configuring [`BeastFetcher`] with optional challenge solver, extractor,
/// proxy rotator, rate limiter, and custom SSRF resolver.
#[derive(Default)]
pub struct BeastFetcherBuilder {
    resolver: Option<Arc<PinnedResolver>>,
    challenge_solver: Option<Arc<dyn ChallengeSolver>>,
    extractor: Option<Arc<dyn Extractor>>,
    proxy_rotator: Option<Arc<ProxyRotator>>,
    rate_limiter: Option<Arc<HostRateLimiter>>,
    coalescing: bool,
}

impl BeastFetcherBuilder {
    /// Creates a new builder with default settings (`coalescing = true`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            coalescing: true,
            ..Self::default()
        }
    }

    /// Overrides the [`PinnedResolver`] (e.g. for offline test DNS/IP injection).
    #[must_use]
    pub fn resolver(mut self, resolver: Arc<PinnedResolver>) -> Self {
        self.resolver = Some(resolver);
        self
    }

    /// Injects an offline [`ChallengeSolver`] for scripted empty bot-check pages.
    #[must_use]
    pub fn challenge_solver(mut self, solver: Arc<dyn ChallengeSolver>) -> Self {
        self.challenge_solver = Some(solver);
        self
    }

    /// Injects an HTML [`Extractor`] for Markdown/text extraction and link counting.
    #[must_use]
    pub fn extractor(mut self, extractor: Arc<dyn Extractor>) -> Self {
        self.extractor = Some(extractor);
        self
    }

    /// Attaches a [`ProxyRotator`] used when [`crate::FetchRequest::proxy`] is `None`.
    #[must_use]
    pub fn proxy_rotator(mut self, rotator: Arc<ProxyRotator>) -> Self {
        self.proxy_rotator = Some(rotator);
        self
    }

    /// Attaches a per-host [`HostRateLimiter`].
    #[must_use]
    pub fn rate_limiter(mut self, limiter: Arc<HostRateLimiter>) -> Self {
        self.rate_limiter = Some(limiter);
        self
    }

    /// Enables or disables singleflight request coalescing (enabled by default).
    #[must_use]
    pub fn coalescing(mut self, enabled: bool) -> Self {
        self.coalescing = enabled;
        self
    }

    /// Builds the configured [`BeastFetcher`].
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Transport`] if the underlying `wreq::Client` fails to build.
    pub fn build(self) -> Result<BeastFetcher> {
        let resolver = self
            .resolver
            .unwrap_or_else(|| Arc::new(PinnedResolver::new()));
        let client = wreq::Client::builder()
            .no_proxy()
            .redirect(wreq::redirect::Policy::none())
            .dns_resolver(Arc::clone(&resolver))
            .gzip(true)
            .brotli(true)
            .deflate(true)
            .zstd(true)
            .build()
            .map_err(|err| BeastError::Transport(err.to_string()))?;

        Ok(BeastFetcher::from_parts(
            client,
            resolver,
            self.challenge_solver,
            self.extractor,
            self.proxy_rotator,
            self.rate_limiter,
            Arc::new(Coalescer::new()),
            self.coalescing,
        ))
    }
}

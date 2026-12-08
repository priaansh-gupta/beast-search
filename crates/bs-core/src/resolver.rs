#![forbid(unsafe_code)]
//! IPv4-first DNS resolution and IP-pinning [`wreq::dns::Resolve`] implementation.

use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{Arc, RwLock},
};

use async_trait::async_trait;
use url::Url;
use wreq::dns::{Addrs, Name, Resolve, Resolving};

use crate::{
    error::{BeastError, Result},
    ssrf::{self, ValidatedUrl},
};

/// Async host-to-socket-address lookup abstraction (dependency-injected for tests).
#[async_trait]
pub trait DnsLookup: Send + Sync {
    /// Resolves `(host, port)` into socket addresses.
    async fn lookup(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>>;
}

/// Default system DNS lookup powered by [`tokio::net::lookup_host`].
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemDnsLookup;

#[async_trait]
impl DnsLookup for SystemDnsLookup {
    async fn lookup(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>> {
        let mut addrs: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
            .await
            .map_err(|err| BeastError::DnsResolutionFailed {
                host: host.to_string(),
                reason: err.to_string(),
            })?
            .collect();
        // Prefer IPv4 because many containers and hosts lack an IPv6 route.
        addrs.sort_by_key(|addr| addr.is_ipv6());
        Ok(addrs)
    }
}

/// Custom [`wreq::dns::Resolve`] that pins pre-verified public socket addresses so
/// BoringSSL / `wreq` never performs an unverified secondary DNS resolution.
///
/// # Examples
///
/// ```
/// use bs_core::resolver::PinnedResolver;
///
/// let resolver = PinnedResolver::new();
/// assert!(resolver.pinned_addrs("example.com").is_none());
/// ```
#[derive(Clone)]
pub struct PinnedResolver {
    pins: Arc<RwLock<HashMap<String, Vec<SocketAddr>>>>,
    proxy_hosts: Arc<RwLock<HashMap<String, Vec<SocketAddr>>>>,
    lookup: Arc<dyn DnsLookup>,
    ip_validator: Arc<dyn Fn(IpAddr) -> bool + Send + Sync>,
}

impl Default for PinnedResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl PinnedResolver {
    /// Creates a production [`PinnedResolver`] backed by [`SystemDnsLookup`] and
    /// [`ssrf::is_public_ip`].
    #[must_use]
    pub fn new() -> Self {
        Self::with_policy(Arc::new(SystemDnsLookup), Arc::new(ssrf::is_public_ip))
    }

    /// Creates a [`PinnedResolver`] with custom DNS lookup and IP validation policy.
    #[must_use]
    pub fn with_policy(
        lookup: Arc<dyn DnsLookup>,
        ip_validator: Arc<dyn Fn(IpAddr) -> bool + Send + Sync>,
    ) -> Self {
        Self {
            pins: Arc::new(RwLock::new(HashMap::new())),
            proxy_hosts: Arc::new(RwLock::new(HashMap::new())),
            lookup,
            ip_validator,
        }
    }

    /// Validates `raw_url` against SSRF rules, resolves any domain name IPv4-first,
    /// verifies every returned IP against the policy, and pins the resulting addresses.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::InvalidUrl`], [`BeastError::NonPublicAddress`], or
    /// [`BeastError::DnsResolutionFailed`].
    pub async fn validate_and_pin(&self, raw_url: &str) -> Result<(ValidatedUrl, Vec<SocketAddr>)> {
        let validated = ssrf::validate_url_with(raw_url, &*self.ip_validator)?;
        if let Some(ip) = validated.literal_ip {
            let addrs = vec![SocketAddr::new(ip, validated.port)];
            return Ok((validated, addrs));
        }

        let mut addrs = self.lookup.lookup(&validated.host, validated.port).await?;
        if addrs.is_empty() {
            return Err(BeastError::DnsResolutionFailed {
                host: validated.host,
                reason: "no addresses returned".to_string(),
            });
        }

        for addr in &addrs {
            if !(self.ip_validator)(addr.ip()) {
                return Err(BeastError::NonPublicAddress(validated.host));
            }
        }

        addrs.sort_by_key(|addr| addr.is_ipv6());
        dedup_preserve_order(&mut addrs);

        if let Ok(mut guard) = self.pins.write() {
            if guard.len() > 4096 {
                guard.clear();
            }
            guard.insert(validated.host.clone(), addrs.clone());
        }

        Ok((validated, addrs))
    }

    /// Resolves and registers an explicitly configured proxy hostname so `wreq` can
    /// connect to the proxy without falling back to unpinned system DNS.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Config`] if `proxy_url` is malformed, or
    /// [`BeastError::DnsResolutionFailed`] if the proxy hostname fails to resolve.
    pub async fn register_proxy_url(&self, proxy_url: &str) -> Result<()> {
        let parsed = Url::parse(proxy_url.trim())
            .map_err(|err| BeastError::Config(format!("invalid proxy URL {proxy_url}: {err}")))?;
        let Some(url::Host::Domain(domain)) = parsed.host() else {
            return Ok(());
        };
        let port = parsed.port_or_known_default().unwrap_or(1080);
        let host = domain.trim_end_matches('.').to_ascii_lowercase();
        let addrs = self.lookup.lookup(&host, port).await?;
        if addrs.is_empty() {
            return Err(BeastError::DnsResolutionFailed {
                host,
                reason: "proxy host resolved to no addresses".to_string(),
            });
        }
        if let Ok(mut guard) = self.proxy_hosts.write() {
            if guard.len() > 256 {
                guard.clear();
            }
            guard.insert(host, addrs);
        }
        Ok(())
    }

    /// Returns the currently pinned socket addresses for `host`, if any.
    #[must_use]
    pub fn pinned_addrs(&self, host: &str) -> Option<Vec<SocketAddr>> {
        let key = host.trim_end_matches('.').to_ascii_lowercase();
        self.pins
            .read()
            .ok()
            .and_then(|guard| guard.get(&key).cloned())
    }
}

impl Resolve for PinnedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let key = name.as_str().trim_end_matches('.').to_ascii_lowercase();

        let pinned = self
            .pins
            .read()
            .ok()
            .and_then(|guard| guard.get(&key).cloned())
            .or_else(|| {
                self.proxy_hosts
                    .read()
                    .ok()
                    .and_then(|guard| guard.get(&key).cloned())
            });

        match pinned {
            Some(addrs) if !addrs.is_empty() => {
                let iter: Addrs = Box::new(addrs.into_iter());
                Box::pin(std::future::ready(Ok(iter)))
            }
            _ => {
                let err: Box<dyn std::error::Error + Send + Sync> =
                    format!("host `{key}` is not pinned by SSRF guard").into();
                Box::pin(std::future::ready(Err(err)))
            }
        }
    }
}

fn dedup_preserve_order(addrs: &mut Vec<SocketAddr>) {
    let mut unique = Vec::with_capacity(addrs.len());
    for addr in addrs.drain(..) {
        if !unique.contains(&addr) {
            unique.push(addr);
        }
    }
    *addrs = unique;
}

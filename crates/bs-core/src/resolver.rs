#![forbid(unsafe_code)]
//! IPv4-first DNS resolution and IP-pinning [`wreq::dns::Resolve`] implementation.

use std::{
    collections::{HashMap, VecDeque},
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

const MAX_PIN_ENTRIES: usize = 4096;
const MAX_PROXY_HOST_ENTRIES: usize = 256;

#[derive(Default)]
struct BoundedPinMap {
    map: HashMap<String, Vec<SocketAddr>>,
    order: VecDeque<String>,
}

impl BoundedPinMap {
    fn get(&self, key: &str) -> Option<Vec<SocketAddr>> {
        self.map.get(key).cloned()
    }

    fn insert(&mut self, key: String, addrs: Vec<SocketAddr>, cap: usize) {
        if self.map.contains_key(&key) {
            if let Some(pos) = self.order.iter().position(|k| k == &key) {
                self.order.remove(pos);
            }
            self.order.push_back(key.clone());
            self.map.insert(key, addrs);
            return;
        }
        while self.map.len() >= cap {
            if let Some(oldest) = self.order.pop_front() {
                self.map.remove(&oldest);
            } else {
                break;
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, addrs);
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.map.len()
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
    pins: Arc<RwLock<BoundedPinMap>>,
    proxy_hosts: Arc<RwLock<BoundedPinMap>>,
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
            pins: Arc::new(RwLock::new(BoundedPinMap::default())),
            proxy_hosts: Arc::new(RwLock::new(BoundedPinMap::default())),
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
            guard.insert(validated.host.clone(), addrs.clone(), MAX_PIN_ENTRIES);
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
        let parsed = Url::parse(proxy_url.trim()).map_err(|err| {
            BeastError::Config(format!(
                "invalid proxy URL {}: {err}",
                ssrf::redact_url(proxy_url)
            ))
        })?;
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
            guard.insert(host, addrs, MAX_PROXY_HOST_ENTRIES);
        }
        Ok(())
    }

    /// Returns the currently pinned socket addresses for `host`, if any.
    #[must_use]
    pub fn pinned_addrs(&self, host: &str) -> Option<Vec<SocketAddr>> {
        let key = host.trim_end_matches('.').to_ascii_lowercase();
        self.pins.read().ok().and_then(|guard| guard.get(&key))
    }
}

impl Resolve for PinnedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let key = name.as_str().trim_end_matches('.').to_ascii_lowercase();

        let pinned = self
            .pins
            .read()
            .ok()
            .and_then(|guard| guard.get(&key))
            .or_else(|| {
                self.proxy_hosts
                    .read()
                    .ok()
                    .and_then(|guard| guard.get(&key))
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

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;

    #[test]
    fn bounded_pin_map_evicts_oldest_without_wiping_hot_pins() {
        let mut cache = BoundedPinMap::default();
        let addr = vec![SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)),
            443,
        )];
        for i in 0..MAX_PIN_ENTRIES {
            cache.insert(format!("host-{i}.example"), addr.clone(), MAX_PIN_ENTRIES);
        }
        assert_eq!(cache.len(), MAX_PIN_ENTRIES);

        // Refresh host-0 so it is no longer the oldest entry.
        cache.insert("host-0.example".to_string(), addr.clone(), MAX_PIN_ENTRIES);
        // Insert a new host past the cap -> host-1.example should be evicted, not host-0.
        cache.insert("overflow.example".to_string(), addr, MAX_PIN_ENTRIES);

        assert_eq!(cache.len(), MAX_PIN_ENTRIES);
        assert!(cache.get("host-0.example").is_some());
        assert!(cache.get("host-1.example").is_none());
        assert!(cache.get("overflow.example").is_some());
    }
}

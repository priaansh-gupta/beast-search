#![forbid(unsafe_code)]
//! SSRF guard: URL validation, public IP verification, and redirect URL resolution.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

use crate::error::{BeastError, Result};

/// Parsed and SSRF-validated `http`/`https` URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedUrl {
    /// Parsed canonical URL.
    pub url: Url,
    /// Hostname (without IPv6 brackets) or IP literal string.
    pub host: String,
    /// Target TCP port (explicit or scheme default `80`/`443`).
    pub port: u16,
    /// Parsed literal IP if the URL host is an IPv4/IPv6 address literal.
    pub literal_ip: Option<IpAddr>,
}

impl ValidatedUrl {
    /// Returns the normalized URL string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.url.as_str()
    }

    /// Returns `true` if `other` shares the same `(scheme, host, port)` origin.
    #[must_use]
    pub fn same_origin(&self, other: &Self) -> bool {
        self.url.scheme() == other.url.scheme()
            && self.host == other.host
            && self.port == other.port
    }
}

/// Returns `true` if `ip` is a globally routable, non-multicast public address.
///
/// Rejects loopback, RFC 1918 private, link-local, CGNAT (`100.64.0.0/10`), multicast,
/// unspecified, documentation, benchmarking, reserved ranges, IPv4-mapped IPv6
/// (`::ffff:x.x.x.x`), NAT64 (`64:ff9b::/96`), 6to4 (`2002::/16` when embedding
/// non-public IPv4), ULA (`fc00::/7`), and non-global IPv6 prefixes.
///
/// # Examples
///
/// ```
/// use std::net::IpAddr;
/// use bs_core::ssrf::is_public_ip;
///
/// assert!(is_public_ip("93.184.215.14".parse::<IpAddr>().unwrap()));
/// assert!(is_public_ip("::ffff:8.8.8.8".parse::<IpAddr>().unwrap()));
/// assert!(is_public_ip("64:ff9b::808:808".parse::<IpAddr>().unwrap()));
/// assert!(!is_public_ip("127.0.0.1".parse::<IpAddr>().unwrap()));
/// assert!(!is_public_ip("::ffff:127.0.0.1".parse::<IpAddr>().unwrap()));
/// assert!(!is_public_ip("64:ff9b::7f00:1".parse::<IpAddr>().unwrap()));
/// ```
#[must_use]
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_ipv4(v4),
        IpAddr::V6(v6) => is_public_ipv6(v6),
    }
}

const fn is_public_ipv4(v4: Ipv4Addr) -> bool {
    let o = v4.octets();
    // 0.0.0.0/8 ("this network" / unspecified)
    if o[0] == 0 {
        return false;
    }
    // 10.0.0.0/8 (RFC 1918)
    if o[0] == 10 {
        return false;
    }
    // 100.64.0.0/10 (RFC 6598 CGNAT)
    if o[0] == 100 && (o[1] & 0b1100_0000) == 64 {
        return false;
    }
    // 127.0.0.0/8 (loopback)
    if o[0] == 127 {
        return false;
    }
    // 169.254.0.0/16 (link-local & cloud metadata)
    if o[0] == 169 && o[1] == 254 {
        return false;
    }
    // 172.16.0.0/12 (RFC 1918)
    if o[0] == 172 && o[1] >= 16 && o[1] <= 31 {
        return false;
    }
    // 192.0.0.0/24 (IETF protocol assignments) & 192.0.2.0/24 (TEST-NET-1)
    if o[0] == 192 && o[1] == 0 && (o[2] == 0 || o[2] == 2) {
        return false;
    }
    // 192.88.99.0/24 (deprecated 6to4 relay anycast)
    if o[0] == 192 && o[1] == 88 && o[2] == 99 {
        return false;
    }
    // 192.168.0.0/16 (RFC 1918)
    if o[0] == 192 && o[1] == 168 {
        return false;
    }
    // 198.18.0.0/15 (benchmarking)
    if o[0] == 198 && (o[1] == 18 || o[1] == 19) {
        return false;
    }
    // 198.51.100.0/24 (TEST-NET-2)
    if o[0] == 198 && o[1] == 51 && o[2] == 100 {
        return false;
    }
    // 203.0.113.0/24 (TEST-NET-3)
    if o[0] == 203 && o[1] == 0 && o[2] == 113 {
        return false;
    }
    // 224.0.0.0/4 (multicast) and 240.0.0.0/4 (reserved / broadcast)
    if o[0] >= 224 {
        return false;
    }
    true
}

fn is_public_ipv6(v6: Ipv6Addr) -> bool {
    if let Some(v4) = v6.to_ipv4_mapped() {
        return is_public_ipv4(v4);
    }

    let s = v6.segments();

    // NAT64 well-known prefix 64:ff9b::/96 embeds an IPv4 address in the low 32 bits.
    if s[0] == 0x0064 && s[1] == 0xff9b && s[2] == 0 && s[3] == 0 && s[4] == 0 && s[5] == 0 {
        let v4 = Ipv4Addr::from(((s[6] as u32) << 16) | (s[7] as u32));
        return is_public_ipv4(v4);
    }

    // NAT64 local-use 64:ff9b:1::/48.
    if s[0] == 0x0064 && s[1] == 0xff9b && s[2] == 0x0001 {
        return false;
    }

    // ::/96 (unspecified ::, loopback ::1, and deprecated IPv4-compatible addresses).
    if s[0] == 0 && s[1] == 0 && s[2] == 0 && s[3] == 0 && s[4] == 0 && s[5] == 0 {
        return false;
    }

    // 100::/64 (discard-only).
    if s[0] == 0x0100 && s[1] == 0 && s[2] == 0 && s[3] == 0 {
        return false;
    }

    // 2001::/32 (Teredo), 2001:2::/48 (benchmarking), 2001:10::/28 (ORCHID), 2001:db8::/32 (docs).
    if s[0] == 0x2001
        && (s[1] == 0
            || (s[1] == 0x0002 && s[2] == 0)
            || (s[1] & 0xfff0) == 0x0010
            || s[1] == 0x0db8)
    {
        return false;
    }

    // 2002::/16 (6to4): verify embedded IPv4 address in bits 16..48.
    if s[0] == 0x2002 {
        let v4 = Ipv4Addr::from(((s[1] as u32) << 16) | (s[2] as u32));
        if !is_public_ipv4(v4) {
            return false;
        }
    }

    // fc00::/7 (ULA), fe80::/10 (link-local), fec0::/10 (site-local), ff00::/8 (multicast).
    if (s[0] & 0xfe00) == 0xfc00
        || (s[0] & 0xffc0) == 0xfe80
        || (s[0] & 0xffc0) == 0xfec0
        || (s[0] & 0xff00) == 0xff00
    {
        return false;
    }

    // Only global unicast 2000::/3 is public.
    (s[0] & 0xe000) == 0x2000
}

/// Parses an IP string, stripping optional IPv6 brackets and `%zone_id` suffix.
#[must_use]
pub fn parse_ip_str(raw: &str) -> Option<IpAddr> {
    let trimmed = raw.trim().trim_start_matches('[').trim_end_matches(']');
    let without_zone = trimmed.split('%').next()?;
    without_zone.parse::<IpAddr>().ok()
}

/// Validates that `raw` is a syntactically valid `http://` or `https://` URL whose
/// literal IP (or `localhost` domain) passes [`is_public_ip`].
///
/// # Errors
///
/// Returns [`BeastError::InvalidUrl`] for non-HTTP(S), malformed, or port-overflow URLs,
/// and [`BeastError::NonPublicAddress`] for non-public literal IPs or `localhost`.
///
/// # Examples
///
/// ```
/// use bs_core::ssrf::validate_url;
///
/// assert!(validate_url("https://example.com/path").is_ok());
/// assert!(validate_url("file:///etc/passwd").is_err());
/// assert!(validate_url("http://127.0.0.1/").is_err());
/// ```
pub fn validate_url(raw: &str) -> Result<ValidatedUrl> {
    validate_url_with(raw, &is_public_ip)
}

/// Validates `raw` using a custom IP allow-predicate (used for dependency-injected tests).
///
/// # Errors
///
/// Returns [`BeastError::InvalidUrl`] or [`BeastError::NonPublicAddress`].
pub fn validate_url_with(raw: &str, is_allowed: &dyn Fn(IpAddr) -> bool) -> Result<ValidatedUrl> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BeastError::InvalidUrl(raw.to_string()));
    }

    let after_scheme = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .or_else(|| {
            let lower = trimmed.get(..8).map(str::to_ascii_lowercase);
            if lower.as_deref() == Some("https://") {
                Some(&trimmed[8..])
            } else if trimmed.get(..7).map(str::to_ascii_lowercase).as_deref() == Some("http://") {
                Some(&trimmed[7..])
            } else {
                None
            }
        })
        .ok_or_else(|| BeastError::InvalidUrl(raw.to_string()))?;

    if after_scheme.is_empty() || after_scheme.starts_with(['/', '\\', '?', '#']) {
        return Err(BeastError::InvalidUrl(raw.to_string()));
    }

    let url = Url::parse(trimmed).map_err(|_| BeastError::InvalidUrl(raw.to_string()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(BeastError::InvalidUrl(raw.to_string()));
    }

    let port = url
        .port_or_known_default()
        .ok_or_else(|| BeastError::InvalidUrl(raw.to_string()))?;

    let (host, literal_ip) = match url.host() {
        Some(Host::Ipv4(v4)) => {
            let ip = IpAddr::V4(v4);
            if !is_allowed(ip) {
                return Err(BeastError::NonPublicAddress(v4.to_string()));
            }
            (v4.to_string(), Some(ip))
        }
        Some(Host::Ipv6(v6)) => {
            let ip = IpAddr::V6(v6);
            if !is_allowed(ip) {
                return Err(BeastError::NonPublicAddress(v6.to_string()));
            }
            (v6.to_string(), Some(ip))
        }
        Some(Host::Domain(domain)) => {
            let normalized = domain.trim_end_matches('.').to_ascii_lowercase();
            if normalized.is_empty() {
                return Err(BeastError::InvalidUrl(raw.to_string()));
            }
            if normalized == "localhost" || normalized.ends_with(".localhost") {
                let v4_ok = is_allowed(IpAddr::V4(Ipv4Addr::LOCALHOST));
                let v6_ok = is_allowed(IpAddr::V6(Ipv6Addr::LOCALHOST));
                if !v4_ok && !v6_ok {
                    return Err(BeastError::NonPublicAddress(domain.to_string()));
                }
            }
            (normalized, None)
        }
        None => return Err(BeastError::InvalidUrl(raw.to_string())),
    };

    Ok(ValidatedUrl {
        url,
        host,
        port,
        literal_ip,
    })
}

/// Resolves a redirect `location` relative to `base` URL.
///
/// # Errors
///
/// Returns [`BeastError::InvalidUrl`] if either URL cannot be parsed or joined.
pub fn resolve_redirect_url(base: &str, location: &str) -> Result<String> {
    let base_url = Url::parse(base).map_err(|_| BeastError::InvalidUrl(base.to_string()))?;
    let joined = base_url
        .join(location.trim())
        .map_err(|_| BeastError::InvalidUrl(location.to_string()))?;
    Ok(joined.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_special_ranges_rejected() {
        for s in [
            "0.0.0.0",
            "0.1.2.3",
            "10.0.0.1",
            "100.64.0.1",
            "100.127.255.254",
            "127.0.0.1",
            "127.255.255.254",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.254",
            "192.0.0.1",
            "192.0.2.1",
            "192.88.99.1",
            "192.168.1.1",
            "198.18.0.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
        ] {
            let ip: IpAddr = s.parse().expect("valid ip");
            assert!(!is_public_ip(ip), "{s} should not be public");
        }
    }

    #[test]
    fn ipv6_special_ranges_rejected_and_global_accepted() {
        for s in [
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::7f00:1",
            "64:ff9b::a9fe:a9fe",
            "64:ff9b:1::1",
            "100::1",
            "2001::1",
            "2001:2::1",
            "2001:10::1",
            "2001:db8::1",
            "2002:7f00:1::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "ff02::1",
        ] {
            let ip: IpAddr = s.parse().expect("valid ipv6");
            assert!(!is_public_ip(ip), "{s} should not be public");
        }

        for s in [
            "100.128.0.1",
            "172.15.255.255",
            "172.32.0.1",
            "93.184.215.14",
            "2606:4700:4700::1111",
            "::ffff:8.8.8.8",
            "64:ff9b::808:808",
        ] {
            let ip: IpAddr = s.parse().expect("valid public ip");
            assert!(is_public_ip(ip), "{s} should be public");
        }
    }
}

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

/// Redacts embedded userinfo (`user:pass@`), query strings, and fragments from a URL
/// before formatting it into error messages, logs, or handshakes.
#[must_use]
pub fn redact_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(parsed) = Url::parse(trimmed) {
        let has_nonempty_userinfo = !parsed.username().is_empty() || parsed.password().is_some();
        let has_empty_userinfo = !has_nonempty_userinfo
            && trimmed
                .find("://")
                .map(|i| {
                    let rest = &trimmed[i + 3..];
                    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
                    rest[..end].contains('@')
                })
                .unwrap_or(false);
        let has_query = parsed.query().is_some();
        let mut out = format!("{}://", parsed.scheme());
        if has_nonempty_userinfo {
            out.push_str("***@");
        } else if has_empty_userinfo {
            out.push('@');
        }
        if let Some(host) = parsed.host_str() {
            out.push_str(host);
        }
        if let Some(port) = parsed.port() {
            out.push(':');
            out.push_str(&port.to_string());
        }
        out.push_str(parsed.path());
        if has_query {
            out.push_str("?<redacted>");
        }
        return out;
    }

    // Fallback for malformed URLs that may still carry userinfo or query tokens.
    let without_frag_query = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    if let Some(scheme_end) = without_frag_query.find("://") {
        let prefix = &without_frag_query[..scheme_end + 3];
        let rest = &without_frag_query[scheme_end + 3..];
        let path_start = rest.find('/').unwrap_or(rest.len());
        let authority = &rest[..path_start];
        let path = &rest[path_start..];
        if let Some(at_pos) = authority.rfind('@') {
            return format!("{prefix}***@{}{path}", &authority[at_pos + 1..]);
        }
    }
    without_frag_query.to_string()
}

/// Redacts embedded userinfo (`user:pass@`), fragments, and specific secret query
/// parameter values (case-insensitive) from a URL while preserving non-secret query
/// parameters for safe diagnostic output.
///
/// Falls back to full [`redact_url`] if `raw` cannot be parsed as a valid URL.
#[must_use]
pub fn redact_url_with_params(raw: &str, secret_params: &[&str]) -> String {
    let trimmed = raw.trim();
    let Ok(mut parsed) = Url::parse(trimmed) else {
        return redact_url(trimmed);
    };
    let has_userinfo = !parsed.username().is_empty() || parsed.password().is_some();
    let _ = parsed.set_username("");
    let _ = parsed.set_password(None);
    parsed.set_fragment(None);

    let redacted_pairs: Option<Vec<(String, String)>> = parsed.query().map(|_| {
        parsed
            .query_pairs()
            .map(|(k, v)| {
                let is_secret = secret_params
                    .iter()
                    .any(|p| !p.is_empty() && k.eq_ignore_ascii_case(p));
                if is_secret {
                    (k.into_owned(), "<redacted>".to_string())
                } else {
                    (k.into_owned(), v.into_owned())
                }
            })
            .collect()
    });

    if let Some(pairs) = redacted_pairs {
        let mut ser = parsed.query_pairs_mut();
        ser.clear();
        for (k, v) in pairs {
            ser.append_pair(&k, &v);
        }
    }

    let rendered = parsed.to_string();
    if has_userinfo && let Some(scheme_end) = rendered.find("://") {
        let (scheme, rest) = rendered.split_at(scheme_end + 3);
        return format!("{scheme}***@{rest}");
    }
    rendered
}

/// Removes query parameters matching `params` (case-insensitive) from `raw`.
///
/// Returns `None` if `raw` is not a valid URL.
#[must_use]
pub fn strip_query_params(raw: &str, params: &[&str]) -> Option<String> {
    let mut parsed = Url::parse(raw.trim()).ok()?;
    if params.is_empty() || parsed.query().is_none() {
        return Some(parsed.into());
    }
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            !params
                .iter()
                .any(|p| !p.is_empty() && k.eq_ignore_ascii_case(p))
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut ser = parsed.query_pairs_mut();
        ser.clear();
        for (k, v) in kept {
            ser.append_pair(&k, &v);
        }
    }
    Some(parsed.into())
}

/// Returns `true` if `ip` is a globally routable, non-multicast public address.
///
/// Rejects loopback, RFC 1918 private, link-local, Azure WireServer (`168.63.129.16/32`),
/// CGNAT (`100.64.0.0/10`), multicast, unspecified, documentation (including RFC 9637
/// `3fff::/20`), ORCHID/ORCHIDv2 (`2001:10::/28`, `2001:20::/28`), benchmarking, reserved
/// ranges, non-public IPv4-mapped IPv6 (`::ffff:x.x.x.x` unmapped via `to_ipv4_mapped()`),
/// NAT64 (`64:ff9b::/96`), 6to4 (`2002::/16` when embedding non-public IPv4), ULA
/// (`fc00::/7`), and non-global IPv6 prefixes.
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
    // 168.63.129.16/32 (Azure WireServer / platform virtual IP)
    if o[0] == 168 && o[1] == 63 && o[2] == 129 && o[3] == 16 {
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

    // 2001::/32 (Teredo), 2001:2::/48 (benchmarking), 2001:10::/28 (ORCHID),
    // 2001:20::/28 (ORCHIDv2), 2001:db8::/32 (docs).
    if s[0] == 0x2001
        && (s[1] == 0
            || (s[1] == 0x0002 && s[2] == 0)
            || (s[1] & 0xfff0) == 0x0010
            || (s[1] & 0xfff0) == 0x0020
            || s[1] == 0x0db8)
    {
        return false;
    }

    // 3fff::/20 (RFC 9637 documentation prefix).
    if s[0] == 0x3fff && (s[1] & 0xf000) == 0x0000 {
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

/// Strictly validates a user-supplied `http://` or `https://` URL for public fetches and overlays.
///
/// Rejects:
/// - non-`http`/`https` schemes and empty/malformed URLs
/// - embedded userinfo (`@` in the authority component)
/// - internal/local/metadata hostnames (`localhost`, `.localhost`, `.local`, `.internal`,
///   `metadata.*`, `*.metadata.*`, `metadata.google.internal`)
/// - obfuscated IPv4 literals (hex `0x...`, octal `0177...`, or single-integer `2130706433`)
/// - non-public IPv4/IPv6 literals via [`is_public_ip`]
///
/// # Errors
///
/// Returns [`BeastError::InvalidUrl`] for syntax/scheme/userinfo/obfuscation violations,
/// and [`BeastError::NonPublicAddress`] for blocked internal/metadata hosts or non-public IPs.
pub fn validate_public_http_url(raw: &str) -> Result<ValidatedUrl> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BeastError::InvalidUrl(raw.to_string()));
    }

    let after_scheme = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .or_else(|| {
            if trimmed
                .get(..8)
                .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
            {
                Some(&trimmed[8..])
            } else if trimmed
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case("http://"))
            {
                Some(&trimmed[7..])
            } else {
                None
            }
        })
        .ok_or_else(|| BeastError::InvalidUrl(redact_url(raw)))?;

    let authority_end = after_scheme
        .find(['/', '\\', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return Err(BeastError::InvalidUrl(redact_url(raw)));
    }

    // Extract raw host (strip optional IPv6 brackets and :port).
    let raw_host = if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']')
            .next()
            .ok_or_else(|| BeastError::InvalidUrl(redact_url(raw)))?
    } else {
        authority
            .split(':')
            .next()
            .ok_or_else(|| BeastError::InvalidUrl(redact_url(raw)))?
    };

    let raw_host_lower = raw_host.trim_end_matches('.').to_ascii_lowercase();
    if raw_host_lower.is_empty() {
        return Err(BeastError::InvalidUrl(redact_url(raw)));
    }
    if is_obfuscated_ipv4_host(&raw_host_lower) {
        return Err(BeastError::InvalidUrl(redact_url(raw)));
    }
    if is_blocked_internal_hostname(&raw_host_lower) {
        return Err(BeastError::NonPublicAddress(raw_host_lower));
    }

    let validated = validate_url_with(trimmed, &is_public_ip)?;
    if !validated.url.username().is_empty() || validated.url.password().is_some() {
        return Err(BeastError::InvalidUrl(redact_url(raw)));
    }
    if validated.literal_ip.is_none() && is_blocked_internal_hostname(&validated.host) {
        return Err(BeastError::NonPublicAddress(validated.host));
    }
    Ok(validated)
}

pub(crate) fn is_blocked_internal_hostname(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    h == "localhost"
        || h.ends_with(".localhost")
        || h.ends_with(".local")
        || h.ends_with(".internal")
        || h == "metadata"
        || h.starts_with("metadata.")
        || h.contains(".metadata.")
}

fn is_obfuscated_ipv4_host(host: &str) -> bool {
    if host.is_empty() || host.contains(':') {
        return false;
    }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.is_empty() || parts.iter().any(|p| p.is_empty()) {
        return false;
    }

    // All parts look like decimal/hex/octal numeric IPv4 components.
    let all_numeric = parts.iter().all(|p| {
        if let Some(hex) = p.strip_prefix("0x") {
            !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit())
        } else {
            p.bytes().all(|b| b.is_ascii_digit())
        }
    });
    if !all_numeric {
        return false;
    }

    // Single integer (e.g. 2130706433 or 0x7f000001) or shorthand < 4 octets (e.g. 127.1).
    if parts.len() != 4 {
        return true;
    }
    // Any hex or leading-zero octal octet (e.g. 0x7f.0.0.1 or 0177.0.0.1).
    parts
        .iter()
        .any(|p| p.starts_with("0x") || (p.len() > 1 && p.starts_with('0')))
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

    let authority_end = after_scheme
        .find(['/', '\\', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return Err(BeastError::InvalidUrl(redact_url(raw)));
    }

    let url = Url::parse(trimmed).map_err(|_| BeastError::InvalidUrl(redact_url(raw)))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(BeastError::InvalidUrl(redact_url(raw)));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(BeastError::InvalidUrl(redact_url(raw)));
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

/// Resolves a redirect `location` relative to `base` and re-validates it with
/// [`validate_public_http_url`].
///
/// # Errors
///
/// Returns [`BeastError::InvalidUrl`] or [`BeastError::NonPublicAddress`].
pub fn resolve_and_validate_redirect(base: &str, location: &str) -> Result<ValidatedUrl> {
    let resolved = resolve_redirect_url(base, location)?;
    validate_public_http_url(&resolved)
}

/// Resolves a redirect `location` relative to `base` and re-validates with a custom IP predicate.
///
/// # Errors
///
/// Returns [`BeastError::InvalidUrl`] or [`BeastError::NonPublicAddress`].
pub fn resolve_and_validate_redirect_with(
    base: &str,
    location: &str,
    is_allowed: &dyn Fn(IpAddr) -> bool,
) -> Result<ValidatedUrl> {
    let resolved = resolve_redirect_url(base, location)?;
    validate_url_with(&resolved, is_allowed)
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
            "168.63.129.16",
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
            "::ffff:168.63.129.16",
            "::ffff:a83f:8110",
            "64:ff9b::7f00:1",
            "64:ff9b::a83f:8110",
            "64:ff9b::a9fe:a9fe",
            "64:ff9b:1::1",
            "100::1",
            "2001::1",
            "2001:2::1",
            "2001:10::1",
            "2001:20::1",
            "2001:2f:ffff::1",
            "2001:db8::1",
            "2002:7f00:1::1",
            "2002:a83f:8110::1",
            "3fff::",
            "3fff::1",
            "3fff:0fff:ffff::1",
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
            "168.63.129.15",
            "168.63.129.17",
            "172.15.255.255",
            "172.32.0.1",
            "93.184.215.14",
            "2001:30::1",
            "2606:4700:4700::1111",
            "3fff:1000::1",
            "::ffff:8.8.8.8",
            "64:ff9b::808:808",
        ] {
            let ip: IpAddr = s.parse().expect("valid public ip");
            assert!(is_public_ip(ip), "{s} should be public");
        }
    }

    #[test]
    fn redirect_and_obfuscated_urls_revalidated() {
        for bad in [
            "file:///etc/passwd",
            "gopher://127.0.0.1:6379/",
            "ftp://example.com/",
            "javascript:alert(1)",
            "data:text/html,hi",
            "http://localhost./",
            "http://api.localhost/",
            "http://example.com@127.0.0.1/",
            "http://0x7f000001/",
            "http://2130706433/",
            "http://[::ffff:127.0.0.1]/",
            "http://169.254.169.254/latest/meta-data/",
            "",
            "   ",
        ] {
            assert!(validate_url(bad).is_err(), "{bad} should be rejected");
        }

        assert!(
            resolve_and_validate_redirect("https://example.com/a", "http://127.0.0.1/secret")
                .is_err()
        );
        assert!(
            resolve_and_validate_redirect("https://example.com/a", "file:///etc/passwd").is_err()
        );
        assert_eq!(
            resolve_and_validate_redirect("https://example.com/a/b", "../c")
                .unwrap()
                .as_str(),
            "https://example.com/c"
        );
    }

    #[test]
    fn validate_public_http_url_rejects_userinfo_internal_and_obfuscated() {
        for bad in [
            "ftp://example.com/feed.xml",
            "file:///etc/passwd",
            "http://user:pass@example.com/",
            "https://example.com@8.8.8.8/",
            "http://printer.local/",
            "http://service.internal/api",
            "http://metadata.google.internal/computeMetadata/v1/",
            "http://metadata.aws.example.com/",
            "http://localhost/admin",
            "http://0x7f000001/",
            "http://0x08080808/",
            "http://0177.0.0.1/",
            "http://010.0.0.1/",
            "http://2130706433/",
            "http://134744072/",
            "http://127.1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://[::1]/",
        ] {
            assert!(
                validate_public_http_url(bad).is_err(),
                "{bad} should be rejected by validate_public_http_url"
            );
        }

        assert!(validate_public_http_url("https://example.com/rss.xml").is_ok());
        assert!(validate_public_http_url("http://93.184.215.14:8080/feed").is_ok());
        assert!(validate_public_http_url("https://[2606:4700:4700::1111]/").is_ok());
    }

    #[test]
    fn redact_url_strips_credentials_and_query_tokens() {
        assert_eq!(
            redact_url("http://user:s3cr3t@proxy.example.com:8080/path?token=xyz#frag"),
            "http://***@proxy.example.com:8080/path?<redacted>"
        );
        assert_eq!(
            redact_url("ws://admin:pw@127.0.0.1:9222/devtools/browser?secret=1"),
            "ws://***@127.0.0.1:9222/devtools/browser?<redacted>"
        );
        assert_eq!(
            redact_url("http://user:pass@bad host:8080/p?key=1"),
            "http://***@bad host:8080/p"
        );
        assert_eq!(
            redact_url("https://example.com/clean"),
            "https://example.com/clean"
        );
    }

    #[test]
    fn redact_url_with_params_and_strip_query_params_work() {
        assert_eq!(
            redact_url_with_params(
                "https://api.example.com/v1/items?q=rust&my_key=SECRET123&limit=5#top",
                &["my_key"]
            ),
            "https://api.example.com/v1/items?q=rust&my_key=%3Credacted%3E&limit=5"
        );
        assert_eq!(
            strip_query_params(
                "https://api.example.com/v1/items?q=rust&API_KEY=SECRET&limit=5",
                &["api_key"]
            )
            .as_deref(),
            Some("https://api.example.com/v1/items?q=rust&limit=5")
        );
        assert_eq!(
            strip_query_params("https://api.example.com/v1?token=abc", &["token"]).as_deref(),
            Some("https://api.example.com/v1")
        );
        assert_eq!(strip_query_params("not a valid url", &[]), None);
        assert_eq!(strip_query_params("", &[]), None);
        assert_eq!(
            strip_query_params("https://api.example.com/v1?a=1", &[]).as_deref(),
            Some("https://api.example.com/v1?a=1")
        );
    }

    #[test]
    fn figranium_ssrf_bypass_regressions() {
        // IPv6-mapped IPv4 and AWS IPv6 metadata endpoints.
        for ip in [
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "169.254.169.254",
            "fd00:ec2::254",
        ] {
            let parsed: IpAddr = ip.parse().expect("valid ip");
            assert!(!is_public_ip(parsed), "{ip} should not be public");
        }

        // URL-level bypass attempts: mapped IPv6, decimal/octal/hex IP, metadata, userinfo `@`,
        // Azure WireServer, RFC 9637 documentation, and ORCHIDv2.
        for bad in [
            "http://[::ffff:127.0.0.1]/",
            "http://[::ffff:168.63.129.16]/",
            "http://[::ffff:169.254.169.254]/latest/meta-data/",
            "http://168.63.129.16/machine?comp=goalstate",
            "http://[3fff::1]/",
            "http://[2001:20::1]/",
            "http://2130706433/",
            "http://0177.0.0.1/",
            "http://0x7f000001/",
            "http://169.254.169.254/latest/meta-data/",
            "http://[fd00:ec2::254]/latest/meta-data/",
            "https://public.example@127.0.0.1/",
        ] {
            assert!(
                validate_url(bad).is_err(),
                "{bad} should be rejected by validate_url"
            );
            assert!(
                validate_public_http_url(bad).is_err(),
                "{bad} should be rejected by validate_public_http_url"
            );
        }

        // Redirect-to-metadata / private IP / internal hostname / userinfo spoofing.
        for loc in [
            "http://169.254.169.254/latest/meta-data/",
            "http://[fd00:ec2::254]/latest/meta-data/",
            "http://[::ffff:169.254.169.254]/latest/meta-data/",
            "https://public.example@127.0.0.1/",
            "http://printer.local/admin",
            "http://service.internal/secret",
            "http://metadata.google.internal/computeMetadata/v1/",
        ] {
            assert!(
                resolve_and_validate_redirect("https://example.com/start", loc).is_err(),
                "redirect to {loc} should be rejected"
            );
        }
    }

    #[test]
    fn userinfo_rejected_on_http_and_https_for_both_validators() {
        for bad in [
            "http://user:pass@example.com",
            "https://user:pass@example.com",
            "http://user:pass@example.com/path?q=1",
            "https://user:pass@example.com/path?q=1",
            "http://user@example.com/",
            "https://:pass@example.com/",
            "http://@example.com/",
            "https://@example.com/",
        ] {
            assert!(
                validate_public_http_url(bad).is_err(),
                "{bad} must be rejected by validate_public_http_url"
            );
            let err = validate_url(bad).expect_err("validate_url must reject embedded userinfo");
            assert!(
                !err.to_string().contains("pass"),
                "error message must redact embedded credentials: {err}"
            );
        }
        assert_eq!(redact_url("http://@example.com"), "http://@example.com/");
        assert_eq!(
            redact_url("http://@example.com/path?tok=secret"),
            "http://@example.com/path?<redacted>"
        );
    }
}

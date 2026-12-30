#![forbid(unsafe_code)]
//! IANA RDAP bootstrap resolver and domain registration parser.

use std::collections::HashMap;

use bs_core::{FetchRequest, Fetcher};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{OsintError, Result};

/// Official IANA DNS RDAP bootstrap registry URL.
pub const IANA_RDAP_BOOTSTRAP_URL: &str = "https://data.iana.org/rdap/dns.json";

/// Parsed IANA DNS RDAP bootstrap mapping (`tld -> base_url`).
#[derive(Debug, Clone, Default)]
pub struct RdapBootstrap {
    services: HashMap<String, String>,
}

impl RdapBootstrap {
    /// Parses the IANA `dns.json` bootstrap payload.
    pub fn from_json(json: &str) -> Result<Self> {
        let value: Value = serde_json::from_str(json)?;
        let mut services = HashMap::new();
        if let Some(entries) = value.get("services").and_then(Value::as_array) {
            for entry in entries {
                let Some(pair) = entry.as_array() else {
                    continue;
                };
                if pair.len() < 2 {
                    continue;
                }
                let Some(tlds) = pair[0].as_array() else {
                    continue;
                };
                let Some(urls) = pair[1].as_array() else {
                    continue;
                };
                let Some(base_url) = urls
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|u| u.starts_with("https://"))
                    .or_else(|| urls.iter().find_map(Value::as_str))
                else {
                    continue;
                };
                let normalized_base = base_url.trim_end_matches('/').to_owned();
                for tld in tlds.iter().filter_map(Value::as_str) {
                    services.insert(tld.trim().to_ascii_lowercase(), normalized_base.clone());
                }
            }
        }
        Ok(Self { services })
    }

    /// Returns the number of TLD mappings loaded.
    #[must_use]
    pub fn len(&self) -> usize {
        self.services.len()
    }

    /// Returns `true` if the bootstrap table is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.services.is_empty()
    }

    /// Resolves the RDAP base URL for a domain name.
    #[must_use]
    pub fn resolve_base_url(&self, domain: &str) -> Option<&str> {
        let clean = normalize_domain(domain)?;
        let labels: Vec<&str> = clean.split('.').collect();
        for start in 0..labels.len() {
            let suffix = labels[start..].join(".");
            if let Some(base) = self.services.get(&suffix) {
                return Some(base.as_str());
            }
        }
        None
    }

    /// Builds the full RDAP domain lookup URL (`<base>/domain/<domain>`).
    pub fn domain_url(&self, domain: &str) -> Result<String> {
        let clean = normalize_domain(domain)
            .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;
        let base = self
            .resolve_base_url(&clean)
            .ok_or_else(|| OsintError::RdapServiceNotFound(clean.clone()))?;
        Ok(format!("{base}/domain/{clean}"))
    }
}

/// Normalized summary of an RDAP domain response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RdapRecord {
    /// Canonical lowercase domain name (`ldhName`).
    pub domain: String,
    /// Registry handle, if provided.
    pub handle: Option<String>,
    /// Registrar display name from vCard or entity handle.
    pub registrar: Option<String>,
    /// Registration status strings (e.g., `client transfer prohibited`).
    pub status: Vec<String>,
    /// Authoritative nameservers (lowercase, sorted, deduplicated).
    pub nameservers: Vec<String>,
    /// Initial registration timestamp (RFC 3339 string).
    pub registered_at: Option<String>,
    /// Last modification timestamp (RFC 3339 string).
    pub updated_at: Option<String>,
    /// Expiration timestamp (RFC 3339 string).
    pub expires_at: Option<String>,
    /// Whether DNSSEC delegation signing is enabled.
    pub dnssec_signed: Option<bool>,
    /// Source RDAP URL queried.
    pub source_url: String,
}

/// Normalizes a domain string into lowercase ASCII labels without scheme/path/trailing dot.
#[must_use]
pub fn normalize_domain(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(without_scheme);
    let host_raw = if authority.starts_with('[') {
        // IPv6 bracketed literal — reject safely without splitting on colons.
        return None;
    } else if let Some((h, port)) = authority.rsplit_once(':') {
        if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) {
            h
        } else {
            return None;
        }
    } else {
        authority
    };
    let host = host_raw.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || !host.contains('.') || host.contains(char::is_whitespace) {
        return None;
    }
    if host
        .bytes()
        .any(|b| !(b.is_ascii_alphanumeric() || b == b'-' || b == b'.'))
    {
        return None;
    }
    Some(host)
}

/// Parses an RDAP domain JSON response into an [`RdapRecord`].
pub fn parse_rdap_domain(domain: &str, source_url: &str, json: &str) -> Result<RdapRecord> {
    let v: Value = serde_json::from_str(json)?;
    let ldh = v
        .get("ldhName")
        .and_then(Value::as_str)
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| domain.to_ascii_lowercase());
    let handle = v.get("handle").and_then(Value::as_str).map(str::to_owned);

    let registrar = v
        .get("entities")
        .and_then(Value::as_array)
        .and_then(|entities| find_registrar_name(entities));

    let status: Vec<String> = v
        .get("status")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let mut nameservers: Vec<String> = v
        .get("nameservers")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|ns| ns.get("ldhName").and_then(Value::as_str))
                .map(|s| s.trim_end_matches('.').to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    nameservers.sort();
    nameservers.dedup();

    let mut registered_at = None;
    let mut updated_at = None;
    let mut expires_at = None;
    if let Some(events) = v.get("events").and_then(Value::as_array) {
        for ev in events {
            let action = ev
                .get("eventAction")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_ascii_lowercase();
            let date = ev
                .get("eventDate")
                .and_then(Value::as_str)
                .map(str::to_owned);
            match action.as_str() {
                "registration" => registered_at = date,
                "last changed" | "last update of rdap database" if updated_at.is_none() => {
                    updated_at = date;
                }
                "expiration" => expires_at = date,
                _ => {}
            }
        }
    }

    let dnssec_signed = v
        .get("secureDNS")
        .and_then(|sd| sd.get("delegationSigned"))
        .and_then(Value::as_bool);

    Ok(RdapRecord {
        domain: ldh,
        handle,
        registrar,
        status,
        nameservers,
        registered_at,
        updated_at,
        expires_at,
        dnssec_signed,
        source_url: source_url.to_owned(),
    })
}

fn find_registrar_name(entities: &[Value]) -> Option<String> {
    for entity in entities {
        let is_registrar = entity
            .get("roles")
            .and_then(Value::as_array)
            .is_some_and(|roles| {
                roles
                    .iter()
                    .filter_map(Value::as_str)
                    .any(|r| r.eq_ignore_ascii_case("registrar"))
            });
        if !is_registrar {
            continue;
        }
        if let Some(name) = extract_vcard_fn(entity) {
            return Some(name);
        }
        if let Some(handle) = entity.get("handle").and_then(Value::as_str) {
            return Some(handle.to_owned());
        }
    }
    None
}

fn extract_vcard_fn(entity: &Value) -> Option<String> {
    let props = entity
        .get("vcardArray")
        .and_then(Value::as_array)
        .and_then(|a| a.get(1))
        .and_then(Value::as_array)?;
    for prop in props {
        let Some(fields) = prop.as_array() else {
            continue;
        };
        if fields.first().and_then(Value::as_str) == Some("fn")
            && let Some(val) = fields.get(3).and_then(Value::as_str)
        {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

/// Fetches the IANA RDAP bootstrap registry JSON using `fetcher`.
pub async fn fetch_bootstrap<F: Fetcher>(fetcher: &F) -> Result<RdapBootstrap> {
    let mut req = FetchRequest::get(IANA_RDAP_BOOTSTRAP_URL);
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.max_bytes = 4 * 1024 * 1024;
    let resp = fetcher.fetch(req).await?;
    if resp.status != 200 {
        return Err(OsintError::UnexpectedStatus {
            service: "iana-rdap-bootstrap",
            status: resp.status,
            target: IANA_RDAP_BOOTSTRAP_URL.to_owned(),
        });
    }
    let body = String::from_utf8_lossy(&resp.body);
    RdapBootstrap::from_json(&body)
}

/// Performs an RDAP domain lookup using a preloaded [`RdapBootstrap`].
pub async fn lookup_domain_with_bootstrap<F: Fetcher>(
    fetcher: &F,
    bootstrap: &RdapBootstrap,
    domain: &str,
) -> Result<RdapRecord> {
    let clean = normalize_domain(domain)
        .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;
    let url = bootstrap.domain_url(&clean)?;
    let mut req = FetchRequest::get(url.clone());
    req.headers.push((
        "Accept".to_owned(),
        "application/rdap+json, application/json".to_owned(),
    ));
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.max_bytes = 2 * 1024 * 1024;
    let resp = fetcher.fetch(req).await?;
    if resp.status != 200 {
        return Err(OsintError::UnexpectedStatus {
            service: "rdap",
            status: resp.status,
            target: clean,
        });
    }
    let body = String::from_utf8_lossy(&resp.body);
    parse_rdap_domain(&clean, &url, &body)
}

/// Resolves the IANA RDAP bootstrap registry and queries `domain`.
pub async fn lookup_domain<F: Fetcher>(fetcher: &F, domain: &str) -> Result<RdapRecord> {
    let bootstrap = fetch_bootstrap(fetcher).await?;
    lookup_domain_with_bootstrap(fetcher, &bootstrap, domain).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_domain_strips_ports_and_rejects_ipv6_brackets() {
        assert_eq!(
            normalize_domain("example.com:8443"),
            Some("example.com".to_owned())
        );
        assert_eq!(
            normalize_domain("https://EXAMPLE.COM:443/path?x=1#frag"),
            Some("example.com".to_owned())
        );
        assert_eq!(
            normalize_domain("http://sub.example.com.:8080/api"),
            Some("sub.example.com".to_owned())
        );
        assert_eq!(normalize_domain("https://[::1]:8080/"), None);
        assert_eq!(normalize_domain("[2001:db8::1]"), None);
        assert_eq!(normalize_domain("example.com:abc"), None);
        assert_eq!(normalize_domain("example.com:"), None);
    }
}

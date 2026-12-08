#![forbid(unsafe_code)]
//! Tracking redirect unwrapping and canonical URL normalization.

use std::borrow::Cow;

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
};
use percent_encoding::percent_decode_str;
use url::Url;

const TRACKING_PARAMS: &[&str] = &[
    "fbclid", "gclid", "gbraid", "wbraid", "mc_cid", "mc_eid", "msclkid", "yclid", "ref_src",
    "_hsenc", "_hsmi", "igshid", "srsltid",
];

/// Unwraps search-engine tracking redirect URLs (Bing `u=`, DuckDuckGo `uddg=`,
/// Yahoo `/RU=.../`) into direct `http`/`https` destination URLs.
///
/// Returns `None` for ad-click URLs or non-HTTP(S) links.
#[must_use]
pub fn unwrap_tracking_url(raw: &str, base_url: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('#')
        || trimmed.starts_with("javascript:")
        || trimmed.starts_with("mailto:")
        || trimmed.starts_with("tel:")
    {
        return None;
    }

    let resolved = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Url::parse(trimmed).ok()?
    } else if trimmed.starts_with("//") {
        Url::parse(&format!("https:{trimmed}")).ok()?
    } else {
        let base = Url::parse(base_url).ok()?;
        base.join(trimmed).ok()?
    };

    let host = resolved.host_str()?.to_ascii_lowercase();
    let path = resolved.path();

    // Filter out obvious ad-tracking links.
    if (host.contains("duckduckgo.com") && path.starts_with("/y.js"))
        || (host.contains("bing.com") && path.starts_with("/aclick"))
        || (host.contains("yahoo.com") && path.contains("/aclick"))
    {
        return None;
    }

    // DuckDuckGo `/l/?uddg=<url>`
    if host.contains("duckduckgo.com") && (path == "/l/" || path == "/l") {
        for (k, v) in resolved.query_pairs() {
            if k == "uddg" {
                let inner = v.trim();
                if inner.starts_with("http://") || inner.starts_with("https://") {
                    return Some(inner.to_string());
                }
            }
        }
        return None;
    }

    // Bing `/ck/a?...&u=a1<base64url>`
    if host.contains("bing.com") && path.starts_with("/ck/") {
        for (k, v) in resolved.query_pairs() {
            if k == "u" {
                if let Some(decoded) = decode_bing_u(&v) {
                    return Some(decoded);
                }
            }
        }
        return None;
    }

    // Yahoo `r.search.yahoo.com/.../RU=<percent-encoded>/RK=...`
    if host.ends_with("search.yahoo.com") && (path.contains("/RU=") || path.contains("/ru=")) {
        if let Some(decoded) = decode_yahoo_ru(path) {
            return Some(decoded);
        }
        return None;
    }

    // Startpage / Mojeek internal redirects if encountered.
    if (host.contains("startpage.com") || host.contains("mojeek.com"))
        && (path.starts_with("/sp/") || path.starts_with("/url"))
    {
        for (k, v) in resolved.query_pairs() {
            if matches!(k.as_ref(), "url" | "u" | "q")
                && (v.starts_with("http://") || v.starts_with("https://"))
            {
                return Some(v.into_owned());
            }
        }
    }

    if matches!(resolved.scheme(), "http" | "https") {
        Some(resolved.into())
    } else {
        None
    }
}

/// Canonicalizes a destination URL by stripping tracking query parameters
/// (`utm_*`, `fbclid`, `gclid`, etc.), normalizing default ports, and
/// normalizing trailing slashes on non-root paths.
///
/// Returns `None` if `raw` is not a valid `http`/`https` URL.
#[must_use]
pub fn canonicalize_url(raw: &str) -> Option<String> {
    let mut parsed = Url::parse(raw.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    parsed.host_str()?;

    // Remove empty fragment or tracking query parameters.
    if parsed.fragment() == Some("") {
        parsed.set_fragment(None);
    }

    let kept_pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| !is_tracking_param(k))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    if kept_pairs.is_empty() {
        parsed.set_query(None);
    } else {
        let mut ser = parsed.query_pairs_mut();
        ser.clear();
        for (k, v) in kept_pairs {
            ser.append_pair(&k, &v);
        }
    }

    let path = parsed.path().to_string();
    if path.len() > 1 && path.ends_with('/') {
        let trimmed = path.trim_end_matches('/');
        let next_path = if trimmed.is_empty() { "/" } else { trimmed };
        parsed.set_path(next_path);
    }

    Some(parsed.into())
}

/// Extracts the normalized host (stripping leading `www.`) for domain checks.
#[must_use]
pub fn normalized_host(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    Some(host.strip_prefix("www.").unwrap_or(&host).to_string())
}

fn is_tracking_param(key: &str) -> bool {
    let lower: Cow<'_, str> = if key.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(key.to_ascii_lowercase())
    } else {
        Cow::Borrowed(key)
    };
    lower.starts_with("utm_") || TRACKING_PARAMS.contains(&lower.as_ref())
}

fn decode_bing_u(val: &str) -> Option<String> {
    let trimmed = val.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Some(trimmed.to_string());
    }
    let payload = trimmed.strip_prefix("a1").unwrap_or(trimmed);
    let bytes = URL_SAFE_NO_PAD
        .decode(payload)
        .or_else(|_| URL_SAFE.decode(payload))
        .or_else(|_| STANDARD_NO_PAD.decode(payload))
        .or_else(|_| STANDARD.decode(payload))
        .ok()?;
    let decoded = String::from_utf8(bytes).ok()?;
    if decoded.starts_with("http://") || decoded.starts_with("https://") {
        Some(decoded)
    } else {
        None
    }
}

fn decode_yahoo_ru(path: &str) -> Option<String> {
    let idx = path.find("/RU=").or_else(|| path.find("/ru="))?;
    let rest = &path[idx + 4..];
    let encoded = rest.split('/').next().unwrap_or(rest);
    let decoded = percent_decode_str(encoded).decode_utf8().ok()?;
    let candidate = decoded.trim();
    if candidate.starts_with("http://") || candidate.starts_with("https://") {
        // Ignore Bing ad clicks wrapped inside Yahoo redirects.
        if candidate.contains("bing.com/aclick") {
            return None;
        }
        Some(candidate.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unwraps_ddg_bing_and_yahoo_redirects() {
        let ddg = "https://duckduckgo.com/l/?uddg=https%3A%2F%2Fwww.rust-lang.org%2F&rut=abc";
        assert_eq!(
            unwrap_tracking_url(ddg, "https://html.duckduckgo.com/html/").as_deref(),
            Some("https://www.rust-lang.org/")
        );

        let bing = "https://www.bing.com/ck/a?!&&p=123&u=a1aHR0cHM6Ly9kb2NzLnJzLw&ntb=1";
        assert_eq!(
            unwrap_tracking_url(bing, "https://www.bing.com/search").as_deref(),
            Some("https://docs.rs/")
        );

        let yahoo = "https://r.search.yahoo.com/_ylt=Awr/RV=2/RE=170/RO=10/RU=https%3a%2f%2fwww.python.org%2f/RK=2/RS=xyz";
        assert_eq!(
            unwrap_tracking_url(yahoo, "https://search.yahoo.com/search").as_deref(),
            Some("https://www.python.org/")
        );
    }

    #[test]
    fn canonicalizes_tracking_params_and_slashes() {
        assert_eq!(
            canonicalize_url(
                "https://Example.COM/docs/guide/?utm_source=bing&id=42&fbclid=xyz#top"
            )
            .as_deref(),
            Some("https://example.com/docs/guide?id=42#top")
        );
        assert_eq!(
            canonicalize_url("https://www.rust-lang.org?utm_medium=cpc").as_deref(),
            Some("https://www.rust-lang.org/")
        );
    }
}

#![forbid(unsafe_code)]
//! Shared `http`/`https` URL canonicalization and host-key helpers.

use url::Url;

/// Tracking query parameters removed by [`normalize_url_strip_tracking`].
const TRACKING_PARAMS: &[&str] = &[
    "fbclid", "gclid", "dclid", "gbraid", "wbraid", "msclkid", "mc_cid", "mc_eid", "igshid",
    "ref_src", "ref_url", "mkt_tok",
];

/// Canonicalizes an `http`/`https` URL for deduplication and idempotency hashing.
///
/// Lowercases scheme and host, removes default ports (`80`/`443`), strips
/// `#fragment` unless `keep_fragment` is `true`, and sorts query parameters
/// lexicographically.
///
/// # Examples
///
/// ```
/// use bs_core::url_norm::canonicalize_url;
///
/// assert_eq!(
///     canonicalize_url("HTTPS://Example.COM:443/path?b=2&a=1#frag", false).as_deref(),
///     Some("https://example.com/path?a=1&b=2")
/// );
/// assert_eq!(canonicalize_url("file:///etc/passwd", false), None);
/// ```
#[must_use]
pub fn canonicalize_url(raw: &str, keep_fragment: bool) -> Option<String> {
    let mut parsed = Url::parse(raw.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return None;
    }
    if !keep_fragment {
        parsed.set_fragment(None);
    }
    sort_query_pairs(&mut parsed, false);
    Some(parsed.into())
}

/// Canonicalizes an `http`/`https` URL while removing common analytics/tracking
/// query parameters (`utm_*`, `fbclid`, `gclid`, etc.) and trailing slashes on
/// non-root paths.
///
/// # Examples
///
/// ```
/// use bs_core::url_norm::normalize_url_strip_tracking;
///
/// assert_eq!(
///     normalize_url_strip_tracking("https://Example.com/post/?utm_source=x&id=7#top").as_deref(),
///     Some("https://example.com/post?id=7")
/// );
/// ```
#[must_use]
pub fn normalize_url_strip_tracking(raw: &str) -> Option<String> {
    let mut parsed = Url::parse(raw.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return None;
    }
    parsed.set_fragment(None);
    sort_query_pairs(&mut parsed, true);
    let path = parsed.path().to_string();
    if path.len() > 1 && path.ends_with('/') {
        let trimmed = path.trim_end_matches('/');
        let normalized_path = if trimmed.is_empty() { "/" } else { trimmed };
        parsed.set_path(normalized_path);
    }
    Some(parsed.into())
}

/// Extracts a normalized lowercase hostname (without IPv6 brackets or trailing dot).
#[must_use]
pub fn host_key(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw.trim()).ok()?;
    let host = parsed.host_str()?;
    let stripped = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    (!stripped.is_empty()).then_some(stripped)
}

/// Returns `true` when both URLs parse cleanly and share the same normalized hostname.
#[must_use]
pub fn same_host(a: &str, b: &str) -> bool {
    match (host_key(a), host_key(b)) {
        (Some(ha), Some(hb)) => ha == hb,
        _ => false,
    }
}

fn sort_query_pairs(parsed: &mut Url, strip_tracking: bool) {
    if parsed.query().is_none() {
        return;
    }
    let mut pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| !strip_tracking || !is_tracking_param(k))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if pairs.is_empty() {
        parsed.set_query(None);
        return;
    }
    pairs.sort();
    let mut serializer = parsed.query_pairs_mut();
    serializer.clear();
    for (k, v) in pairs {
        serializer.append_pair(&k, &v);
    }
}

fn is_tracking_param(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("utm_") || TRACKING_PARAMS.contains(&lower.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_and_strips_tracking() {
        assert_eq!(
            canonicalize_url("http://EXAMPLE.com:80/a?z=2&a=1#h", false).as_deref(),
            Some("http://example.com/a?a=1&z=2")
        );
        assert_eq!(
            canonicalize_url("https://example.com/a#h", true).as_deref(),
            Some("https://example.com/a#h")
        );
        assert_eq!(
            normalize_url_strip_tracking("https://example.com/blog/?utm_medium=rss&fbclid=123")
                .as_deref(),
            Some("https://example.com/blog")
        );
        assert!(same_host("https://EXAMPLE.com./a", "http://example.com/b"));
        assert!(!same_host("https://a.com/", "https://b.com/"));
        assert_eq!(canonicalize_url("javascript:alert(1)", false), None);
    }
}

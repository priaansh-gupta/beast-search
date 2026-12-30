#![forbid(unsafe_code)]
//! Shared `http`/`https` URL canonicalization and host-key helpers.

use std::collections::HashSet;

use url::Url;

/// Hard maximum URL length (in bytes) accepted/emitted by [`strip_tracking_params_bounded`].
pub const MAX_BOUNDED_URL_LEN: usize = 4096;

/// Maximum URL length (in bytes) before [`is_crawl_trap`] flags a URL.
const MAX_CRAWL_URL_LEN: usize = 2048;

/// Maximum non-empty path segments before [`is_crawl_trap`] flags a URL.
const MAX_CRAWL_PATH_DEPTH: usize = 12;

/// Maximum query pairs before [`is_crawl_trap`] flags a URL.
const MAX_CRAWL_QUERY_PARAMS: usize = 12;

/// Tracking query parameters removed by [`normalize_url_strip_tracking`].
const TRACKING_PARAMS: &[&str] = &[
    "fbclid", "gclid", "dclid", "gbraid", "wbraid", "msclkid", "mc_cid", "mc_eid", "igshid",
    "ref_src", "ref_url", "mkt_tok",
];

/// Query parameter names commonly used for session state in crawl traps.
const SESSION_PARAM_KEYS: &[&str] = &[
    "jsessionid",
    "phpsessid",
    "aspsessionid",
    "sessionid",
    "session_id",
    "sessid",
    "sid",
    "cfid",
    "cftoken",
];

/// Query parameter names commonly used for faceted navigation / filtering.
const FACET_PARAM_KEYS: &[&str] = &[
    "filter",
    "facet",
    "sort",
    "order",
    "dir",
    "color",
    "size",
    "brand",
    "price",
    "min_price",
    "max_price",
    "attr",
    "tag",
    "category",
    "cat",
    "refine",
    "q_filter",
    "f",
];

/// Query parameter names commonly used for calendar navigation traps.
const CALENDAR_PARAM_KEYS: &[&str] = &["year", "month", "day", "week", "date", "cal", "cal_month"];

/// Query parameter names indicating mutation, print, or archive-diff traps.
const ACTION_TRAP_KEYS: &[&str] = &[
    "replytocom",
    "add-to-cart",
    "add_to_cart",
    "print",
    "share",
    "oldid",
    "diff",
];

/// Provenance metadata for a deduplicatable URL or feed entry.
///
/// Tracks whether the URL is a synthetic fallback (for example, a linkless
/// RSS/Atom entry that lacks a canonical permalink) and records merged source
/// labels so linkless entries never collapse together during deduplication.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UrlProvenance {
    /// `true` when the entry's URL is a synthetic fallback rather than a real permalink.
    pub url_is_fallback: bool,
    /// Distinct source identifiers that contributed to this entry.
    pub merged_sources: Vec<String>,
}

impl UrlProvenance {
    /// Creates a new [`UrlProvenance`] with an optional initial source identifier.
    #[must_use]
    pub fn new(url_is_fallback: bool, source: impl Into<String>) -> Self {
        let mut prov = Self {
            url_is_fallback,
            merged_sources: Vec::new(),
        };
        prov.merge_source(source.into());
        prov
    }

    /// Returns `true` when `self` and `other` may safely collapse during URL dedup.
    ///
    /// Returns `false` if either entry uses a synthetic fallback URL.
    #[must_use]
    pub const fn can_dedup_with(&self, other: &Self) -> bool {
        !self.url_is_fallback && !other.url_is_fallback
    }

    /// Appends `source` to [`Self::merged_sources`] if non-empty and not already present.
    pub fn merge_source(&mut self, source: impl AsRef<str>) {
        let trimmed = source.as_ref().trim();
        if trimmed.is_empty() {
            return;
        }
        if !self.merged_sources.iter().any(|s| s == trimmed) {
            self.merged_sources.push(trimmed.to_string());
        }
    }

    /// Merges source identifiers from `other` into `self`.
    ///
    /// Preserves `url_is_fallback = true` if either provenance carries a fallback URL.
    pub fn merge_from(&mut self, other: &Self) {
        self.url_is_fallback |= other.url_is_fallback;
        for src in &other.merged_sources {
            self.merge_source(src);
        }
    }

    /// Computes a deduplication key that isolates linkless fallback entries.
    ///
    /// - For fallback entries (`url_is_fallback == true`), keys on `fallback:<entry_id>`
    ///   (or returns `None` if `entry_id` is empty so entries never collapse).
    /// - For permalink entries, returns [`normalize_url_strip_tracking`].
    #[must_use]
    pub fn dedup_key(&self, url: &str, entry_id: &str) -> Option<String> {
        if self.url_is_fallback {
            let id = entry_id.trim();
            if id.is_empty() {
                None
            } else {
                Some(format!("fallback:{id}"))
            }
        } else {
            normalize_url_strip_tracking(url)
        }
    }
}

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
fn has_non_empty_normalized_host(parsed: &Url) -> bool {
    parsed.host_str().is_some_and(|h| {
        !h.trim_start_matches('[')
            .trim_end_matches(']')
            .trim_end_matches('.')
            .is_empty()
    })
}

#[must_use]
pub fn canonicalize_url(raw: &str, keep_fragment: bool) -> Option<String> {
    let mut parsed = Url::parse(raw.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    if !has_non_empty_normalized_host(&parsed) {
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
    if !has_non_empty_normalized_host(&parsed) {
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

/// Detects common crawler traps such as faceted/filter explosions, calendar
/// navigation loops, infinite pagination, repeated path segments, session IDs,
/// and excessive URL depth or query parameter counts.
///
/// Designed to avoid false positives on normal documentation pages, blog posts,
/// and dated article permalinks (for example `/2025/01/15/post-title`).
///
/// # Examples
///
/// ```
/// use bs_core::url_norm::is_crawl_trap;
///
/// assert!(!is_crawl_trap("https://docs.rs/tokio/latest/tokio/task/index.html"));
/// assert!(!is_crawl_trap("https://example.com/2025/01/15/release-notes"));
/// assert!(is_crawl_trap("https://example.com/shop?filter=a&sort=price&color=red&size=m"));
/// assert!(is_crawl_trap("https://example.com/a/b/a/b/a/b"));
/// assert!(is_crawl_trap("https://example.com/items?page=120"));
/// ```
#[optimize(speed)]
#[must_use]
pub fn is_crawl_trap(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_CRAWL_URL_LEN {
        return true;
    }
    let Ok(parsed) = Url::parse(trimmed) else {
        return true;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return true;
    }
    if !has_non_empty_normalized_host(&parsed) {
        return true;
    }

    let path_lower = parsed.path().to_ascii_lowercase();
    if path_lower.contains(";jsessionid=") || path_lower.contains(";phpsessid=") {
        return true;
    }

    let mut segments = Vec::<&str>::new();
    let mut seg_counts = std::collections::HashMap::<&str, usize>::new();
    let mut has_calendar_path = false;

    for seg in path_lower.split('/').filter(|s| !s.is_empty()) {
        if segments.len() >= MAX_CRAWL_PATH_DEPTH {
            return true;
        }
        if matches!(seg, "calendar" | "cal") {
            has_calendar_path = true;
        }
        if segments.last().copied() == Some("page")
            && let Ok(n) = seg.parse::<usize>()
            && n > 50
        {
            return true;
        }
        if segments.last().copied() == Some("offset")
            && let Ok(n) = seg.parse::<usize>()
            && n >= 1000
        {
            return true;
        }
        if seg.len() >= 2 {
            let count = seg_counts.entry(seg).or_insert(0);
            *count += 1;
            if *count >= 3 {
                return true;
            }
        }
        segments.push(seg);
        let n = segments.len();
        if (n >= 3 && segments[n - 3] == segments[n - 2] && segments[n - 2] == segments[n - 1])
            || (n >= 4 && segments[n - 4..n - 2] == segments[n - 2..n])
            || (n >= 6 && segments[n - 6..n - 3] == segments[n - 3..n])
        {
            return true;
        }
    }

    if parsed.query().is_some() {
        let mut param_count = 0usize;
        let mut facet_count = 0usize;
        let mut calendar_param_count = 0usize;
        let mut key_counts = std::collections::HashMap::<String, usize>::new();

        for (k, v) in parsed.query_pairs() {
            param_count += 1;
            if param_count > MAX_CRAWL_QUERY_PARAMS {
                return true;
            }
            let key = k.to_ascii_lowercase();
            let val = v.to_ascii_lowercase();

            if SESSION_PARAM_KEYS.contains(&key.as_str()) {
                return true;
            }
            if ACTION_TRAP_KEYS.contains(&key.as_str()) {
                return true;
            }
            if key == "action" && matches!(val.as_str(), "edit" | "history" | "diff" | "raw") {
                return true;
            }

            if matches!(key.as_str(), "page" | "p" | "paged" | "pg")
                && let Ok(n) = val.parse::<usize>()
                && n > 50
            {
                return true;
            }
            if matches!(key.as_str(), "offset" | "start" | "skip")
                && let Ok(n) = val.parse::<usize>()
                && n >= 1000
            {
                return true;
            }

            if CALENDAR_PARAM_KEYS.contains(&key.as_str()) {
                calendar_param_count += 1;
                if has_calendar_path || calendar_param_count >= 2 {
                    return true;
                }
            }

            let is_facet = FACET_PARAM_KEYS.contains(&key.as_str())
                || key.starts_with("filter_")
                || key.starts_with("attribute_")
                || key.starts_with("p_n_");
            if is_facet {
                facet_count += 1;
                let dup = key_counts.entry(key).or_insert(0);
                *dup += 1;
                if facet_count >= 4 || *dup >= 3 {
                    return true;
                }
            }
        }
    }

    false
}

/// Strips built-in and caller-supplied tracking query parameters in linear time
/// with redirection following disabled and a hard [`MAX_BOUNDED_URL_LEN`] byte cap.
///
/// Suitable for runtime-loaded external rulesets (such as user-provided tracking
/// parameter lists; `LGPL-3.0` rulesets are never bundled in the binary).
///
/// Preserves remaining query parameter order and fragments. Entries in
/// `extra_keys` are matched case-insensitively (with optional trailing `*` for
/// prefix rules). Non-`http`/`https` or unparsable inputs are returned trimmed
/// and length-capped without modification.
///
/// # Examples
///
/// ```
/// use bs_core::url_norm::strip_tracking_params_bounded;
///
/// let out = strip_tracking_params_bounded(
///     "https://example.com/p?id=7&utm_source=x&pk_campaign=spring&ref=nav#top",
///     &["pk_*", "ref"],
/// );
/// assert_eq!(out, "https://example.com/p?id=7#top");
/// ```
#[optimize(speed)]
#[must_use]
pub fn strip_tracking_params_bounded(raw: &str, extra_keys: &[&str]) -> String {
    let bounded = truncate_utf8_bytes(raw.trim(), MAX_BOUNDED_URL_LEN);
    let Ok(mut parsed) = Url::parse(bounded) else {
        return bounded.to_string();
    };
    if !matches!(parsed.scheme(), "http" | "https") || !has_non_empty_normalized_host(&parsed) {
        return bounded.to_string();
    }
    if parsed.query().is_none() {
        return truncate_utf8_bytes(parsed.as_str(), MAX_BOUNDED_URL_LEN).to_string();
    }

    let mut exact_extra = HashSet::new();
    let mut prefix_extra = Vec::new();
    for key in extra_keys {
        let cleaned = key
            .trim()
            .trim_start_matches(['?', '&'])
            .to_ascii_lowercase();
        if cleaned.is_empty() {
            continue;
        }
        if let Some(prefix) = cleaned.strip_suffix('*') {
            if !prefix.is_empty() {
                prefix_extra.push(prefix.to_string());
            }
        } else {
            exact_extra.insert(cleaned);
        }
    }

    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            let lower = k.to_ascii_lowercase();
            !is_tracking_param_lower(&lower)
                && !exact_extra.contains(&lower)
                && !prefix_extra.iter().any(|p| lower.starts_with(p))
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut serializer = parsed.query_pairs_mut();
        serializer.clear();
        for (k, v) in kept {
            serializer.append_pair(&k, &v);
        }
    }

    let out = String::from(parsed);
    if out.len() > MAX_BOUNDED_URL_LEN {
        truncate_utf8_bytes(&out, MAX_BOUNDED_URL_LEN).to_string()
    } else {
        out
    }
}

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn is_tracking_param(name: &str) -> bool {
    is_tracking_param_lower(&name.to_ascii_lowercase())
}

fn is_tracking_param_lower(lower: &str) -> bool {
    lower.starts_with("utm_") || TRACKING_PARAMS.contains(&lower)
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

    #[test]
    fn detects_crawl_traps_without_false_positives() {
        // Normal docs, articles, and shallow pagination stay clean.
        assert!(!is_crawl_trap(
            "https://docs.rs/tokio/latest/tokio/task/index.html"
        ));
        assert!(!is_crawl_trap(
            "https://example.com/2025/04/12/deep-dive-rust"
        ));
        assert!(!is_crawl_trap("https://example.com/blog/page/2"));
        assert!(!is_crawl_trap("https://example.com/p/51"));
        assert!(!is_crawl_trap(
            "https://example.com/search?q=rust&page=3&sort=date"
        ));
        assert!(!is_crawl_trap("https://example.com/archive?year=2025"));

        // Crawl traps.
        assert!(is_crawl_trap(
            "https://shop.test/items?filter=a&sort=price&color=red&size=large"
        ));
        assert!(is_crawl_trap("https://shop.test/items?tag=a&tag=b&tag=c"));
        assert!(is_crawl_trap(
            "https://site.test/calendar/events?month=2026-01"
        ));
        assert!(is_crawl_trap("https://site.test/events?year=2026&month=05"));
        assert!(is_crawl_trap("https://site.test/items?page=101"));
        assert!(is_crawl_trap("https://site.test/items/page/51"));
        assert!(is_crawl_trap("https://site.test/items/page/999"));
        assert!(is_crawl_trap("https://site.test/items?offset=5000"));
        assert!(is_crawl_trap("https://site.test/a/b/a/b/a/b"));
        assert!(is_crawl_trap("https://site.test/home;jsessionid=ABC123"));
        assert!(is_crawl_trap("https://site.test/home?PHPSESSID=xyz"));
        assert!(is_crawl_trap("https://site.test/post?replytocom=42"));
        assert!(is_crawl_trap("https://site.test/wiki?action=history"));
        assert!(is_crawl_trap(&format!(
            "https://site.test/{}",
            "x".repeat(MAX_CRAWL_URL_LEN + 10)
        )));
    }

    #[test]
    fn strip_tracking_params_bounded_handles_rules_and_cap() {
        let cleaned = strip_tracking_params_bounded(
            "https://example.com/go?redirect=https%3A%2F%2Fother.test&id=42&UTM_SOURCE=nl&pk_kwd=abc&custom_track=1#sec",
            &["pk_*", "?CUSTOM_TRACK"],
        );
        // Redirections are NOT followed; target stays intact as a normal param.
        assert_eq!(
            cleaned,
            "https://example.com/go?redirect=https%3A%2F%2Fother.test&id=42#sec"
        );

        let all_stripped = strip_tracking_params_bounded(
            "https://example.com/post?fbclid=1&mtm_cid=2",
            &["mtm_*"],
        );
        assert_eq!(all_stripped, "https://example.com/post");

        let huge = format!("https://example.com/p?utm_a=1&q={}", "a".repeat(8000));
        let bounded = strip_tracking_params_bounded(&huge, &[]);
        assert!(bounded.len() <= MAX_BOUNDED_URL_LEN);
        assert!(bounded.starts_with("https://example.com/p?"));

        assert_eq!(
            strip_tracking_params_bounded("not a url", &["foo"]),
            "not a url"
        );
    }

    #[test]
    fn url_provenance_isolates_linkless_fallbacks_and_merges_sources() {
        let mut real_a = UrlProvenance::new(false, "hn");
        let real_b = UrlProvenance::new(false, "lobsters");
        let fb_1 = UrlProvenance::new(true, "rss-a");
        let fb_2 = UrlProvenance::new(true, "rss-a");

        assert!(real_a.can_dedup_with(&real_b));
        assert!(!real_a.can_dedup_with(&fb_1));
        assert!(!fb_1.can_dedup_with(&fb_2));

        assert_ne!(
            fb_1.dedup_key("https://feed.test/", "guid-1"),
            fb_2.dedup_key("https://feed.test/", "guid-2")
        );
        assert_eq!(fb_1.dedup_key("https://feed.test/", "  "), None);
        assert_eq!(
            real_a.dedup_key("https://example.com/a/?utm_source=hn", "1"),
            real_b.dedup_key("https://example.com/a", "2")
        );

        real_a.merge_from(&real_b);
        real_a.merge_source("hn");
        assert_eq!(real_a.merged_sources, vec!["hn", "lobsters"]);
    }

    #[test]
    fn rejects_dot_only_and_empty_normalized_hosts() {
        for bad in ["https://./path", "https://.../a/b", "http://./"] {
            assert_eq!(canonicalize_url(bad, false), None, "canonicalize {bad}");
            assert_eq!(normalize_url_strip_tracking(bad), None, "normalize {bad}");
            assert_eq!(host_key(bad), None, "host_key {bad}");
            assert!(is_crawl_trap(bad), "is_crawl_trap {bad}");
        }
        assert_eq!(
            strip_tracking_params_bounded("https://./p?utm_source=x", &[]),
            "https://./p?utm_source=x"
        );
    }

    #[test]
    fn strip_tracking_params_bounded_is_linear_on_many_params() {
        let mut url = String::from("https://example.com/search?keep=1");
        for i in 0..200 {
            url.push_str(&format!("&pk_param_{i}=val{i}"));
        }
        let cleaned = strip_tracking_params_bounded(&url, &["pk_*"]);
        assert_eq!(cleaned, "https://example.com/search?keep=1");
    }
}

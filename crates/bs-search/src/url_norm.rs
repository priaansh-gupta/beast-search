#![forbid(unsafe_code)]
//! Tracking redirect unwrapping and canonical URL normalization.

use std::borrow::Cow;

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
};
use bs_core::traits::SearchHit;
use percent_encoding::percent_decode_str;
use url::Url;

const TRACKING_PARAMS: &[&str] = &[
    "fbclid",
    "gclid",
    "dclid",
    "gbraid",
    "wbraid",
    "mc_cid",
    "mc_eid",
    "msclkid",
    "yclid",
    "twclid",
    "ref_src",
    "ref_url",
    "mkt_tok",
    "_hsenc",
    "_hsmi",
    "igshid",
    "srsltid",
    "oly_anon_id",
    "oly_enc_id",
    "s_kwcid",
    "sc_cid",
    "_openstat",
    "rb_clickid",
    "wickedid",
    "vero_id",
    "vero_conv",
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
            if k == "u"
                && let Some(decoded) = decode_bing_u(&v)
            {
                return Some(decoded);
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

/// Removes outbound tracking query parameters (`utm_*`, `mtm_*`, `pk_*`,
/// `fbclid`, `gclid`, `msclkid`, `mc_cid`, `mc_eid`, `ref_src`, `igshid`, etc.)
/// while preserving meaningful query parameters and fragments.
///
/// Non-HTTP(S) or unparseable inputs are returned unchanged.
#[must_use]
pub fn strip_tracker_params(raw: &str) -> String {
    let trimmed = raw.trim();
    let Ok(mut parsed) = Url::parse(trimmed) else {
        return raw.to_string();
    };
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return raw.to_string();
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

    parsed.into()
}

/// Canonicalizes a destination URL by stripping tracking query parameters
/// (`utm_*`, `fbclid`, `gclid`, etc.), normalizing default ports, and
/// normalizing trailing slashes on non-root paths.
///
/// Returns `None` if `raw` is not a valid `http`/`https` URL.
#[must_use]
pub fn canonicalize_url(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    parsed.host_str()?;

    let non_empty_fragment = parsed
        .fragment()
        .filter(|f| !f.is_empty())
        .map(str::to_string);

    let stripped = strip_tracker_params(parsed.as_str());
    let mut normalized = bs_core::url_norm::normalize_url_strip_tracking(&stripped)?;
    if let Some(frag) = non_empty_fragment {
        normalized.push('#');
        normalized.push_str(&frag);
    }
    Some(normalized)
}

/// Extracts the normalized host (stripping leading `www.`) for domain checks.
#[must_use]
pub fn normalized_host(raw: &str) -> Option<String> {
    let parsed = Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    Some(host.strip_prefix("www.").unwrap_or(&host).to_string())
}

/// Parsed `site:<domain>[/<path_prefix>]` filter extracted from a search query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteFilter {
    /// Lowercase normalized domain without leading `www.` or trailing `.`.
    pub domain: String,
    /// Optional lowercase path prefix starting with `/` and without trailing `/`.
    pub path_prefix: Option<String>,
}

/// Extracts all positive `site:<domain_or_path_prefix>` filters from `query`.
///
/// Negated operators like `-site:example.com` are ignored.
#[must_use]
pub fn extract_site_filters(query: &str) -> Vec<SiteFilter> {
    let mut filters = Vec::new();
    for raw_token in query.split_whitespace() {
        let token =
            raw_token.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ';' | '"' | '\''));
        if token.starts_with('-') {
            continue;
        }
        let Some((prefix, rest)) = token.split_once(':') else {
            continue;
        };
        if !prefix.eq_ignore_ascii_case("site") {
            continue;
        }
        let stripped = rest
            .trim()
            .strip_prefix("https://")
            .or_else(|| rest.trim().strip_prefix("http://"))
            .unwrap_or(rest.trim());
        let (raw_domain, raw_path) = match stripped.split_once('/') {
            Some((d, p)) => (d, Some(p)),
            None => (stripped, None),
        };
        let lower_domain = raw_domain
            .to_ascii_lowercase()
            .trim_end_matches('.')
            .to_string();
        let domain = lower_domain
            .strip_prefix("www.")
            .unwrap_or(&lower_domain)
            .to_string();
        if domain.is_empty() {
            continue;
        }
        let path_prefix = raw_path.and_then(|p| {
            let trimmed = p.split(['?', '#']).next().unwrap_or(p).trim_matches('/');
            if trimmed.is_empty() {
                None
            } else {
                Some(format!("/{}", trimmed.to_ascii_lowercase()))
            }
        });
        filters.push(SiteFilter {
            domain,
            path_prefix,
        });
    }
    filters
}

/// Returns `true` if `raw_url` matches the given [`SiteFilter`].
#[must_use]
pub fn matches_site_filter(raw_url: &str, filter: &SiteFilter) -> bool {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(raw_host) = parsed.host_str() else {
        return false;
    };
    let lower_host = raw_host.to_ascii_lowercase();
    let host = lower_host.strip_prefix("www.").unwrap_or(&lower_host);
    let domain_matches = host == filter.domain
        || host
            .strip_suffix(filter.domain.as_str())
            .is_some_and(|prefix| prefix.ends_with('.'));
    if !domain_matches {
        return false;
    }
    if let Some(ref required_prefix) = filter.path_prefix {
        let path = parsed.path().to_ascii_lowercase();
        return path == *required_prefix
            || path
                .strip_prefix(required_prefix.as_str())
                .is_some_and(|rest| rest.starts_with('/'));
    }
    true
}

/// Returns `true` if `filters` is empty or `raw_url` matches at least one filter.
#[must_use]
pub fn matches_any_site_filter(raw_url: &str, filters: &[SiteFilter]) -> bool {
    filters.is_empty() || filters.iter().any(|f| matches_site_filter(raw_url, f))
}

/// Returns `true` if `raw_url` matches a domain rule supporting exact domains
/// (`example.com`), subdomain wildcards (`*.example.com`), and optional path
/// prefixes (`example.com/docs`, `*.example.com/api/v1`).
///
/// Plain domains (`example.com`) match both the apex domain and its subdomains.
/// Wildcard rules (`*.example.com`) match subdomains only (not the bare apex).
/// Leading `http://`, `https://`, `www.`, and trailing `.` are normalized away.
#[must_use]
pub fn matches_domain_rule(raw_url: &str, rule: &str) -> bool {
    let trimmed_rule = rule.trim();
    if trimmed_rule.is_empty() {
        return false;
    }

    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(raw_host) = parsed.host_str() else {
        return false;
    };
    let lower_host = raw_host.to_ascii_lowercase();
    let host = lower_host.trim_end_matches('.');
    let host_no_www = host.strip_prefix("www.").unwrap_or(host);

    let stripped = trimmed_rule
        .strip_prefix("https://")
        .or_else(|| trimmed_rule.strip_prefix("http://"))
        .unwrap_or(trimmed_rule);
    let (raw_domain, raw_path) = match stripped.split_once('/') {
        Some((d, p)) => (d, Some(p)),
        None => (stripped, None),
    };

    let lower_domain = raw_domain.trim().to_ascii_lowercase();
    let lower_domain = lower_domain.trim_end_matches('.');
    if lower_domain.is_empty() {
        return false;
    }

    let domain_matches = if let Some(base) = lower_domain.strip_prefix("*.") {
        let base = base.strip_prefix("www.").unwrap_or(base);
        !base.is_empty()
            && host
                .strip_suffix(base)
                .is_some_and(|prefix| prefix.ends_with('.'))
    } else {
        let base = lower_domain.strip_prefix("www.").unwrap_or(lower_domain);
        !base.is_empty()
            && (host_no_www == base
                || host_no_www
                    .strip_suffix(base)
                    .is_some_and(|prefix| prefix.ends_with('.')))
    };

    if !domain_matches {
        return false;
    }

    if let Some(p) = raw_path {
        let clean = p.split(['?', '#']).next().unwrap_or(p).trim_matches('/');
        if !clean.is_empty() {
            let required_prefix = format!("/{}", clean.to_ascii_lowercase());
            let path = parsed.path().to_ascii_lowercase();
            return path == required_prefix
                || path
                    .strip_prefix(required_prefix.as_str())
                    .is_some_and(|rest| rest.starts_with('/'));
        }
    }

    true
}

/// Filters `hits` using `include_domains` and `exclude_domains` rules parsed by
/// [`matches_domain_rule`].
///
/// When `include_domains` is non-empty, a hit must match at least one include
/// rule. Any hit matching an exclude rule is always removed (exclude wins).
#[must_use]
pub fn filter_results_by_domains<S: AsRef<str>>(
    hits: &[SearchHit],
    include_domains: &[S],
    exclude_domains: &[S],
) -> Vec<SearchHit> {
    let has_includes = include_domains
        .iter()
        .any(|r| !r.as_ref().trim().is_empty());
    hits.iter()
        .filter(|hit| {
            let included = !has_includes
                || include_domains
                    .iter()
                    .any(|rule| matches_domain_rule(&hit.url, rule.as_ref()));
            let excluded = exclude_domains
                .iter()
                .any(|rule| matches_domain_rule(&hit.url, rule.as_ref()));
            included && !excluded
        })
        .cloned()
        .collect()
}

fn is_tracking_param(key: &str) -> bool {
    let lower: Cow<'_, str> = if key.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(key.to_ascii_lowercase())
    } else {
        Cow::Borrowed(key)
    };
    lower.starts_with("utm_")
        || lower.starts_with("mtm_")
        || lower.starts_with("pk_")
        || TRACKING_PARAMS.contains(&lower.as_ref())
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

    #[test]
    fn site_filter_drops_offsite_and_enforces_path_prefix() {
        let domain_filters = extract_site_filters("rust async site:doc.rust-lang.org");
        assert_eq!(domain_filters.len(), 1);
        assert!(matches_any_site_filter(
            "https://doc.rust-lang.org/std/index.html",
            &domain_filters
        ));
        assert!(matches_any_site_filter(
            "https://sub.doc.rust-lang.org/book/",
            &domain_filters
        ));
        assert!(!matches_any_site_filter(
            "https://www.geeksforgeeks.org/rust/",
            &domain_filters
        ));
        assert!(!matches_any_site_filter(
            "https://fake-doc.rust-lang.org/",
            &domain_filters
        ));

        let path_filters = extract_site_filters("rust engineer site:linkedin.com/jobs");
        assert_eq!(path_filters.len(), 1);
        assert_eq!(path_filters[0].domain, "linkedin.com");
        assert_eq!(path_filters[0].path_prefix.as_deref(), Some("/jobs"));
        assert!(matches_any_site_filter(
            "https://www.linkedin.com/jobs/view/12345",
            &path_filters
        ));
        assert!(matches_any_site_filter(
            "https://in.linkedin.com/jobs",
            &path_filters
        ));
        assert!(!matches_any_site_filter(
            "https://www.linkedin.com/in/someone",
            &path_filters
        ));
        assert!(!matches_any_site_filter(
            "https://www.linkedin.com/jobsboard/123",
            &path_filters
        ));
        assert!(!matches_any_site_filter(
            "https://www.geeksforgeeks.org/jobs/",
            &path_filters
        ));

        // Negated -site: is ignored as a positive filter.
        assert!(extract_site_filters("rust -site:pinterest.com").is_empty());

        // Multiple site: operators act as OR.
        let or_filters = extract_site_filters("(site:github.com OR site:gitlab.com) rust");
        assert_eq!(or_filters.len(), 2);
        assert!(matches_any_site_filter(
            "https://github.com/rust-lang/rust",
            &or_filters
        ));
        assert!(matches_any_site_filter(
            "https://gitlab.com/group/project",
            &or_filters
        ));
        assert!(!matches_any_site_filter(
            "https://geeksforgeeks.org/rust",
            &or_filters
        ));
    }

    #[test]
    fn strip_tracker_params_preserves_meaningful_query_and_fragment() {
        let cleaned = strip_tracker_params(
            "https://example.com/search?q=rust&utm_source=news&UTM_CAMPAIGN=fall&fbclid=1&gclid=2&msclkid=3&mc_cid=4&mc_eid=5&ref_src=tw&igshid=6&page=2#results",
        );
        assert_eq!(cleaned, "https://example.com/search?q=rust&page=2#results");

        // All-tracking query drops the '?' cleanly.
        assert_eq!(
            strip_tracker_params("https://example.com/post?utm_medium=cpc&fbclid=abc"),
            "https://example.com/post"
        );

        // Non-HTTP(S) / invalid input passes through untouched.
        assert_eq!(strip_tracker_params("not a url"), "not a url");
        assert_eq!(
            strip_tracker_params("mailto:test@example.com?utm_source=x"),
            "mailto:test@example.com?utm_source=x"
        );
    }

    #[test]
    fn domain_rules_support_wildcards_and_path_prefixes() {
        // Wildcard matches subdomains only, not apex or suffix lookalikes.
        assert!(matches_domain_rule(
            "https://docs.example.com/guide",
            "*.example.com"
        ));
        assert!(matches_domain_rule(
            "https://a.b.example.com/",
            "*.example.com"
        ));
        assert!(!matches_domain_rule(
            "https://example.com/guide",
            "*.example.com"
        ));
        assert!(!matches_domain_rule(
            "https://evil-example.com/guide",
            "*.example.com"
        ));

        // Wildcard + path prefix boundary safety.
        assert!(matches_domain_rule(
            "https://api.example.com/v2/users",
            "*.example.com/v2"
        ));
        assert!(!matches_domain_rule(
            "https://api.example.com/v20/users",
            "*.example.com/v2"
        ));

        // Plain domain matches apex and subdomains.
        assert!(matches_domain_rule(
            "https://example.com/docs",
            "example.com/docs"
        ));
        assert!(matches_domain_rule(
            "https://www.example.com/docs/intro",
            "example.com/docs"
        ));
        assert!(!matches_domain_rule(
            "https://example.com/blog",
            "example.com/docs"
        ));
    }

    #[test]
    fn filter_results_by_domains_applies_include_and_exclude() {
        let mk = |url: &str| SearchHit {
            title: url.to_string(),
            url: url.to_string(),
            snippet: String::new(),
            engine: "test".to_string(),
            score: 1.0,
        };
        let hits = vec![
            mk("https://docs.rust-lang.org/std/"),
            mk("https://docs.rust-lang.org/nightly/"),
            mk("https://github.com/rust-lang/rust"),
            mk("https://spam.example.com/rust"),
        ];

        let filtered = filter_results_by_domains(
            &hits,
            &["*.rust-lang.org", "github.com/rust-lang"],
            &["docs.rust-lang.org/nightly"],
        );
        let urls: Vec<&str> = filtered.iter().map(|h| h.url.as_str()).collect();
        assert_eq!(
            urls,
            vec![
                "https://docs.rust-lang.org/std/",
                "https://github.com/rust-lang/rust",
            ]
        );
    }
}

#![forbid(unsafe_code)]
//! Technical SEO helpers: `hreflang` reciprocity, redirect-chain summaries,
//! SimHash 64-bit near-duplicate detection, and `#id` fragment anchor checking.

use std::collections::{BTreeMap, BTreeSet};

use bs_extract::Selector;
use serde::{Deserialize, Serialize};
use url::Url;

/// A single `<link rel="alternate" hreflang="..." href="...">` annotation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HreflangEntry {
    /// Page URL declaring the annotation.
    pub page_url: String,
    /// Raw `hreflang` language/region tag.
    pub lang: String,
    /// Resolved target URL.
    pub href: String,
}

/// Classification of an `hreflang` reciprocity or syntax issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HreflangIssueKind {
    /// Target page was crawled and did not link back to the source page.
    MissingReturnTag,
    /// Target page was not present in the crawled page map.
    TargetNotCrawled,
    /// `hreflang` value is not `x-default` or a valid BCP-47-like tag.
    InvalidLangCode,
    /// Page declares alternates but lacks a self-referencing `hreflang` tag.
    SelfReferenceMissing,
}

/// A single `hreflang` validation finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HreflangReciprocityIssue {
    /// Source page declaring the tag.
    pub source_url: String,
    /// Referenced alternate URL.
    pub target_url: String,
    /// `hreflang` value on the source tag.
    pub lang: String,
    /// Finding kind.
    pub kind: HreflangIssueKind,
}

/// Summary report from checking `hreflang` return-tag reciprocity across pages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HreflangReport {
    /// Total `hreflang` links evaluated.
    pub total_links: usize,
    /// Count of verified bidirectional (reciprocal) pairs.
    pub reciprocal_pairs: usize,
    /// All detected reciprocity, coverage, or syntax issues.
    pub issues: Vec<HreflangReciprocityIssue>,
}

/// Extracts `<link rel="alternate" hreflang="..." href="...">` entries from a parsed page.
#[must_use]
pub fn extract_hreflang_links(sel: &Selector, page_url: &str) -> Vec<HreflangEntry> {
    let base = Url::parse(page_url).ok();
    let Ok(elements) = sel.css("link[rel='alternate'][hreflang][href]") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for el in elements {
        let Some(lang) = el.attr("hreflang").map(str::trim) else {
            continue;
        };
        let Some(raw_href) = el.attr("href").map(str::trim) else {
            continue;
        };
        if lang.is_empty() || raw_href.is_empty() {
            continue;
        }
        let href = base
            .as_ref()
            .and_then(|b| b.join(raw_href).ok())
            .map_or_else(|| raw_href.to_string(), |u| u.to_string());
        out.push(HreflangEntry {
            page_url: page_url.to_string(),
            lang: lang.to_string(),
            href,
        });
    }
    out
}

/// Validates `hreflang` syntax, self-references, and bidirectional return tags.
#[must_use]
pub fn check_hreflang_reciprocity(pages: &BTreeMap<String, Vec<HreflangEntry>>) -> HreflangReport {
    let mut report = HreflangReport::default();

    // Normalized URL -> original URL map and target sets for O(log n) lookups.
    let mut norm_targets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (page, entries) in pages {
        let src_norm = normalize_url_key(page);
        let targets = norm_targets.entry(src_norm).or_default();
        for entry in entries {
            targets.insert(normalize_url_key(&entry.href));
        }
    }

    let mut counted_pairs: BTreeSet<(String, String)> = BTreeSet::new();

    for (page, entries) in pages {
        if entries.is_empty() {
            continue;
        }
        let src_norm = normalize_url_key(page);
        let mut has_self = false;

        for entry in entries {
            report.total_links += 1;

            if !is_valid_hreflang_tag(&entry.lang) {
                report.issues.push(HreflangReciprocityIssue {
                    source_url: page.clone(),
                    target_url: entry.href.clone(),
                    lang: entry.lang.clone(),
                    kind: HreflangIssueKind::InvalidLangCode,
                });
            }

            let dst_norm = normalize_url_key(&entry.href);
            if dst_norm == src_norm {
                has_self = true;
                continue;
            }

            match norm_targets.get(&dst_norm) {
                None => {
                    report.issues.push(HreflangReciprocityIssue {
                        source_url: page.clone(),
                        target_url: entry.href.clone(),
                        lang: entry.lang.clone(),
                        kind: HreflangIssueKind::TargetNotCrawled,
                    });
                }
                Some(dst_links) if dst_links.contains(&src_norm) => {
                    let pair = if src_norm <= dst_norm {
                        (src_norm.clone(), dst_norm)
                    } else {
                        (dst_norm, src_norm.clone())
                    };
                    if counted_pairs.insert(pair) {
                        report.reciprocal_pairs += 1;
                    }
                }
                Some(_) => {
                    report.issues.push(HreflangReciprocityIssue {
                        source_url: page.clone(),
                        target_url: entry.href.clone(),
                        lang: entry.lang.clone(),
                        kind: HreflangIssueKind::MissingReturnTag,
                    });
                }
            }
        }

        if !has_self {
            report.issues.push(HreflangReciprocityIssue {
                source_url: page.clone(),
                target_url: page.clone(),
                lang: String::new(),
                kind: HreflangIssueKind::SelfReferenceMissing,
            });
        }
    }

    report
}

fn normalize_url_key(raw: &str) -> String {
    if let Ok(mut u) = Url::parse(raw.trim()) {
        u.set_fragment(None);
        let mut s = u.to_string();
        if s.ends_with('/') && u.path() != "/" {
            s.pop();
        }
        return s;
    }
    raw.trim().trim_end_matches('/').to_string()
}

fn is_valid_hreflang_tag(tag: &str) -> bool {
    let lower = tag.trim().to_ascii_lowercase();
    if lower == "x-default" {
        return true;
    }
    let mut parts = lower.split('-');
    let Some(lang) = parts.next() else {
        return false;
    };
    if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    for sub in parts {
        if sub.is_empty() || sub.len() > 8 || !sub.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return false;
        }
    }
    true
}

/// A single HTTP response hop in a redirect chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedirectHop {
    /// Request URL at this hop.
    pub url: String,
    /// HTTP status code returned by this hop.
    pub status: u16,
}

/// Condensed summary of a redirect chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedirectChainSummary {
    /// Number of redirect transitions before the final response.
    pub hops: usize,
    /// Whether any URL appeared more than once in the chain.
    pub has_loop: bool,
    /// Whether any redirect hop used a temporary status (`302`, `303`, `307`).
    pub is_temporary: bool,
    /// Final resolved URL.
    pub final_url: String,
    /// Final HTTP status code.
    pub final_status: u16,
    /// Original ordered chain.
    pub chain: Vec<RedirectHop>,
}

/// Summarizes an ordered slice of HTTP redirect hops.
#[must_use]
pub fn summarize_redirect_chain(chain: &[RedirectHop]) -> RedirectChainSummary {
    if chain.is_empty() {
        return RedirectChainSummary {
            hops: 0,
            has_loop: false,
            is_temporary: false,
            final_url: String::new(),
            final_status: 0,
            chain: Vec::new(),
        };
    }

    let mut seen = BTreeSet::new();
    let mut has_loop = false;
    let mut is_temporary = false;

    for hop in chain {
        if !seen.insert(normalize_url_key(&hop.url)) {
            has_loop = true;
        }
        if matches!(hop.status, 302 | 303 | 307) {
            is_temporary = true;
        }
    }

    let last = &chain[chain.len() - 1];
    RedirectChainSummary {
        hops: chain.len().saturating_sub(1),
        has_loop,
        is_temporary,
        final_url: last.url.clone(),
        final_status: last.status,
        chain: chain.to_vec(),
    }
}

/// Pair of pages flagged as near-duplicates via 64-bit SimHash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NearDuplicatePair {
    /// First page URL.
    pub url_a: String,
    /// Second page URL.
    pub url_b: String,
    /// Hamming distance in bits (`0..=64`).
    pub hamming_distance: u32,
    /// Normalized similarity (`1.0 - distance / 64.0`).
    pub similarity: f64,
}

/// Computes a deterministic 64-bit SimHash over lowercase alphanumeric tokens.
#[must_use]
pub fn compute_simhash64(text: &str) -> u64 {
    let mut weights = [0i64; 64];
    let mut token_count = 0usize;

    for token in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
    {
        token_count += 1;
        let h = fnv1a_64_lower(token);
        for (bit, slot) in weights.iter_mut().enumerate() {
            if ((h >> bit) & 1) == 1 {
                *slot += 1;
            } else {
                *slot -= 1;
            }
        }
    }

    if token_count == 0 {
        return 0;
    }

    let mut fingerprint = 0u64;
    for (bit, &w) in weights.iter().enumerate() {
        if w > 0 {
            fingerprint |= 1u64 << bit;
        }
    }
    fingerprint
}

/// Computes the Hamming distance (number of differing bits) between two 64-bit SimHashes.
#[must_use]
pub const fn simhash_hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Detects near-duplicate page pairs whose SimHash Hamming distance is `<= max_distance`.
#[must_use]
pub fn detect_near_duplicates(
    pages: &[(String, String)],
    max_distance: u32,
) -> Vec<NearDuplicatePair> {
    let hashes: Vec<(&str, u64)> = pages
        .iter()
        .map(|(url, text)| (url.as_str(), compute_simhash64(text)))
        .collect();

    let mut pairs = Vec::new();
    for i in 0..hashes.len() {
        for j in (i + 1)..hashes.len() {
            let dist = simhash_hamming_distance(hashes[i].1, hashes[j].1);
            if dist <= max_distance {
                pairs.push(NearDuplicatePair {
                    url_a: hashes[i].0.to_string(),
                    url_b: hashes[j].0.to_string(),
                    hamming_distance: dist,
                    similarity: 1.0 - (f64::from(dist) / 64.0),
                });
            }
        }
    }

    pairs.sort_by(|a, b| {
        a.hamming_distance
            .cmp(&b.hamming_distance)
            .then_with(|| a.url_a.cmp(&b.url_a))
            .then_with(|| a.url_b.cmp(&b.url_b))
    });
    pairs
}

fn fnv1a_64_lower(token: &str) -> u64 {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = FNV_OFFSET;
    for b in token.bytes() {
        hash ^= u64::from(b.to_ascii_lowercase());
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Result of checking internal `#fragment` anchor links against document IDs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchorCheckReport {
    /// Total internal fragment links examined (excluding bare `#` and `#top`).
    pub total_fragment_links: usize,
    /// Fragment links whose target ID exists in the document.
    pub valid_links: usize,
    /// Deduplicated missing fragment target IDs (without leading `#`).
    pub broken_anchors: Vec<String>,
}

/// Verifies that internal `<a href="#section">` targets exist as element `id`s or `<a name>`.
#[must_use]
pub fn check_fragment_anchors(sel: &Selector) -> AnchorCheckReport {
    let mut targets: BTreeSet<String> = BTreeSet::new();

    if let Ok(elements) = sel.css("[id]") {
        for el in elements {
            if let Some(id) = el.attr("id").map(str::trim)
                && !id.is_empty()
            {
                targets.insert(id.to_string());
            }
        }
    }
    if let Ok(elements) = sel.css("a[name]") {
        for el in elements {
            if let Some(name) = el.attr("name").map(str::trim)
                && !name.is_empty()
            {
                targets.insert(name.to_string());
            }
        }
    }

    let mut report = AnchorCheckReport::default();
    let mut seen_broken: BTreeSet<String> = BTreeSet::new();

    let Ok(links) = sel.css("a[href^='#']") else {
        return report;
    };
    for el in links {
        let Some(href) = el.attr("href").map(str::trim) else {
            continue;
        };
        let Some(frag) = href.strip_prefix('#') else {
            continue;
        };
        if frag.is_empty() || frag.eq_ignore_ascii_case("top") {
            continue;
        }
        let decoded = percent_decode_minimal(frag);
        report.total_fragment_links += 1;
        if targets.contains(&decoded) || targets.contains(frag) {
            report.valid_links += 1;
        } else if seen_broken.insert(decoded.clone()) {
            report.broken_anchors.push(decoded);
        }
    }

    report
}

fn percent_decode_minimal(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hreflang_reciprocity_detects_missing_return_and_self_ref() {
        let mut pages = BTreeMap::new();
        pages.insert(
            "https://example.com/en/".to_string(),
            vec![
                HreflangEntry {
                    page_url: "https://example.com/en/".to_string(),
                    lang: "en".to_string(),
                    href: "https://example.com/en/".to_string(),
                },
                HreflangEntry {
                    page_url: "https://example.com/en/".to_string(),
                    lang: "fr".to_string(),
                    href: "https://example.com/fr/".to_string(),
                },
                HreflangEntry {
                    page_url: "https://example.com/en/".to_string(),
                    lang: "de".to_string(),
                    href: "https://example.com/de/".to_string(),
                },
            ],
        );
        pages.insert(
            "https://example.com/fr/".to_string(),
            vec![
                HreflangEntry {
                    page_url: "https://example.com/fr/".to_string(),
                    lang: "fr".to_string(),
                    href: "https://example.com/fr/".to_string(),
                },
                HreflangEntry {
                    page_url: "https://example.com/fr/".to_string(),
                    lang: "en".to_string(),
                    href: "https://example.com/en/".to_string(),
                },
            ],
        );
        pages.insert(
            "https://example.com/de/".to_string(),
            vec![HreflangEntry {
                page_url: "https://example.com/de/".to_string(),
                lang: "invalid_lang".to_string(),
                href: "https://example.com/es/".to_string(),
            }],
        );

        let report = check_hreflang_reciprocity(&pages);
        assert_eq!(report.total_links, 6);
        assert_eq!(report.reciprocal_pairs, 1);
        assert!(report.issues.iter().any(
            |i| i.kind == HreflangIssueKind::MissingReturnTag && i.target_url.ends_with("/de/")
        ));
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.kind == HreflangIssueKind::InvalidLangCode)
        );
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.kind == HreflangIssueKind::TargetNotCrawled)
        );
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.kind == HreflangIssueKind::SelfReferenceMissing
                    && i.source_url.ends_with("/de/"))
        );
    }

    #[test]
    fn redirect_chain_summary_flags_temporary_and_loop() {
        let hops = vec![
            RedirectHop {
                url: "http://example.com/a".to_string(),
                status: 301,
            },
            RedirectHop {
                url: "https://example.com/b".to_string(),
                status: 302,
            },
            RedirectHop {
                url: "http://example.com/a".to_string(),
                status: 200,
            },
        ];
        let summary = summarize_redirect_chain(&hops);
        assert_eq!(summary.hops, 2);
        assert!(summary.is_temporary);
        assert!(summary.has_loop);
        assert_eq!(summary.final_status, 200);
        assert_eq!(summary.final_url, "http://example.com/a");
    }

    #[test]
    fn simhash_detects_near_duplicates_and_separates_unrelated() {
        let doc_a = "rust systems programming language memory safety zero cost abstractions fast reliable concurrent software";
        let doc_b = "rust systems programming language memory safety zero cost abstractions fast reliable concurrent apps";
        let doc_c =
            "tropical banana mango smoothie recipe blend ice yogurt honey fresh mint leaves";

        let h_a = compute_simhash64(doc_a);
        let h_b = compute_simhash64(doc_b);
        let h_c = compute_simhash64(doc_c);
        assert!(simhash_hamming_distance(h_a, h_b) < simhash_hamming_distance(h_a, h_c));

        let pages = vec![
            ("https://example.com/a".to_string(), doc_a.to_string()),
            ("https://example.com/b".to_string(), doc_b.to_string()),
            ("https://example.com/c".to_string(), doc_c.to_string()),
        ];
        let dups = detect_near_duplicates(&pages, 10);
        assert_eq!(dups.len(), 1);
        assert_eq!(dups[0].url_a, "https://example.com/a");
        assert_eq!(dups[0].url_b, "https://example.com/b");
        assert!(dups[0].similarity > 0.8);
    }

    #[test]
    fn fragment_anchor_checker_finds_broken_ids() {
        let html = r##"
            <html><body>
                <nav>
                    <a href="#intro">Intro</a>
                    <a href="#legacy">Legacy</a>
                    <a href="#missing-section">Missing</a>
                    <a href="#missing-section">Missing Again</a>
                    <a href="#top">Top</a>
                    <a href="#">Empty</a>
                </nav>
                <h1 id="intro">Introduction</h1>
                <a name="legacy"></a>
            </body></html>
        "##;
        let sel = Selector::parse_bytes(html.as_bytes(), "https://example.com/", None);
        let report = check_fragment_anchors(&sel);
        assert_eq!(report.total_fragment_links, 4);
        assert_eq!(report.valid_links, 2);
        assert_eq!(report.broken_anchors, vec!["missing-section"]);
    }
}

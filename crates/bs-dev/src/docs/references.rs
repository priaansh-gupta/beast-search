#![forbid(unsafe_code)]
//! Zero-key lookup entries and URL builders for developer docs, CLI references,
//! embedded/hardware tooling, and math sequences (`DevDocs`, `tldr-pages`, `drive-rs`, `probe-rs`, `OEIS`).

use serde::{Deserialize, Serialize};

/// Compact zero-key documentation or package reference entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceSource {
    /// Stable lowercase slug identifier.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Category (`docs`, `cli`, `rust`, `embedded`, `math`).
    pub category: &'static str,
    /// Canonical homepage or docs URL.
    pub url: &'static str,
    /// True when no API key is required.
    pub zero_key: bool,
    /// Concise summary.
    pub summary: &'static str,
}

/// Curated zero-key documentation and tooling references.
pub const CURATED_DOC_PKG_REFERENCES: &[ReferenceSource] = &[
    ReferenceSource {
        id: "devdocs",
        name: "DevDocs",
        category: "docs",
        url: "https://devdocs.io/",
        zero_key: true,
        summary: "Fast, searchable multi-language API documentation browser.",
    },
    ReferenceSource {
        id: "tldr-pages",
        name: "tldr-pages",
        category: "cli",
        url: "https://github.com/tldr-pages/tldr",
        zero_key: true,
        summary: "Concise, example-first community cheat sheets for console commands.",
    },
    ReferenceSource {
        id: "drive-rs",
        name: "drive-rs",
        category: "rust",
        url: "https://github.com/nicholasjng/drive-rs",
        zero_key: true,
        summary: "Rust crate and tooling reference for Google Drive / drive-rs.",
    },
    ReferenceSource {
        id: "probe-rs",
        name: "probe-rs",
        category: "embedded",
        url: "https://probe.rs/",
        zero_key: true,
        summary: "Modern embedded debugging and flashing toolkit written in Rust.",
    },
    ReferenceSource {
        id: "oeis",
        name: "OEIS",
        category: "math",
        url: "https://oeis.org/",
        zero_key: true,
        summary: "On-Line Encyclopedia of Integer Sequences with zero-key JSON search.",
    },
];

/// Returns all curated zero-key documentation and package references.
#[must_use]
#[optimize(size)]
pub const fn curated_doc_and_pkg_references() -> &'static [ReferenceSource] {
    CURATED_DOC_PKG_REFERENCES
}

/// Looks up a curated doc/pkg reference by exact ID or case-insensitive name substring.
#[must_use]
#[optimize(size)]
pub fn lookup_doc_pkg_reference(id_or_name: &str) -> Option<&'static ReferenceSource> {
    let needle = id_or_name.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    CURATED_DOC_PKG_REFERENCES
        .iter()
        .find(|r| r.id.eq_ignore_ascii_case(&needle) || r.name.eq_ignore_ascii_case(&needle))
        .or_else(|| {
            CURATED_DOC_PKG_REFERENCES
                .iter()
                .find(|r| r.id.contains(&needle) || r.name.to_ascii_lowercase().contains(&needle))
        })
}

/// Builds a DevDocs URL for an optional doc slug (e.g. `"rust"`) and search query.
#[must_use]
pub fn devdocs_url(slug: Option<&str>, query: &str) -> String {
    let clean_slug = slug.map(str::trim).filter(|s| !s.is_empty());
    let q: String = url::form_urlencoded::byte_serialize(query.trim().as_bytes()).collect();
    match (clean_slug, q.is_empty()) {
        (Some(s), true) => format!("https://devdocs.io/{s}/"),
        (Some(s), false) => format!("https://devdocs.io/{s}/#q={q}"),
        (None, true) => "https://devdocs.io/".to_string(),
        (None, false) => format!("https://devdocs.io/#q={q}"),
    }
}

/// Builds the raw GitHub Markdown URL for a `tldr-pages` entry (default platform: `"common"`).
#[must_use]
pub fn tldr_page_url(command: &str, platform: Option<&str>) -> String {
    let plat = platform
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("common")
        .to_ascii_lowercase();
    let cmd = command.trim().to_ascii_lowercase().replace(' ', "-");
    format!("https://raw.githubusercontent.com/tldr-pages/tldr/main/pages/{plat}/{cmd}.md")
}

/// Builds a `probe-rs` documentation URL for an optional topic path.
#[must_use]
pub fn probe_rs_docs_url(topic: &str) -> String {
    let clean = topic.trim().trim_matches('/');
    if clean.is_empty() {
        "https://probe.rs/docs/".to_string()
    } else {
        format!("https://probe.rs/docs/{clean}/")
    }
}

/// Builds a zero-key OEIS JSON search URL for a query or comma-separated sequence terms.
#[must_use]
pub fn oeis_search_url(query: &str) -> String {
    let q: String = url::form_urlencoded::byte_serialize(query.trim().as_bytes()).collect();
    format!("https://oeis.org/search?fmt=json&q={q}")
}

/// Builds a direct OEIS sequence URL (normalizing e.g. `"45"` or `"a45"` to `"A000045"`).
#[must_use]
pub fn oeis_sequence_url(id: &str) -> Option<String> {
    let trimmed = id.trim();
    let digits_str = trimmed
        .strip_prefix('A')
        .or_else(|| trimmed.strip_prefix('a'))
        .unwrap_or(trimmed);
    if digits_str.is_empty() || !digits_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let num: u32 = digits_str.parse().ok()?;
    Some(format!("https://oeis.org/A{num:06}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_all_five_zero_key_references() {
        for id in ["devdocs", "tldr-pages", "drive-rs", "probe-rs", "oeis"] {
            let r = lookup_doc_pkg_reference(id).expect("reference must exist");
            assert!(r.zero_key);
            assert!(r.url.starts_with("https://"));
        }
    }

    #[test]
    fn builds_devdocs_tldr_probe_and_oeis_urls() {
        assert_eq!(
            devdocs_url(Some("rust"), "Iterator"),
            "https://devdocs.io/rust/#q=Iterator"
        );
        assert_eq!(devdocs_url(None, "grid"), "https://devdocs.io/#q=grid");
        assert_eq!(
            tldr_page_url("rg", None),
            "https://raw.githubusercontent.com/tldr-pages/tldr/main/pages/common/rg.md"
        );
        assert_eq!(
            tldr_page_url("tar", Some("linux")),
            "https://raw.githubusercontent.com/tldr-pages/tldr/main/pages/linux/tar.md"
        );
        assert_eq!(
            probe_rs_docs_url("overview/about"),
            "https://probe.rs/docs/overview/about/"
        );
        assert_eq!(
            oeis_search_url("0,1,1,2,3,5"),
            "https://oeis.org/search?fmt=json&q=0%2C1%2C1%2C2%2C3%2C5"
        );
        assert_eq!(
            oeis_sequence_url("a45").as_deref(),
            Some("https://oeis.org/A000045")
        );
        assert_eq!(
            oeis_sequence_url("A000045").as_deref(),
            Some("https://oeis.org/A000045")
        );
        assert!(oeis_sequence_url("not-a-seq").is_none());
    }
}

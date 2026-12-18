//! Library/version documentation URL resolution across major developer ecosystems:
//! `docs.rs`, MDN, PyPI/ReadTheDocs, npm/GitHub, `pkg.go.dev`, and RFC Editor.

use serde::{Deserialize, Serialize};

/// Supported documentation ecosystems for target URL resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocEcosystem {
    /// Rust crates (`docs.rs`).
    DocsRs,
    /// Web platform APIs (MDN Web Docs).
    Mdn,
    /// Python packages (PyPI / ReadTheDocs).
    Pypi,
    /// JavaScript/TypeScript packages (npm / GitHub).
    Npm,
    /// Go modules (`pkg.go.dev`).
    Go,
    /// IETF RFCs (`rfc-editor.org`).
    Rfc,
}

/// Candidate documentation source URL derived from a library/version query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocSource {
    /// Ecosystem that owns this target.
    pub ecosystem: DocEcosystem,
    /// Target URL to fetch.
    pub url: String,
    /// Optional `/llms.txt` discovery URL on the same host.
    pub llms_url: Option<String>,
    /// Short label describing the source.
    pub label: String,
}

/// Resolves candidate documentation URLs for `library`, optional `version`, and `ecosystem`.
#[must_use]
pub fn resolve_doc_targets(
    library: &str,
    version: Option<&str>,
    ecosystem: DocEcosystem,
) -> Vec<DocSource> {
    let lib = library.trim();
    let ver = version.map(str::trim).filter(|v| !v.is_empty());
    let enc = url::form_urlencoded::byte_serialize(lib.as_bytes()).collect::<String>();

    match ecosystem {
        DocEcosystem::DocsRs => {
            let v = ver.unwrap_or("latest");
            let crate_slug = lib.replace('-', "_");
            vec![DocSource {
                ecosystem,
                url: format!("https://docs.rs/{lib}/{v}/{crate_slug}/"),
                llms_url: None,
                label: format!("docs.rs/{lib}/{v}"),
            }]
        }
        DocEcosystem::Mdn => vec![DocSource {
            ecosystem,
            url: format!("https://developer.mozilla.org/en-US/search?q={enc}"),
            llms_url: Some("https://developer.mozilla.org/llms.txt".to_string()),
            label: format!("MDN: {lib}"),
        }],
        DocEcosystem::Pypi => {
            let rtd_slug = lib.to_ascii_lowercase().replace('_', "-");
            let rtd_ver = ver.unwrap_or("latest");
            vec![
                DocSource {
                    ecosystem,
                    url: format!("https://{rtd_slug}.readthedocs.io/en/{rtd_ver}/"),
                    llms_url: Some(format!("https://{rtd_slug}.readthedocs.io/llms.txt")),
                    label: format!("ReadTheDocs: {lib}"),
                },
                DocSource {
                    ecosystem,
                    url: format!("https://pypi.org/pypi/{enc}/json"),
                    llms_url: None,
                    label: format!("PyPI: {lib}"),
                },
            ]
        }
        DocEcosystem::Npm => {
            let slug = if let Some(v) = ver {
                format!("{lib}/{v}")
            } else {
                lib.to_string()
            };
            vec![DocSource {
                ecosystem,
                url: format!("https://registry.npmjs.org/{slug}"),
                llms_url: None,
                label: format!("npm: {lib}"),
            }]
        }
        DocEcosystem::Go => {
            let path = if let Some(v) = ver {
                format!("{lib}@{v}")
            } else {
                lib.to_string()
            };
            vec![DocSource {
                ecosystem,
                url: format!("https://pkg.go.dev/{path}"),
                llms_url: None,
                label: format!("pkg.go.dev: {path}"),
            }]
        }
        DocEcosystem::Rfc => {
            let digits: String = lib.chars().filter(char::is_ascii_digit).collect();
            let rfc_url = if !digits.is_empty() {
                format!("https://www.rfc-editor.org/rfc/rfc{digits}.txt")
            } else {
                format!("https://www.rfc-editor.org/search/rfc_search_detail.php?title={enc}")
            };
            vec![DocSource {
                ecosystem,
                url: rfc_url,
                llms_url: None,
                label: format!("RFC: {lib}"),
            }]
        }
    }
}

/// Attempts to infer the best [`DocEcosystem`] from a library identifier or hint.
#[must_use]
pub fn detect_ecosystem(library: &str) -> DocEcosystem {
    let lower = library.trim().to_ascii_lowercase();
    if lower.starts_with("rfc") && lower.chars().any(|c| c.is_ascii_digit()) {
        DocEcosystem::Rfc
    } else if lower.starts_with("github.com/")
        || lower.starts_with("golang.org/")
        || lower.contains("pkg.go.dev/")
    {
        DocEcosystem::Go
    } else if lower.starts_with('@') {
        DocEcosystem::Npm
    } else if lower.starts_with("web/") || lower.starts_with("api/") || lower.contains("mdn") {
        DocEcosystem::Mdn
    } else {
        DocEcosystem::DocsRs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_all_supported_ecosystems() {
        let rs = resolve_doc_targets("tokio-util", Some("0.7.12"), DocEcosystem::DocsRs);
        assert_eq!(rs[0].url, "https://docs.rs/tokio-util/0.7.12/tokio_util/");

        let rfc = resolve_doc_targets("RFC 9110", None, DocEcosystem::Rfc);
        assert_eq!(rfc[0].url, "https://www.rfc-editor.org/rfc/rfc9110.txt");

        let go = resolve_doc_targets(
            "github.com/gin-gonic/gin",
            Some("v1.10.0"),
            DocEcosystem::Go,
        );
        assert_eq!(
            go[0].url,
            "https://pkg.go.dev/github.com/gin-gonic/gin@v1.10.0"
        );

        let py = resolve_doc_targets("requests", None, DocEcosystem::Pypi);
        assert_eq!(py.len(), 2);
        assert!(py[0].url.contains("readthedocs.io"));

        let npm = resolve_doc_targets("zod", Some("3.23.8"), DocEcosystem::Npm);
        assert_eq!(npm[0].url, "https://registry.npmjs.org/zod/3.23.8");

        let mdn = resolve_doc_targets("AbortController", None, DocEcosystem::Mdn);
        assert!(mdn[0].url.contains("developer.mozilla.org"));
    }
}

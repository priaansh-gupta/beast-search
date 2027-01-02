//! Zero-key icon search URL builders and attribution helpers (`bs ui` icons).
//!
//! Pure safe Rust with strict allowlisted host validation for Iconify and Wikimedia Commons.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::{Url, form_urlencoded};

/// Allowlisted Iconify public API host.
pub const ICONIFY_API_HOST: &str = "api.iconify.design";

/// Base URL for the zero-key Iconify API.
pub const ICONIFY_API_BASE: &str = "https://api.iconify.design";

/// Allowlisted Wikimedia Commons API host.
pub const COMMONS_API_HOST: &str = "commons.wikimedia.org";

/// Base URL for the zero-key Wikimedia Commons MediaWiki API.
pub const COMMONS_API_BASE: &str = "https://commons.wikimedia.org/w/api.php";

/// Errors returned by icon URL/query validators.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum IconError {
    #[error("empty icon search query")]
    EmptyQuery,
    #[error("invalid icon prefix '{0}' (expected lowercase alphanumeric, '-' or '_')")]
    InvalidPrefix(String),
    #[error("invalid icon name '{0}' (expected lowercase alphanumeric, '-' or '_')")]
    InvalidName(String),
    #[error("disallowed icon host '{0}'")]
    InvalidHost(String),
    #[error("invalid icon URL: {0}")]
    InvalidUrl(String),
}

/// Parameters for an Iconify search request (`https://api.iconify.design/search`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IconifySearchQuery {
    pub query: String,
    #[serde(default)]
    pub prefixes: Vec<String>,
    pub limit: usize,
}

impl IconifySearchQuery {
    /// Creates a new Iconify search query with a sensible default limit (24).
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            prefixes: Vec::new(),
            limit: 24,
        }
    }
}

/// Attribution and license metadata for a Wikimedia Commons SVG/media asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommonsAttribution {
    pub title: String,
    pub author: String,
    pub license: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license_url: Option<String>,
    pub source_url: String,
    pub attribution_text: String,
}

fn is_safe_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Validates that a URL is HTTPS and targets the exact allowlisted Iconify host.
pub fn validate_iconify_url(raw: &str) -> Result<Url, IconError> {
    let parsed = Url::parse(raw).map_err(|e| IconError::InvalidUrl(e.to_string()))?;
    if parsed.scheme() != "https" {
        return Err(IconError::InvalidUrl("scheme must be https".to_string()));
    }
    let host = parsed.host_str().unwrap_or("");
    if !host.eq_ignore_ascii_case(ICONIFY_API_HOST) {
        return Err(IconError::InvalidHost(host.to_string()));
    }
    Ok(parsed)
}

/// Validates that a URL is HTTPS and targets Wikimedia Commons hosts only.
pub fn validate_commons_url(raw: &str) -> Result<Url, IconError> {
    let parsed = Url::parse(raw).map_err(|e| IconError::InvalidUrl(e.to_string()))?;
    if parsed.scheme() != "https" {
        return Err(IconError::InvalidUrl("scheme must be https".to_string()));
    }
    let host = parsed.host_str().unwrap_or("");
    if !host.eq_ignore_ascii_case(COMMONS_API_HOST)
        && !host.eq_ignore_ascii_case("upload.wikimedia.org")
    {
        return Err(IconError::InvalidHost(host.to_string()));
    }
    Ok(parsed)
}

/// Builds an allowlisted Iconify search URL (`https://api.iconify.design/search?...`).
pub fn build_iconify_search_url(req: &IconifySearchQuery) -> Result<String, IconError> {
    let query = req.query.trim();
    if query.is_empty() {
        return Err(IconError::EmptyQuery);
    }

    let mut clean_prefixes = Vec::new();
    for p in &req.prefixes {
        let slug = p.trim().to_ascii_lowercase();
        if !is_safe_slug(&slug) {
            return Err(IconError::InvalidPrefix(p.clone()));
        }
        clean_prefixes.push(slug);
    }

    let limit = req.limit.clamp(1, 999);
    let mut ser = form_urlencoded::Serializer::new(String::new());
    ser.append_pair("query", query);
    ser.append_pair("limit", &limit.to_string());
    if !clean_prefixes.is_empty() {
        ser.append_pair("prefixes", &clean_prefixes.join(","));
    }

    let url = format!("{ICONIFY_API_BASE}/search?{}", ser.finish());
    validate_iconify_url(&url)?;
    Ok(url)
}

/// Builds an allowlisted Iconify SVG download URL (`https://api.iconify.design/{prefix}/{name}.svg`).
pub fn build_iconify_svg_url(prefix: &str, name: &str) -> Result<String, IconError> {
    let p = prefix.trim().to_ascii_lowercase();
    let n = name.trim().to_ascii_lowercase();
    if !is_safe_slug(&p) {
        return Err(IconError::InvalidPrefix(prefix.to_string()));
    }
    if !is_safe_slug(&n) {
        return Err(IconError::InvalidName(name.to_string()));
    }
    let url = format!("{ICONIFY_API_BASE}/{p}/{n}.svg");
    validate_iconify_url(&url)?;
    Ok(url)
}

/// Builds an allowlisted Wikimedia Commons SVG search URL.
pub fn build_commons_search_url(query: &str, limit: usize) -> Result<String, IconError> {
    let q = query.trim();
    if q.is_empty() {
        return Err(IconError::EmptyQuery);
    }
    let capped = limit.clamp(1, 50);
    let search_term = format!("{q} filetype:bitmap|drawing");
    let mut ser = form_urlencoded::Serializer::new(String::new());
    ser.append_pair("action", "query");
    ser.append_pair("format", "json");
    ser.append_pair("generator", "search");
    ser.append_pair("gsrnamespace", "6");
    ser.append_pair("gsrlimit", &capped.to_string());
    ser.append_pair("gsrsearch", &search_term);
    ser.append_pair("prop", "imageinfo");
    ser.append_pair("iiprop", "url|extmetadata");

    let url = format!("{COMMONS_API_BASE}?{}", ser.finish());
    validate_commons_url(&url)?;
    Ok(url)
}

/// Formats normalized Wikimedia Commons attribution and license metadata.
#[must_use]
pub fn format_commons_attribution(
    title: impl Into<String>,
    author: impl Into<String>,
    license: impl Into<String>,
    license_url: Option<String>,
    source_url: impl Into<String>,
) -> CommonsAttribution {
    let title = title.into();
    let author = author.into();
    let license = license.into();
    let source_url = source_url.into();
    let attribution_text = format!(
        "\"{title}\" by {author}, licensed under {license} (via Wikimedia Commons: {source_url})"
    );
    CommonsAttribution {
        title,
        author,
        license,
        license_url,
        source_url,
        attribution_text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iconify_builders_validate_host_and_slugs() {
        let mut q = IconifySearchQuery::new("arrow right");
        q.prefixes = vec!["lucide".to_string(), "mdi".to_string()];
        q.limit = 12;
        let url = build_iconify_search_url(&q).unwrap();
        assert!(url.starts_with("https://api.iconify.design/search?"));
        assert!(url.contains("prefixes=lucide%2Cmdi"));
        assert!(url.contains("limit=12"));

        let svg = build_iconify_svg_url("lucide", "arrow-right").unwrap();
        assert_eq!(svg, "https://api.iconify.design/lucide/arrow-right.svg");

        assert!(matches!(
            build_iconify_svg_url("../etc", "passwd"),
            Err(IconError::InvalidPrefix(_))
        ));
        assert!(matches!(
            validate_iconify_url("https://evil.example.com/search?query=x"),
            Err(IconError::InvalidHost(_))
        ));
    }

    #[test]
    fn commons_search_and_attribution_work() {
        let url = build_commons_search_url("rust logo", 5).unwrap();
        assert!(url.starts_with("https://commons.wikimedia.org/w/api.php?"));
        assert!(url.contains("gsrlimit=5"));

        let attr = format_commons_attribution(
            "Rust programming language logo",
            "Rust Foundation",
            "CC BY 4.0",
            Some("https://creativecommons.org/licenses/by/4.0/".to_string()),
            "https://commons.wikimedia.org/wiki/File:Rust_programming_language_black_logo.svg",
        );
        assert!(attr.attribution_text.contains("CC BY 4.0"));
        assert!(attr.attribution_text.contains("Wikimedia Commons"));
        assert!(validate_commons_url("https://evil.example.com/a.svg").is_err());
    }
}

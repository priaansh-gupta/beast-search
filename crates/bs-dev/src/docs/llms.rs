//! `/llms.txt` and `/llms-full.txt` parser and link-index resolver.

use serde::{Deserialize, Serialize};
use url::Url;

/// A single link entry extracted from an `/llms.txt` document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmsEntry {
    /// Section heading containing this entry (e.g. `"Docs"`, `"API"`).
    pub section: String,
    /// Link display title.
    pub title: String,
    /// Resolved absolute URL (or original string when no base URL is given).
    pub url: String,
    /// Optional trailing description after `:` or `—` / `-`.
    pub description: String,
}

/// Parsed representation of an `/llms.txt` or `/llms-full.txt` document.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LlmsIndex {
    /// Top-level `# Title` heading if present.
    pub title: Option<String>,
    /// Blockquote summary (`> ...`) if present.
    pub summary: Option<String>,
    /// Parsed link entries across sections.
    pub entries: Vec<LlmsEntry>,
    /// Whether the source appears to be an `/llms-full.txt` inline corpus.
    pub is_full_text: bool,
}

/// Parses an `/llms.txt` document and resolves relative URLs against `base_url`.
#[must_use]
pub fn parse_llms_txt(raw: &str, base_url: Option<&str>) -> LlmsIndex {
    let mut base = base_url.and_then(|u| Url::parse(u).ok());
    let mut index = LlmsIndex::default();
    let mut current_section = String::from("General");
    let mut summary_lines = Vec::new();
    let mut in_fence = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if is_fence_delimiter(trimmed) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }

        if let Some(h1) = trimmed.strip_prefix("# ") {
            if index.title.is_none() {
                index.title = Some(h1.trim().to_string());
            } else {
                current_section = h1.trim().to_string();
            }
            continue;
        }
        if let Some(h2) = trimmed.strip_prefix("## ") {
            current_section = h2.trim().to_string();
            continue;
        }
        if let Some(quote) = trimmed.strip_prefix('>') {
            let text = quote.trim();
            if !text.is_empty() && index.entries.is_empty() {
                summary_lines.push(text.to_string());
            }
            continue;
        }
        if index.entries.is_empty()
            && let Some(raw_base) = trimmed.strip_prefix("Base URL:")
            && let Ok(parsed) = Url::parse(raw_base.trim())
            && matches!(parsed.scheme(), "http" | "https")
        {
            base = Some(parsed);
            continue;
        }
        if let Some(entry) = parse_llms_link_line(trimmed, &current_section, base.as_ref()) {
            index.entries.push(entry);
        }
    }

    if !summary_lines.is_empty() {
        index.summary = Some(summary_lines.join(" "));
    }
    index.is_full_text = raw.len() > 8_192 && raw.lines().count() > 80 && index.entries.len() < 20;
    index
}

/// Filters and ranks `index.entries` matching `query` terms, returning up to `limit` resolved URLs.
#[must_use]
pub fn resolve_llms_links<'a>(
    index: &'a LlmsIndex,
    query: &str,
    limit: usize,
) -> Vec<&'a LlmsEntry> {
    let tokens = tokenize_query(query);
    if tokens.is_empty() {
        return index.entries.iter().take(limit).collect();
    }

    let mut scored: Vec<(usize, &LlmsEntry)> = index
        .entries
        .iter()
        .filter_map(|entry| {
            let title_lc = entry.title.to_ascii_lowercase();
            let section_lc = entry.section.to_ascii_lowercase();
            let desc_lc = entry.description.to_ascii_lowercase();
            let url_lc = entry.url.to_ascii_lowercase();
            let mut score = 0usize;
            for tok in &tokens {
                if title_lc.contains(tok) {
                    score += 6;
                }
                if section_lc.contains(tok) {
                    score += 3;
                }
                if desc_lc.contains(tok) {
                    score += 2;
                }
                if url_lc.contains(tok) {
                    score += 2;
                }
            }
            if score > 0 {
                Some((score, entry))
            } else {
                None
            }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
    scored.into_iter().take(limit).map(|(_, e)| e).collect()
}

fn parse_llms_link_line(line: &str, section: &str, base: Option<&Url>) -> Option<LlmsEntry> {
    let rest = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.strip_prefix("+ "))?;
    let rest = rest.trim();
    if !rest.starts_with('[') {
        return None;
    }
    let close_bracket = rest.find("](")?;
    let title = rest[1..close_bracket].trim().to_string();
    let after_open_paren = &rest[close_bracket + 2..];
    let close_paren = after_open_paren.find(')')?;
    let raw_url = after_open_paren[..close_paren].trim();
    if raw_url.is_empty() || title.is_empty() {
        return None;
    }

    let resolved_url = resolve_url(raw_url, base)?;
    let tail = after_open_paren[close_paren + 1..].trim();
    let description = tail
        .strip_prefix(':')
        .or_else(|| tail.strip_prefix('—'))
        .or_else(|| tail.strip_prefix('-'))
        .map(str::trim)
        .unwrap_or(tail)
        .to_string();

    Some(LlmsEntry {
        section: section.to_string(),
        title,
        url: resolved_url,
        description,
    })
}

fn resolve_url(raw: &str, base: Option<&Url>) -> Option<String> {
    if let Ok(abs) = Url::parse(raw) {
        return match abs.scheme() {
            "http" | "https" => Some(abs.to_string()),
            _ => None,
        };
    }
    let base = base?;
    let joined = base.join(raw).ok()?;
    match joined.scheme() {
        "http" | "https" => Some(joined.to_string()),
        _ => None,
    }
}

fn is_fence_delimiter(trimmed: &str) -> bool {
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}

pub(crate) fn tokenize_query(query: &str) -> Vec<String> {
    query
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .filter(|s| s.len() >= 2)
        .map(|s| s.to_ascii_lowercase())
        .collect()
}

/// Auto-fetches `/llms-full.txt` first and falls back to `/llms.txt` using [`super::DocsCache`].
pub async fn fetch_llms_first(
    fetcher: &dyn bs_core::traits::Fetcher,
    cache: &super::DocsCache,
    base_url: &str,
    refresh: bool,
    cache_only: bool,
) -> Option<(String, LlmsIndex, bool)> {
    let base = Url::parse(base_url.trim()).ok()?;
    if !matches!(base.scheme(), "http" | "https") {
        return None;
    }
    for path in ["/llms-full.txt", "/llms.txt"] {
        let Ok(candidate) = base.join(path) else {
            continue;
        };
        let url_str = candidate.to_string();
        let key = super::DocsCache::version_key("llms", base_url, None, &url_str);
        if let Ok(fetched) = super::fetch_cached(
            fetcher,
            cache,
            &key,
            &url_str,
            refresh,
            cache_only,
            super::DEFAULT_DOCS_CACHE_TTL,
        )
        .await
        {
            let text = String::from_utf8_lossy(&fetched.body).into_owned();
            if text.trim().is_empty() {
                continue;
            }
            let mut idx = parse_llms_txt(&text, Some(&url_str));
            if path == "/llms-full.txt" {
                idx.is_full_text = true;
            }
            return Some((url_str, idx, fetched.cache_hit));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_llms_txt_and_resolves_relative_links() {
        let raw = "\
# Tokio
> Asynchronous runtime for Rust.

## Docs
- [Tutorial](/tutorial.md): Getting started with tasks
- [Spawning](https://tokio.rs/spawning.md) — Task spawning API
- [Unsafe](javascript:alert(1)): Should be ignored

## API
- [Runtime](runtime.md): Core runtime builder
";
        let index = parse_llms_txt(raw, Some("https://tokio.rs/llms.txt"));
        assert_eq!(index.title.as_deref(), Some("Tokio"));
        assert_eq!(
            index.summary.as_deref(),
            Some("Asynchronous runtime for Rust.")
        );
        assert_eq!(index.entries.len(), 3);
        assert_eq!(index.entries[0].url, "https://tokio.rs/tutorial.md");
        assert_eq!(index.entries[0].description, "Getting started with tasks");
        assert_eq!(index.entries[2].url, "https://tokio.rs/runtime.md");

        let hits = resolve_llms_links(&index, "runtime builder", 5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Runtime");
    }

    #[test]
    fn honors_base_url_directive_in_llms_txt() {
        let raw = "\
# Example
> Docs summary.
Base URL: https://docs.example.org/v2/

## Guide
- [Start](start.md): Quickstart
";
        let index = parse_llms_txt(raw, None);
        assert_eq!(index.entries.len(), 1);
        assert_eq!(index.entries[0].url, "https://docs.example.org/v2/start.md");
    }
}

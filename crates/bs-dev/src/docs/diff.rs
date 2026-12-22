//! Version-to-version documentation diffing (`bs docs --diff <pkg>@<v1>..<v2>`)
//! backed by [`DocsCache`].

use std::collections::BTreeSet;

use bs_core::{BeastError, Result, traits::Fetcher};
use serde::{Deserialize, Serialize};

use super::{
    DEFAULT_DOCS_CACHE_TTL, DocEcosystem, DocsCache, detect_ecosystem, fetch_cached,
    ingest_document, resolve_doc_targets,
};

/// Result of diffing two documentation versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocDiffResult {
    pub target: String,
    pub from_version: String,
    pub to_version: String,
    pub added_lines: usize,
    pub removed_lines: usize,
    pub added_headings: Vec<String>,
    pub removed_headings: Vec<String>,
    pub unified_diff: String,
    pub cache_hit_from: bool,
    pub cache_hit_to: bool,
}

/// Parses a `<pkg>@<v1>..<v2>` version diff specification.
#[must_use]
pub fn parse_diff_spec(raw: &str) -> Option<(String, String, String)> {
    let trimmed = raw.trim();
    let (pkg, range) = trimmed.rsplit_once('@')?;
    let (v1, v2) = range.split_once("..")?;
    let pkg = pkg.trim();
    let v1 = v1.trim();
    let v2 = v2.trim();
    if pkg.is_empty() || v1.is_empty() || v2.is_empty() {
        return None;
    }
    Some((pkg.to_string(), v1.to_string(), v2.to_string()))
}

/// Computes a structured heading + line-level diff between two documentation texts.
#[must_use]
pub fn diff_docs_text(
    target: &str,
    from_version: &str,
    from_text: &str,
    to_version: &str,
    to_text: &str,
    cache_hit_from: bool,
    cache_hit_to: bool,
) -> DocDiffResult {
    let from_headings: BTreeSet<String> = extract_headings(from_text);
    let to_headings: BTreeSet<String> = extract_headings(to_text);
    let added_headings: Vec<String> = to_headings.difference(&from_headings).cloned().collect();
    let removed_headings: Vec<String> = from_headings.difference(&to_headings).cloned().collect();

    let from_lines: Vec<&str> = from_text.lines().collect();
    let to_lines: Vec<&str> = to_text.lines().collect();

    let from_set: BTreeSet<&str> = from_lines.iter().copied().collect();
    let to_set: BTreeSet<&str> = to_lines.iter().copied().collect();

    let mut diff_out = vec![
        format!("--- {target}@{from_version}"),
        format!("+++ {target}@{to_version}"),
    ];
    let mut added = 0usize;
    let mut removed = 0usize;

    for line in &from_lines {
        if !to_set.contains(line) {
            removed += 1;
            if diff_out.len() < 400 {
                diff_out.push(format!("-{line}"));
            }
        }
    }
    for line in &to_lines {
        if !from_set.contains(line) {
            added += 1;
            if diff_out.len() < 400 {
                diff_out.push(format!("+{line}"));
            }
        }
    }

    DocDiffResult {
        target: target.to_string(),
        from_version: from_version.to_string(),
        to_version: to_version.to_string(),
        added_lines: added,
        removed_lines: removed,
        added_headings,
        removed_headings,
        unified_diff: diff_out.join("\n"),
        cache_hit_from,
        cache_hit_to,
    }
}

/// Fetches two versions of a package's documentation via [`DocsCache`] and diffs them.
#[allow(clippy::too_many_arguments)]
pub async fn diff_docs_versions(
    fetcher: &dyn Fetcher,
    cache: &DocsCache,
    target: &str,
    ecosystem: Option<DocEcosystem>,
    from_version: &str,
    to_version: &str,
    refresh: bool,
    cache_only: bool,
) -> Result<DocDiffResult> {
    let eco = ecosystem.unwrap_or_else(|| detect_ecosystem(target));
    let (from_md, hit_from) = fetch_version_markdown(
        fetcher,
        cache,
        target,
        eco,
        from_version,
        refresh,
        cache_only,
    )
    .await?;
    let (to_md, hit_to) =
        fetch_version_markdown(fetcher, cache, target, eco, to_version, refresh, cache_only)
            .await?;

    Ok(diff_docs_text(
        target,
        from_version,
        &from_md,
        to_version,
        &to_md,
        hit_from,
        hit_to,
    ))
}

async fn fetch_version_markdown(
    fetcher: &dyn Fetcher,
    cache: &DocsCache,
    target: &str,
    eco: DocEcosystem,
    version: &str,
    refresh: bool,
    cache_only: bool,
) -> Result<(String, bool)> {
    let sources = resolve_doc_targets(target, Some(version), eco);
    for source in sources {
        let key = DocsCache::version_key("diff", target, Some(version), &source.url);
        if let Ok(fetched) = fetch_cached(
            fetcher,
            cache,
            &key,
            &source.url,
            refresh,
            cache_only,
            DEFAULT_DOCS_CACHE_TTL,
        )
        .await
        {
            let (_fmt, md) = ingest_document(&fetched.body, &source.url, &fetched.content_type);
            if !md.trim().is_empty() {
                return Ok((md, fetched.cache_hit));
            }
        }
    }
    Err(BeastError::ExtractionFailed(format!(
        "could not fetch docs for {target}@{version}"
    )))
}

fn extract_headings(md: &str) -> BTreeSet<String> {
    md.lines()
        .map(str::trim)
        .filter(|l| l.starts_with('#'))
        .map(|l| l.trim_start_matches('#').trim().to_string())
        .filter(|h| !h.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_diff_spec_and_diffs_headings_and_lines() {
        let (pkg, v1, v2) = parse_diff_spec("tokio@1.38.0..1.40.0").unwrap();
        assert_eq!(pkg, "tokio");
        assert_eq!(v1, "1.38.0");
        assert_eq!(v2, "1.40.0");

        let diff = diff_docs_text(
            "tokio",
            "1.38.0",
            "# Runtime\nOld note\n## Task\n",
            "1.40.0",
            "# Runtime\nNew note\n## Task\n## Metrics\n",
            true,
            false,
        );
        assert_eq!(diff.added_headings, vec!["Metrics"]);
        assert_eq!(diff.removed_lines, 1);
        assert_eq!(diff.added_lines, 2);
        assert!(diff.unified_diff.contains("+## Metrics"));
        assert!(diff.cache_hit_from);
        assert!(!diff.cache_hit_to);
    }
}

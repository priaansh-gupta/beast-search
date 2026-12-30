//! Repository anatomy builder (`bs git --anatomy`).
//!
//! Composes [`build_arch_map`], [`build_mermaid_diagram`], [`build_repo_wiki`],
//! [`skeletonize_source`], and [`analyze_diff_blast_radius`] with zero new
//! dependencies to produce a compact structural overview:
//! - 1-line file summaries
//! - Exported symbols with 1-indexed line ranges
//! - Directed dependency edges between repository files
//! - Incremental [`ContentFingerprintCache`] to skip re-parsing unchanged files
//! - [`TokenSavingsReceipt`] (`estimated_tokens_saved`) for JSON envelopes

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    BlastRadiusReport, RepoDigest, analyze_diff_blast_radius, build_arch_map,
    build_mermaid_diagram, build_repo_wiki, estimate_tokens, skeletonize_source,
};

/// A single exported symbol extracted from a source file with its line range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedSymbol {
    /// Symbol name (function, struct, enum, class, interface, trait, type, const).
    pub name: String,
    /// Coarse symbol kind (`fn`, `struct`, `enum`, `trait`, `type`, `class`, `interface`, `const`, `func`, `def`).
    pub kind: String,
    /// 1-indexed start line of the declaration.
    pub start_line: usize,
    /// 1-indexed end line of the declaration (inclusive).
    pub end_line: usize,
    /// Compact single-line signature.
    pub signature: String,
}

/// Directed dependency edge using repository-relative file paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnatomyEdge {
    /// Importing file path.
    pub from: String,
    /// Imported target file path.
    pub to: String,
}

/// Cached per-file parse result stored in [`ContentFingerprintCache`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedFileAnatomy {
    /// 64-bit FNV-1a content fingerprint.
    pub fingerprint: u64,
    /// Skeletonized source content.
    pub skeleton: String,
    /// Exported symbols with line ranges.
    pub exported_symbols: Vec<ExportedSymbol>,
}

/// Incremental content-fingerprint cache to skip re-parsing unchanged files
/// across repeated repository digests.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContentFingerprintCache {
    entries: BTreeMap<String, CachedFileAnatomy>,
    hits: usize,
    misses: usize,
}

impl ContentFingerprintCache {
    /// Creates an empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of cached file entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the cache has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Total cache hits recorded on this instance.
    #[must_use]
    pub fn hits(&self) -> usize {
        self.hits
    }

    /// Total cache misses recorded on this instance.
    #[must_use]
    pub fn misses(&self) -> usize {
        self.misses
    }

    /// Looks up `path` by content fingerprint, invoking `parse` only when the
    /// entry is missing or the file content changed.
    ///
    /// Returns `(entry, cache_hit)`.
    pub fn get_or_parse(
        &mut self,
        path: &str,
        content: &str,
        parse: impl FnOnce(&str, &str, u64) -> CachedFileAnatomy,
    ) -> (&CachedFileAnatomy, bool) {
        let fp = content_fingerprint(content);
        let is_hit = self
            .entries
            .get(path)
            .is_some_and(|cached| cached.fingerprint == fp);

        if is_hit {
            self.hits += 1;
            // Entry is guaranteed present because `is_hit` was true.
            return (
                self.entries.get(path).expect("verified cache hit entry"),
                true,
            );
        }

        self.misses += 1;
        let parsed = parse(path, content, fp);
        self.entries.insert(path.to_string(), parsed);
        (
            self.entries.get(path).expect("just-inserted cache entry"),
            false,
        )
    }
}

/// Token-savings receipt suitable for embedding in JSON response envelopes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TokenSavingsReceipt {
    /// Estimated tokens in the raw full repository digest.
    pub raw_tokens: usize,
    /// Estimated tokens in the compact anatomy output.
    pub anatomy_tokens: usize,
    /// Estimated tokens saved (`raw_tokens.saturating_sub(anatomy_tokens)`).
    pub estimated_tokens_saved: usize,
    /// Percentage of raw tokens saved (`0.0..=100.0`, rounded to 1 decimal).
    pub savings_percent: f64,
}

/// Computes a [`TokenSavingsReceipt`] comparing raw input tokens against compact output tokens.
#[must_use]
pub fn estimate_tokens_saved(raw_tokens: usize, anatomy_tokens: usize) -> TokenSavingsReceipt {
    let saved = raw_tokens.saturating_sub(anatomy_tokens);
    let pct = if raw_tokens == 0 {
        0.0
    } else {
        ((saved as f64 / raw_tokens as f64) * 1000.0).round() / 10.0
    };
    TokenSavingsReceipt {
        raw_tokens,
        anatomy_tokens,
        estimated_tokens_saved: saved,
        savings_percent: pct,
    }
}

/// Returns `true` when `path` is a high-signal repository documentation file
/// (`AGENTS.md`, `README*`, `CONTRIBUTING*`, `CHANGELOG*`, case-insensitive basename).
#[must_use]
pub fn is_priority_doc(path: &str) -> bool {
    let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let lower = base.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "agents.md"
            | "readme.md"
            | "readme"
            | "contributing.md"
            | "contributing"
            | "changelog.md"
            | "changelog"
    )
}

/// Per-file anatomy entry combining summary, exported symbols, centrality, and line count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileAnatomy {
    /// Repository-relative POSIX path.
    pub path: String,
    /// Total line count of the file.
    pub lines: usize,
    /// 1-line summary extracted via wiki synthesis (or empty if none).
    pub summary: String,
    /// Exported symbols with 1-indexed line ranges.
    pub exported_symbols: Vec<ExportedSymbol>,
    /// Personalized PageRank centrality score from [`build_arch_map`].
    pub pagerank_score: f64,
    /// Incoming dependency count.
    pub fan_in: usize,
    /// Outgoing dependency count.
    pub fan_out: usize,
    /// Estimated token count of the full file (`bs_core::compact::estimate_tokens`).
    pub estimated_tokens: usize,
    /// Token count of the skeletonized file.
    pub skeleton_tokens: usize,
    /// FNV-1a content fingerprint used for incremental caching.
    pub content_fingerprint: u64,
}

/// Complete repository anatomy report produced by [`build_repo_anatomy`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RepoAnatomyReport {
    /// Repository identifier.
    pub repository: String,
    /// Number of files analyzed.
    pub files_analyzed: usize,
    /// Structured per-file anatomy entries ordered by PageRank descending.
    pub files: Vec<FileAnatomy>,
    /// Directed dependency edges between repository files.
    pub dependency_edges: Vec<AnatomyEdge>,
    /// Mermaid dependency diagram from [`build_mermaid_diagram`].
    pub mermaid_diagram: String,
    /// Optional unified-diff blast radius report when a diff is provided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_blast_radius: Option<BlastRadiusReport>,
    /// Cache telemetry for this run.
    pub cache_hits: usize,
    /// Cache misses (files parsed during this run).
    pub cache_misses: usize,
    /// Compact Markdown representation of the anatomy.
    pub rendered_markdown: String,
    /// Token-savings receipt comparing full digest tokens to `rendered_markdown`.
    pub savings: TokenSavingsReceipt,
}

/// Builds a repository anatomy report using a fresh transient cache.
#[must_use]
pub fn build_repo_anatomy(digest: &RepoDigest, budget_tokens: usize) -> RepoAnatomyReport {
    let mut cache = ContentFingerprintCache::new();
    build_repo_anatomy_cached(digest, budget_tokens, &mut cache, None)
}

/// Builds a repository anatomy report with an optional unified diff blast-radius section.
#[must_use]
pub fn build_repo_anatomy_with_diff(
    digest: &RepoDigest,
    budget_tokens: usize,
    unified_diff: &str,
) -> RepoAnatomyReport {
    let mut cache = ContentFingerprintCache::new();
    build_repo_anatomy_cached(digest, budget_tokens, &mut cache, Some(unified_diff))
}

/// Builds a repository anatomy report reusing `cache` to skip re-parsing unchanged files.
#[must_use]
pub fn build_repo_anatomy_cached(
    digest: &RepoDigest,
    budget_tokens: usize,
    cache: &mut ContentFingerprintCache,
    unified_diff: Option<&str>,
) -> RepoAnatomyReport {
    let hits_before = cache.hits();
    let misses_before = cache.misses();

    let arch = build_arch_map(digest, budget_tokens);
    let diagram = build_mermaid_diagram(digest);
    let wiki = build_repo_wiki(digest, &diagram);

    // Map Mermaid node IDs back to file paths.
    let id_to_path: BTreeMap<&str, &str> = diagram
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.label.as_str()))
        .collect();

    let dependency_edges: Vec<AnatomyEdge> = diagram
        .edges
        .iter()
        .filter_map(|e| {
            let from = (*id_to_path.get(e.from.as_str())?).to_string();
            let to = (*id_to_path.get(e.to.as_str())?).to_string();
            Some(AnatomyEdge { from, to })
        })
        .collect();

    let summary_by_path: BTreeMap<&str, &str> = wiki
        .modules
        .iter()
        .map(|m| (m.path.as_str(), m.summary.as_str()))
        .collect();

    let rank_by_path: BTreeMap<&str, (f64, usize, usize)> = arch
        .ranked_nodes
        .iter()
        .map(|r| (r.path.as_str(), (r.score, r.fan_in, r.fan_out)))
        .collect();

    let mut files: Vec<FileAnatomy> = digest
        .files
        .iter()
        .map(|f| {
            let (cached, _hit) = cache.get_or_parse(&f.path, &f.content, |path, content, fp| {
                let skeleton = skeletonize_source(path, content);
                let exported_symbols = extract_exported_symbols(path, content);
                CachedFileAnatomy {
                    fingerprint: fp,
                    skeleton,
                    exported_symbols,
                }
            });

            let summary = summary_by_path
                .get(f.path.as_str())
                .copied()
                .unwrap_or("")
                .to_string();
            let (pagerank_score, fan_in, fan_out) = rank_by_path
                .get(f.path.as_str())
                .copied()
                .unwrap_or((0.0, 0, 0));

            FileAnatomy {
                path: f.path.clone(),
                lines: f.lines,
                summary,
                exported_symbols: cached.exported_symbols.clone(),
                pagerank_score,
                fan_in,
                fan_out,
                estimated_tokens: estimate_tokens(&f.content),
                skeleton_tokens: estimate_tokens(&cached.skeleton),
                content_fingerprint: cached.fingerprint,
            }
        })
        .collect();

    files.sort_by(|a, b| {
        b.pagerank_score
            .partial_cmp(&a.pagerank_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });

    let diff_blast_radius = unified_diff.map(analyze_diff_blast_radius);
    let rendered_markdown = render_anatomy_markdown(
        &digest.repository,
        &files,
        &dependency_edges,
        diff_blast_radius.as_ref(),
    );

    let anatomy_tokens = estimate_tokens(&rendered_markdown);
    let savings = estimate_tokens_saved(digest.estimated_tokens, anatomy_tokens);

    RepoAnatomyReport {
        repository: digest.repository.clone(),
        files_analyzed: files.len(),
        files,
        dependency_edges,
        mermaid_diagram: diagram.mermaid,
        diff_blast_radius,
        cache_hits: cache.hits().saturating_sub(hits_before),
        cache_misses: cache.misses().saturating_sub(misses_before),
        rendered_markdown,
        savings,
    }
}

/// Computes a deterministic 64-bit FNV-1a fingerprint for `content`.
#[must_use]
pub fn content_fingerprint(content: &str) -> u64 {
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = FNV_OFFSET_BASIS;
    for byte in content.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn render_anatomy_markdown(
    repository: &str,
    files: &[FileAnatomy],
    edges: &[AnatomyEdge],
    diff: Option<&BlastRadiusReport>,
) -> String {
    let mut out = vec![format!("# {repository} Anatomy"), String::new()];

    if let Some(d) = diff {
        out.push("## Diff Blast Radius".to_string());
        out.push(format!("- {}", d.summary));
        out.push(String::new());
    }

    out.push("## Files".to_string());
    for f in files {
        let summary_suffix = if f.summary.is_empty() {
            String::new()
        } else {
            format!(" — {}", f.summary)
        };
        out.push(format!(
            "- `{}` ({} lines, ~{} tok, rank {:.4}, in:{}/out:{}){}",
            f.path,
            f.lines,
            f.estimated_tokens,
            f.pagerank_score,
            f.fan_in,
            f.fan_out,
            summary_suffix
        ));
        for sym in &f.exported_symbols {
            out.push(format!(
                "  - `{}` {} (L{}-L{})",
                sym.kind, sym.name, sym.start_line, sym.end_line
            ));
        }
    }

    if !edges.is_empty() {
        out.push(String::new());
        out.push("## Dependencies".to_string());
        for e in edges {
            out.push(format!("- `{}` -> `{}`", e.from, e.to));
        }
    }

    out.join("\n")
}

/// Extracts exported symbols and their 1-indexed line ranges for Rust, TS/JS, Go, and Python.
#[must_use]
pub fn extract_exported_symbols(path: &str, content: &str) -> Vec<ExportedSymbol> {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let lines: Vec<&str> = content.lines().collect();
    let mut symbols = Vec::new();

    for (idx, raw) in lines.iter().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parsed = match ext.as_str() {
            "rs" => parse_rust_export(trimmed),
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => parse_js_export(trimmed),
            "go" => parse_go_export(trimmed),
            "py" | "pyi" => parse_py_export(trimmed),
            _ => None,
        };
        if let Some((kind, name)) = parsed {
            let start_line = idx + 1;
            let end_line = if ext == "py" || ext == "pyi" {
                find_python_block_end(&lines, idx)
            } else {
                find_brace_block_end(&lines, idx)
            };
            symbols.push(ExportedSymbol {
                name,
                kind: kind.to_string(),
                start_line,
                end_line,
                signature: trimmed.to_string(),
            });
        }
    }

    symbols
}

fn parse_rust_export(trimmed: &str) -> Option<(&'static str, String)> {
    let rest = trimmed
        .strip_prefix("pub ")
        .or_else(|| trimmed.strip_prefix("pub(crate) "))?;
    let rest = rest
        .strip_prefix("async ")
        .or_else(|| rest.strip_prefix("const "))
        .unwrap_or(rest);
    for (prefix, kind) in [
        ("fn ", "fn"),
        ("struct ", "struct"),
        ("enum ", "enum"),
        ("trait ", "trait"),
        ("type ", "type"),
        ("const ", "const"),
        ("static ", "const"),
    ] {
        if let Some(after) = rest.strip_prefix(prefix) {
            let name = extract_ident(after);
            if !name.is_empty() {
                return Some((kind, name));
            }
        }
    }
    None
}

fn parse_js_export(trimmed: &str) -> Option<(&'static str, String)> {
    let rest = trimmed.strip_prefix("export ")?;
    let rest = rest.strip_prefix("default ").unwrap_or(rest);
    let rest = rest.strip_prefix("async ").unwrap_or(rest);
    for (prefix, kind) in [
        ("function ", "fn"),
        ("class ", "class"),
        ("interface ", "interface"),
        ("type ", "type"),
        ("const ", "const"),
    ] {
        if let Some(after) = rest.strip_prefix(prefix) {
            let name = extract_ident(after);
            if !name.is_empty() {
                return Some((kind, name));
            }
        }
    }
    None
}

fn parse_go_export(trimmed: &str) -> Option<(&'static str, String)> {
    if let Some(after) = trimmed.strip_prefix("func ") {
        let after = if after.starts_with('(') {
            after.split_once(')')?.1.trim_start()
        } else {
            after
        };
        let name = extract_ident(after);
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Some(("func", name));
        }
    } else if let Some(after) = trimmed.strip_prefix("type ") {
        let name = extract_ident(after);
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Some(("type", name));
        }
    }
    None
}

fn parse_py_export(trimmed: &str) -> Option<(&'static str, String)> {
    let rest = trimmed.strip_prefix("async ").unwrap_or(trimmed);
    for (prefix, kind) in [("def ", "def"), ("class ", "class")] {
        if let Some(after) = rest.strip_prefix(prefix) {
            let name = extract_ident(after);
            if !name.is_empty() && !name.starts_with('_') {
                return Some((kind, name));
            }
        }
    }
    None
}

fn extract_ident(s: &str) -> String {
    s.chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

fn find_brace_block_end(lines: &[&str], start_idx: usize) -> usize {
    let mut depth = 0i32;
    let mut saw_open = false;
    for (offset, line) in lines[start_idx..].iter().enumerate() {
        for ch in line.chars() {
            if ch == '{' {
                depth += 1;
                saw_open = true;
            } else if ch == '}' {
                depth -= 1;
                if saw_open && depth <= 0 {
                    return start_idx + offset + 1;
                }
            }
        }
        if !saw_open && line.trim_end().ends_with(';') {
            return start_idx + offset + 1;
        }
    }
    start_idx + 1
}

fn find_python_block_end(lines: &[&str], start_idx: usize) -> usize {
    let base_indent = lines[start_idx].len() - lines[start_idx].trim_start().len();
    let mut end_idx = start_idx;
    for (offset, line) in lines[start_idx + 1..].iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent <= base_indent {
            break;
        }
        end_idx = start_idx + 1 + offset;
    }
    end_idx + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::ingest_entries;

    fn sample_digest() -> RepoDigest {
        let lib_rs = r#"//! Core library entry point.
use crate::util;

pub fn run(x: i32) -> i32 {
    util::double(x)
}

pub struct Config {
    pub limit: usize,
}
"#;
        let util_rs = r#"//! Utility math helpers.

pub fn double(v: i32) -> i32 {
    v * 2
}

fn private_helper() -> i32 {
    1
}
"#;
        let req = crate::git::RepoIngestRequest::new("demo/repo");
        ingest_entries(
            &req,
            &[
                ("src/lib.rs".to_string(), lib_rs.to_string()),
                ("src/util.rs".to_string(), util_rs.to_string()),
            ],
        )
        .expect("ingest sample digest")
    }

    #[test]
    fn builds_anatomy_with_summaries_symbols_and_edges() {
        let digest = sample_digest();
        let report = build_repo_anatomy(&digest, 2_000);

        assert_eq!(report.repository, "demo/repo");
        assert_eq!(report.files_analyzed, 2);
        assert!(
            report
                .dependency_edges
                .iter()
                .any(|e| e.from == "src/lib.rs" && e.to == "src/util.rs")
        );

        let lib = report
            .files
            .iter()
            .find(|f| f.path == "src/lib.rs")
            .unwrap();
        assert_eq!(lib.summary, "Core library entry point.");
        assert_eq!(lib.exported_symbols.len(), 2);
        assert_eq!(lib.exported_symbols[0].name, "run");
        assert_eq!(lib.exported_symbols[0].start_line, 4);
        assert_eq!(lib.exported_symbols[0].end_line, 6);
        assert_eq!(lib.exported_symbols[1].name, "Config");
        assert!(
            report
                .rendered_markdown
                .contains("Core library entry point.")
        );
        assert!(report.rendered_markdown.contains("`fn` run (L4-L6)"));
    }

    #[test]
    fn fingerprint_cache_skips_unchanged_and_invalidates_on_edit() {
        let digest = sample_digest();
        let mut cache = ContentFingerprintCache::new();

        let first = build_repo_anatomy_cached(&digest, 2_000, &mut cache, None);
        assert_eq!(first.cache_hits, 0);
        assert_eq!(first.cache_misses, 2);

        let second = build_repo_anatomy_cached(&digest, 2_000, &mut cache, None);
        assert_eq!(second.cache_hits, 2);
        assert_eq!(second.cache_misses, 0);

        let mut modified = digest;
        modified.files[1]
            .content
            .push_str("\npub fn triple(v: i32) -> i32 { v * 3 }\n");
        let third = build_repo_anatomy_cached(&modified, 2_000, &mut cache, None);
        assert_eq!(third.cache_hits, 1);
        assert_eq!(third.cache_misses, 1);
    }

    #[test]
    fn composes_optional_diff_blast_radius() {
        let digest = sample_digest();
        let diff = "diff --git a/src/util.rs b/src/util.rs\n+++ b/src/util.rs\n@@ -1,3 +1,4 @@\n+pub fn triple(v: i32) -> i32 { v * 3 }\n";
        let report = build_repo_anatomy_with_diff(&digest, 2_000, diff);

        let blast = report.diff_blast_radius.expect("diff blast radius present");
        assert_eq!(blast.files_changed, 1);
        assert!(report.rendered_markdown.contains("## Diff Blast Radius"));
    }

    #[test]
    fn estimates_tokens_saved_receipt() {
        let receipt = estimate_tokens_saved(1_000, 250);
        assert_eq!(receipt.estimated_tokens_saved, 750);
        assert!((receipt.savings_percent - 75.0).abs() < f64::EPSILON);

        let zero = estimate_tokens_saved(0, 0);
        assert_eq!(zero.estimated_tokens_saved, 0);
        assert!((zero.savings_percent - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn extracts_symbols_for_js_go_and_python() {
        let js = "export function greet(name) {\n  return name;\n}\n";
        let js_syms = extract_exported_symbols("app.ts", js);
        assert_eq!(js_syms.len(), 1);
        assert_eq!(js_syms[0].name, "greet");
        assert_eq!((js_syms[0].start_line, js_syms[0].end_line), (1, 3));

        let go = "func Serve() {\n  println()\n}\nfunc helper() {}\n";
        let go_syms = extract_exported_symbols("server.go", go);
        assert_eq!(go_syms.len(), 1);
        assert_eq!(go_syms[0].name, "Serve");

        let py = "def compute(x):\n    y = x + 1\n    return y\n\ndef _priv():\n    pass\n";
        let py_syms = extract_exported_symbols("mod.py", py);
        assert_eq!(py_syms.len(), 1);
        assert_eq!(py_syms[0].name, "compute");
        assert_eq!((py_syms[0].start_line, py_syms[0].end_line), (1, 3));
    }

    #[test]
    fn recognizes_agents_md_priority_doc_and_exposes_per_file_tokens() {
        assert!(is_priority_doc("AGENTS.md"));
        assert!(is_priority_doc("docs/agents.md"));
        assert!(is_priority_doc("README.md"));
        assert!(is_priority_doc("CONTRIBUTING.md"));
        assert!(is_priority_doc("CHANGELOG.md"));
        assert!(!is_priority_doc("src/lib.rs"));

        let req = crate::git::RepoIngestRequest::new("demo/repo");
        let digest = ingest_entries(
            &req,
            &[
                (
                    "AGENTS.md".to_string(),
                    "# Agent Guide\nUse cargo check.\n".to_string(),
                ),
                ("src/main.rs".to_string(), "fn main() {}\n".to_string()),
            ],
        )
        .expect("digest");
        let report = build_repo_anatomy(&digest, 2_000);
        let agents = report
            .files
            .iter()
            .find(|f| f.path == "AGENTS.md")
            .expect("AGENTS.md in anatomy");
        assert!(agents.estimated_tokens > 0);
        assert!(
            report
                .rendered_markdown
                .contains(&format!("~{} tok", agents.estimated_tokens))
        );
    }
}

//! Multi-format document ingestion (`.md`, `.mdx`, `.rst`, HTML),
//! code-fence-safe chunking, and relevance scoring.

use bs_core::{
    compact::{estimate_tokens, truncate_fence_safe},
    traits::{ExtractOptions, Extractor},
};
use bs_extract::BeastExtractor;
use serde::{Deserialize, Serialize};

use super::{
    llms::tokenize_query,
    openapi::{is_openapi_spec, openapi_to_markdown},
};

/// Recognized documentation content format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocFormat {
    /// Standard Markdown (`.md`).
    Markdown,
    /// MDX with JSX/ESM imports (`.mdx`).
    Mdx,
    /// reStructuredText (`.rst`).
    Rst,
    /// OpenAPI 3.x / Swagger 2.x JSON or YAML specification.
    OpenApi,
    /// HTML documentation page.
    Html,
    /// Plain text fallback.
    Text,
}

/// A single code-fence-safe documentation chunk with relevance score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocChunk {
    /// Source URL or path for this chunk.
    pub source_url: String,
    /// Nearest heading title above this chunk.
    pub heading: String,
    /// Clean chunk text (code fences always balanced).
    pub content: String,
    /// Character length of `content`.
    pub char_count: usize,
    /// Relevance score against the query (0.0 when no query terms match).
    pub score: f64,
}

/// Detects [`DocFormat`] from URL/path extension and HTTP `Content-Type`.
#[must_use]
pub fn detect_doc_format(url: &str, content_type: &str) -> DocFormat {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    let ct = content_type.to_ascii_lowercase();

    if path.ends_with(".mdx") {
        DocFormat::Mdx
    } else if path.ends_with(".md") || ct.contains("markdown") {
        DocFormat::Markdown
    } else if path.ends_with(".rst") || ct.contains("x-rst") {
        DocFormat::Rst
    } else if ct.contains("openapi")
        || path.ends_with("openapi.json")
        || path.ends_with("openapi.yaml")
        || path.ends_with("openapi.yml")
    {
        DocFormat::OpenApi
    } else if path.ends_with(".html") || path.ends_with(".htm") || ct.contains("html") {
        DocFormat::Html
    } else {
        DocFormat::Text
    }
}

/// Normalizes raw documentation bytes into clean Markdown text.
#[must_use]
pub fn ingest_document(bytes: &[u8], base_url: &str, content_type: &str) -> (DocFormat, String) {
    if base_url.contains("registry.npmjs.org/") {
        if let Ok(val) = serde_json::from_slice::<serde_json::Value>(bytes) {
            if let Some(readme) = val.get("readme").and_then(serde_json::Value::as_str)
                && !readme.trim().is_empty()
                && readme.trim() != "ERROR: No README data found!"
            {
                return (DocFormat::Markdown, readme.to_string());
            }
            if let Some(latest) = val
                .get("dist-tags")
                .and_then(|dt| dt.get("latest"))
                .and_then(serde_json::Value::as_str)
                && let Some(readme) = val
                    .get("versions")
                    .and_then(|v| v.get(latest))
                    .and_then(|v| v.get("readme"))
                    .and_then(serde_json::Value::as_str)
                && !readme.trim().is_empty()
                && readme.trim() != "ERROR: No README data found!"
            {
                return (DocFormat::Markdown, readme.to_string());
            }
            if let Some(desc) = val.get("description").and_then(serde_json::Value::as_str)
                && !desc.trim().is_empty()
            {
                let name = val
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("package");
                return (DocFormat::Markdown, format!("# {name}\n\n{desc}\n"));
            }
        }
        return (
            DocFormat::Markdown,
            String::from("No README found in npm registry metadata."),
        );
    }
    let mut format = detect_doc_format(base_url, content_type);
    if matches!(format, DocFormat::Text | DocFormat::OpenApi) {
        let preview = String::from_utf8_lossy(bytes);
        if is_openapi_spec(&preview, base_url, content_type)
            && let Some(md) = openapi_to_markdown(&preview)
        {
            return (DocFormat::OpenApi, md);
        }
        if format == DocFormat::OpenApi {
            format = DocFormat::Text;
        }
    }
    let text = match format {
        DocFormat::Html => {
            let extractor = BeastExtractor::new();
            let opts = ExtractOptions::markdown(base_url);
            extractor
                .extract(bytes, &opts)
                .map(|p| p.text)
                .unwrap_or_else(|_| String::from_utf8_lossy(bytes).into_owned())
        }
        DocFormat::Mdx => clean_mdx(&String::from_utf8_lossy(bytes)),
        DocFormat::Rst => convert_rst_to_markdown(&String::from_utf8_lossy(bytes)),
        DocFormat::OpenApi => openapi_to_markdown(&String::from_utf8_lossy(bytes))
            .unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned()),
        DocFormat::Markdown | DocFormat::Text => String::from_utf8_lossy(bytes).into_owned(),
    };
    (format, text)
}

/// Strips YAML frontmatter, ESM `import`/`export` statements, and standalone JSX tags from MDX
/// while leaving fenced code blocks untouched.
#[must_use]
pub fn clean_mdx(raw: &str) -> String {
    let mut lines = raw.lines().peekable();
    let mut out = Vec::new();

    // Skip leading YAML frontmatter (`--- ... ---`).
    if lines.peek().is_some_and(|l| l.trim() == "---") {
        lines.next();
        for line in lines.by_ref() {
            if line.trim() == "---" {
                break;
            }
        }
    }

    let mut in_fence = false;
    for line in lines {
        let trimmed = line.trim();
        if is_fence_line(trimmed) {
            in_fence = !in_fence;
            out.push(line);
            continue;
        }
        if in_fence {
            out.push(line);
            continue;
        }
        if trimmed.starts_with("import ") || trimmed.starts_with("export ") {
            continue;
        }
        if is_standalone_jsx_line(trimmed) {
            continue;
        }
        out.push(line);
    }

    out.join("\n")
}

/// Converts common reStructuredText headings, directives, and code blocks into Markdown.
#[must_use]
pub fn convert_rst_to_markdown(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        // Check underline headings: Title\n===== or -----
        if i + 1 < lines.len() && !trimmed.is_empty() && !trimmed.starts_with(".. ") {
            let next = lines[i + 1].trim();
            if next.len() >= 3 && is_rst_underline(next) {
                let level = match next.chars().next().unwrap_or('=') {
                    '=' => "#",
                    '-' => "##",
                    '~' | '^' => "###",
                    _ => "####",
                };
                out.push(format!("{level} {trimmed}"));
                i += 2;
                continue;
            }
        }

        if let Some(rest) = trimmed.strip_prefix(".. code-block::") {
            let lang = rest.trim();
            out.push(format!("```{lang}"));
            i += 1;
            // Skip blank lines and directive options (:linenos:, etc.)
            while i < lines.len() {
                let t = lines[i].trim();
                if t.is_empty() || (t.starts_with(':') && t[1..].contains(':')) {
                    i += 1;
                } else {
                    break;
                }
            }
            while i < lines.len() {
                let l = lines[i];
                if l.trim().is_empty() {
                    out.push(String::new());
                    i += 1;
                } else if l.starts_with(' ') || l.starts_with('\t') {
                    out.push(l.trim_start().to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            out.push("```".to_string());
            continue;
        }

        // Convert simple `:role:\`text\`` inline roles.
        let cleaned = strip_rst_roles(line);
        out.push(cleaned);
        i += 1;
    }

    out.join("\n")
}

/// Splits Markdown text into chunks of roughly `max_chars` without ever splitting
/// inside a fenced code block (```` ``` ```` or `~~~`).
#[must_use]
pub fn chunk_markdown(
    text: &str,
    source_url: &str,
    max_chars: usize,
    query: &str,
) -> Vec<DocChunk> {
    let budget = max_chars.max(200);
    let mut chunks = Vec::new();
    let mut current_heading = String::new();
    let mut buf = String::new();
    let mut in_fence = false;

    for line in text.lines() {
        let trimmed = line.trim();
        let is_heading = !in_fence && trimmed.starts_with('#') && trimmed.contains(' ');
        if is_heading && !buf.trim().is_empty() {
            push_chunk(&mut chunks, source_url, &current_heading, &buf, query);
            buf.clear();
        }
        if is_heading {
            current_heading = trimmed.trim_start_matches('#').trim().to_string();
        }

        if is_fence_line(trimmed) {
            in_fence = !in_fence;
        }

        if !buf.is_empty() {
            buf.push('\n');
        }
        buf.push_str(line);

        if !in_fence && buf.len() >= budget {
            push_chunk(&mut chunks, source_url, &current_heading, &buf, query);
            buf.clear();
        }
    }

    if !buf.trim().is_empty() {
        push_chunk(&mut chunks, source_url, &current_heading, &buf, query);
    }

    rank_chunks_bm25(&mut chunks, query);
    chunks
}

/// Scores a documentation chunk against `query` using term frequency, heading boost,
/// code-signature boost, and phrase match weighting.
#[must_use]
pub fn score_chunk(heading: &str, content: &str, query: &str) -> f64 {
    let tokens = tokenize_query(query);
    if tokens.is_empty() {
        return 0.0;
    }
    let heading_lc = heading.to_lowercase();
    let content_lc = content.to_lowercase();
    let query_lc = query.trim().to_lowercase();

    let mut score = 0.0;
    let mut matched = 0usize;
    for tok in &tokens {
        let h_hits = heading_lc.matches(tok.as_str()).count();
        let c_hits = content_lc.matches(tok.as_str()).count().min(8);
        if h_hits > 0 || c_hits > 0 {
            matched += 1;
            score += (h_hits as f64) * 4.0 + (c_hits as f64) * 1.25;
            if has_code_signature_match(&content_lc, tok) {
                score += 2.5;
            }
        }
    }

    if query_lc.len() >= 3 && (heading_lc.contains(&query_lc) || content_lc.contains(&query_lc)) {
        score += 5.0;
    }

    let coverage = matched as f64 / tokens.len() as f64;
    let len_factor = 1.0 / (1.0 + (content.len() as f64 / 4_000.0));
    score * (0.5 + 0.5 * coverage) * len_factor
}

/// Re-ranks a slice of [`DocChunk`]s in place using BM25 (`k1=1.2, b=0.75`)
/// plus heading boost, code-signature boost, and exact phrase weighting.
pub fn rank_chunks_bm25(chunks: &mut [DocChunk], query: &str) {
    let tokens = tokenize_query(query);
    if chunks.is_empty() || tokens.is_empty() {
        return;
    }

    let n = chunks.len() as f64;
    let k1 = 1.2_f64;
    let b = 0.75_f64;
    let avgdl = (chunks.iter().map(|c| c.content.len().max(1)).sum::<usize>() as f64) / n;
    let query_lc = query.trim().to_lowercase();

    // Document frequency per query token across chunks.
    let dfs: Vec<usize> = tokens
        .iter()
        .map(|tok| {
            chunks
                .iter()
                .filter(|c| {
                    c.heading.to_lowercase().contains(tok.as_str())
                        || c.content.to_lowercase().contains(tok.as_str())
                })
                .count()
        })
        .collect();

    for chunk in chunks.iter_mut() {
        let heading_lc = chunk.heading.to_lowercase();
        let content_lc = chunk.content.to_lowercase();
        let dl = chunk.content.len().max(1) as f64;
        let norm = 1.0 - b + b * (dl / avgdl.max(1.0));

        let mut score = 0.0_f64;
        let mut matched = 0usize;
        for (tok, &df) in tokens.iter().zip(dfs.iter()) {
            let h_tf = heading_lc.matches(tok.as_str()).count() as f64;
            let c_tf = content_lc.matches(tok.as_str()).count().min(12) as f64;
            let tf = c_tf + h_tf * 3.0;
            if tf <= 0.0 {
                continue;
            }
            matched += 1;
            let idf = ((n - df as f64 + 0.5) / (df as f64 + 0.5) + 1.0).ln();
            let bm25_tf = (tf * (k1 + 1.0)) / (tf + k1 * norm);
            score += idf * bm25_tf;
            if has_code_signature_match(&content_lc, tok) {
                score += 1.5;
            }
        }

        if query_lc.len() >= 3 && (heading_lc.contains(&query_lc) || content_lc.contains(&query_lc))
        {
            score += 2.0;
        }
        // Principled URL/crate/symbol boost so exact API items (e.g. tokio::task::fn.spawn)
        // outrank incidental mentions in unrelated crates.
        let url_lc = chunk.source_url.to_lowercase();
        for tok in &tokens {
            if url_lc.contains(&format!("/fn.{tok}"))
                || url_lc.contains(&format!("/struct.{tok}"))
                || url_lc.contains(&format!("/enum.{tok}"))
                || url_lc.contains(&format!("/trait.{tok}"))
                || url_lc.contains(&format!("/type.{tok}"))
                || url_lc.contains(&format!("/macro.{tok}"))
            {
                score += 4.0;
            } else if url_lc.contains(&format!("/{tok}/")) {
                score += 2.0;
            }
            if heading_lc.contains(&format!("fn {tok}"))
                || heading_lc.contains(&format!("::{tok}"))
                || heading_lc == *tok
            {
                score += 2.5;
            }
        }
        let coverage = matched as f64 / tokens.len() as f64;
        chunk.score = score * (0.6 + 0.4 * coverage);
    }

    chunks.sort_by(|a, b| b.score.total_cmp(&a.score));
}

/// Trims ranked [`DocChunk`]s to fit within `max_tokens` deterministically,
/// using fence-safe truncation on the final chunk so code fences stay balanced.
#[must_use]
pub fn trim_chunks_to_token_budget(chunks: Vec<DocChunk>, max_tokens: usize) -> Vec<DocChunk> {
    if max_tokens == 0 {
        return Vec::new();
    }
    let mut kept = Vec::new();
    let mut used = 0usize;

    for mut chunk in chunks {
        let tok_cost = estimate_tokens(&chunk.content);
        if used.saturating_add(tok_cost) <= max_tokens {
            used = used.saturating_add(tok_cost);
            kept.push(chunk);
            continue;
        }
        let remaining = max_tokens.saturating_sub(used);
        if remaining >= 24 {
            let approx_chars = remaining.saturating_mul(4);
            let mut trimmed = truncate_fence_safe(&chunk.content, approx_chars);
            let mut cap = trimmed.chars().count();
            while estimate_tokens(&trimmed) > remaining && cap > 0 {
                let over = estimate_tokens(&trimmed) - remaining;
                cap = cap.saturating_sub(over.max(1));
                trimmed = truncate_fence_safe(&chunk.content, cap);
            }
            if !trimmed.trim().is_empty() {
                chunk.char_count = trimmed.len();
                chunk.content = trimmed;
                kept.push(chunk);
            }
        }
        break;
    }

    kept
}

fn has_code_signature_match(content_lc: &str, tok: &str) -> bool {
    let inline = format!("`{tok}");
    if content_lc.contains(&inline) {
        return true;
    }
    for prefix in [
        "fn ",
        "pub fn ",
        "async fn ",
        "def ",
        "func ",
        "class ",
        "struct ",
        "impl ",
        "interface ",
        "type ",
        "export ",
    ] {
        let needle = format!("{prefix}{tok}");
        if content_lc.contains(&needle) {
            return true;
        }
    }
    false
}

fn push_chunk(chunks: &mut Vec<DocChunk>, source_url: &str, heading: &str, buf: &str, query: &str) {
    let content = buf.trim().to_string();
    if content.is_empty() {
        return;
    }
    let score = score_chunk(heading, &content, query);
    chunks.push(DocChunk {
        source_url: source_url.to_string(),
        heading: heading.to_string(),
        char_count: content.len(),
        content,
        score,
    });
}

fn is_fence_line(trimmed: &str) -> bool {
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}

fn is_standalone_jsx_line(trimmed: &str) -> bool {
    if !trimmed.starts_with('<') || !trimmed.ends_with('>') {
        return false;
    }
    let inner = trimmed.trim_start_matches(['<', '/']);
    inner.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

fn is_rst_underline(s: &str) -> bool {
    let Some(first) = s.chars().next() else {
        return false;
    };
    matches!(first, '=' | '-' | '~' | '^' | '+' | '*') && s.chars().all(|c| c == first)
}

fn strip_rst_roles(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find(":`") {
        let before = &rest[..start];
        let prefix_trim = before.rfind(':').filter(|&idx| {
            before[idx + 1..]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        if let Some(role_start) = prefix_trim {
            out.push_str(&before[..role_start]);
            let after_tick = &rest[start + 2..];
            if let Some(end_tick) = after_tick.find('`') {
                out.push('`');
                out.push_str(&after_tick[..end_tick]);
                out.push('`');
                rest = &after_tick[end_tick + 1..];
                continue;
            }
        }
        out.push_str(&rest[..start + 2]);
        rest = &rest[start + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunker_never_splits_inside_code_fence() {
        let long_code = "let x = 1;\n".repeat(40);
        let md = format!(
            "# Install\nShort intro.\n\n## Usage\n```rust\n{long_code}```\nAfter fence paragraph."
        );
        let chunks = chunk_markdown(&md, "https://example.com/doc.md", 220, "usage");
        for chunk in &chunks {
            let fences = chunk
                .content
                .lines()
                .filter(|l| l.trim().starts_with("```"))
                .count();
            assert_eq!(
                fences % 2,
                0,
                "unbalanced fence in chunk: {}",
                chunk.content
            );
        }
    }

    #[test]
    fn cleans_mdx_frontmatter_imports_and_jsx() {
        let mdx = "\
---
title: Demo
---
import { Callout } from './ui';
<Callout>
# Routing
```tsx
import React from 'react';
```
</Callout>
Use `Router` for navigation.
";
        let cleaned = clean_mdx(mdx);
        assert!(!cleaned.contains("title: Demo"));
        assert!(!cleaned.contains("import { Callout }"));
        assert!(!cleaned.contains("<Callout>"));
        assert!(cleaned.contains("# Routing"));
        assert!(cleaned.contains("import React from 'react';"));
    }

    #[test]
    fn converts_rst_headings_and_code_blocks() {
        let rst = "\
Overview
========

See :func:`connect` for details.

.. code-block:: python
   :linenos:

   import asyncio
   asyncio.run(main())
";
        let md = convert_rst_to_markdown(rst);
        assert!(md.contains("# Overview"));
        assert!(md.contains("`connect`"));
        assert!(md.contains("```python\nimport asyncio"));
        assert!(md.contains("```"));
    }

    #[test]
    fn token_budget_trimming_keeps_fences_balanced() {
        let code = "let item = compute(x);\n".repeat(30);
        let chunks = vec![
            DocChunk {
                source_url: "https://example.dev/a.md".to_string(),
                heading: "Example".to_string(),
                char_count: code.len() + 20,
                content: format!("Intro line\n```rust\n{code}```"),
                score: 5.0,
            },
            DocChunk {
                source_url: "https://example.dev/b.md".to_string(),
                heading: "Extra".to_string(),
                char_count: 100,
                content: "extra ".repeat(16),
                score: 1.0,
            },
        ];

        let trimmed = trim_chunks_to_token_budget(chunks, 60);
        assert_eq!(trimmed.len(), 1);
        assert!(estimate_tokens(&trimmed[0].content) <= 60);
        let fences = trimmed[0]
            .content
            .lines()
            .filter(|l| l.trim_start().starts_with("```"))
            .count();
        assert_eq!(fences % 2, 0);
    }

    #[test]
    fn bm25_boosts_code_signature_and_heading_matches() {
        let mut chunks = vec![
            DocChunk {
                source_url: "a".to_string(),
                heading: "General".to_string(),
                char_count: 80,
                content: "This talks about caching in prose without any function definition."
                    .to_string(),
                score: 0.0,
            },
            DocChunk {
                source_url: "b".to_string(),
                heading: "Cache API".to_string(),
                char_count: 80,
                content: "```rust\npub fn caching_client() -> Client {}\n```".to_string(),
                score: 0.0,
            },
        ];
        rank_chunks_bm25(&mut chunks, "caching_client");
        assert_eq!(chunks[0].source_url, "b");
        assert!(chunks[0].score > chunks[1].score);
    }

    #[test]
    fn ingest_document_extracts_npm_readme_and_falls_back_to_description() {
        let with_readme = br##"{"name":"zod","description":"TypeScript schema validation","readme":"# Zod\n\nSchema validation."}"##;
        let (fmt, md) = ingest_document(
            with_readme,
            "https://registry.npmjs.org/zod",
            "application/json",
        );
        assert_eq!(fmt, DocFormat::Markdown);
        assert!(md.contains("# Zod"));

        let without_readme = br#"{"name":"react","description":"React is a JavaScript library for building user interfaces.","readme":""}"#;
        let (fmt2, md2) = ingest_document(
            without_readme,
            "https://registry.npmjs.org/react",
            "application/json",
        );
        assert_eq!(fmt2, DocFormat::Markdown);
        assert!(md2.contains("# react"));
        assert!(md2.contains("JavaScript library"));
    }

    #[test]
    fn bm25_ranks_exact_crate_symbol_url_above_unrelated_mentions() {
        let mut chunks = vec![
            DocChunk {
                source_url: "https://docs.rs/rustdoc-types/latest/rustdoc_types/struct.Crate.html"
                    .to_string(),
                heading: "rustdoc_types".to_string(),
                char_count: 60,
                content: "Example mentioning tokio spawn in docs prose.".to_string(),
                score: 0.0,
            },
            DocChunk {
                source_url: "https://docs.rs/tokio/latest/tokio/task/fn.spawn.html".to_string(),
                heading: "Function tokio::task::spawn".to_string(),
                char_count: 70,
                content: "pub fn spawn<F>(future: F) -> JoinHandle<F::Output>".to_string(),
                score: 0.0,
            },
        ];
        rank_chunks_bm25(&mut chunks, "tokio spawn");
        assert!(chunks[0].source_url.contains("tokio/task/fn.spawn.html"));
        assert!(chunks[0].score > chunks[1].score);
    }
}

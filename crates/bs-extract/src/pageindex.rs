// SPDX-License-Identifier: AGPL-3.0-only
//! Zero-embedding hierarchical section/heading tree index for Markdown documents.
//!
//! Lets AI agents inspect a compact JSON outline (heading path, byte/line range,
//! token estimate, and short preview) and slice only the relevant section
//! instead of reading the entire document into context.

use serde::{Deserialize, Serialize};

/// Default preview length in Unicode scalar values for [`build_page_index_compact`].
pub const DEFAULT_PREVIEW_CHARS: usize = 120;

/// Hierarchical section node within a [`PageIndex`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageIndexSection {
    /// Stable 1-based dotted outline identifier (e.g. `"1"`, `"1.2"`, `"2.1.1"`).
    pub id: String,
    /// ATX heading level (`1..=6`), or `0` for preamble content before the first heading.
    pub level: u8,
    /// Raw heading text without leading `#` markers (empty for preamble).
    pub heading: String,
    /// Breadcrumb heading path joined by `" > "`.
    pub path: String,
    /// Inclusive starting byte offset in the source Markdown.
    pub byte_start: usize,
    /// Exclusive ending byte offset in the source Markdown.
    pub byte_end: usize,
    /// 1-based inclusive starting line number.
    pub line_start: usize,
    /// 1-based inclusive ending line number.
    pub line_end: usize,
    /// Approximate word count for this section's full span (including subsections).
    pub word_count: usize,
    /// Rough token estimate (`(chars + 3) / 4`) for this section's full span.
    pub est_tokens: usize,
    /// Compact plain preview of the section body.
    pub preview: String,
    /// Nested child sections.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<PageIndexSection>,
}

/// Zero-embedding document index built from Markdown headings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageIndex {
    /// Total byte length of the indexed Markdown.
    pub total_bytes: usize,
    /// Total line count of the indexed Markdown.
    pub total_lines: usize,
    /// Total word count of the indexed Markdown.
    pub total_words: usize,
    /// Rough token estimate for the full document (`(chars + 3) / 4`).
    pub total_est_tokens: usize,
    /// Top-level section tree.
    pub sections: Vec<PageIndexSection>,
}

#[derive(Debug)]
struct FlatHeading {
    level: u8,
    heading: String,
    byte_start: usize,
    line_start: usize,
    body_start: usize,
}

/// Builds a compact [`PageIndex`] using [`DEFAULT_PREVIEW_CHARS`].
#[must_use]
pub fn build_page_index_compact(markdown: &str) -> PageIndex {
    build_page_index(markdown, DEFAULT_PREVIEW_CHARS)
}

/// Builds a hierarchical [`PageIndex`] from a Markdown document.
///
/// Fenced code blocks (`` ``` `` or `~~~`) are skipped during heading detection
/// so shell or Python comments are never mistaken for headings.
#[must_use]
#[optimize(speed)]
pub fn build_page_index(markdown: &str, preview_chars: usize) -> PageIndex {
    let total_bytes = markdown.len();
    let total_words = markdown.split_whitespace().count();
    let total_est_tokens = estimate_tokens(markdown);

    let mut headings: Vec<FlatHeading> = Vec::new();
    let mut in_fence: Option<char> = None;
    let mut line_num: usize = 0;
    let mut byte_offset: usize = 0;

    for raw_line in markdown.split_inclusive('\n') {
        line_num += 1;
        let line = raw_line.trim_end_matches(['\r', '\n']);
        if let Some(fence_ch) = in_fence {
            if is_closing_fence(line, fence_ch) {
                in_fence = None;
            }
        } else if let Some(fence_ch) = opening_fence_char(line) {
            in_fence = Some(fence_ch);
        } else if let Some((level, heading)) = parse_atx_heading(line) {
            headings.push(FlatHeading {
                level,
                heading: heading.to_string(),
                byte_start: byte_offset,
                line_start: line_num,
                body_start: byte_offset + raw_line.len(),
            });
        }
        byte_offset += raw_line.len();
    }

    let total_lines = if total_bytes == 0 {
        0
    } else if markdown.ends_with('\n') {
        line_num
    } else {
        line_num.max(1)
    };

    // If no headings exist, expose the entire document as a single preamble node.
    if headings.is_empty() {
        let sections = if markdown.trim().is_empty() {
            Vec::new()
        } else {
            vec![PageIndexSection {
                id: "1".to_string(),
                level: 0,
                heading: String::new(),
                path: "(preamble)".to_string(),
                byte_start: 0,
                byte_end: total_bytes,
                line_start: 1,
                line_end: total_lines.max(1),
                word_count: total_words,
                est_tokens: total_est_tokens,
                preview: make_preview(markdown, preview_chars),
                children: Vec::new(),
            }]
        };
        return PageIndex {
            total_bytes,
            total_lines,
            total_words,
            total_est_tokens,
            sections,
        };
    }

    // Build flat spans first, then fold into a nested tree by heading level.
    let mut flat_nodes: Vec<PageIndexSection> = Vec::with_capacity(headings.len() + 1);
    let mut counters: [usize; 7] = [0; 7];
    let mut path_stack: Vec<(u8, String)> = Vec::new();

    if headings[0].byte_start > 0 {
        let preamble = &markdown[..headings[0].byte_start];
        if !preamble.trim().is_empty() {
            flat_nodes.push(PageIndexSection {
                id: "0".to_string(),
                level: 0,
                heading: String::new(),
                path: "(preamble)".to_string(),
                byte_start: 0,
                byte_end: headings[0].byte_start,
                line_start: 1,
                line_end: headings[0].line_start.saturating_sub(1).max(1),
                word_count: preamble.split_whitespace().count(),
                est_tokens: estimate_tokens(preamble),
                preview: make_preview(preamble, preview_chars),
                children: Vec::new(),
            });
        }
    }

    for (idx, h) in headings.iter().enumerate() {
        let level = usize::from(h.level.clamp(1, 6));
        counters[level] += 1;
        for c in &mut counters[level + 1..] {
            *c = 0;
        }
        let id = (1..=level)
            .filter(|&l| counters[l] > 0)
            .map(|l| counters[l].to_string())
            .collect::<Vec<_>>()
            .join(".");

        while let Some((prev_level, _)) = path_stack.last() {
            if *prev_level >= h.level {
                path_stack.pop();
            } else {
                break;
            }
        }
        path_stack.push((h.level, h.heading.clone()));
        let path = path_stack
            .iter()
            .map(|(_, s)| s.as_str())
            .collect::<Vec<_>>()
            .join(" > ");

        // Section span extends until the next heading of same or higher level (smaller number).
        let mut byte_end = total_bytes;
        let mut line_end = total_lines.max(h.line_start);
        for next in &headings[idx + 1..] {
            if next.level <= h.level {
                byte_end = next.byte_start;
                line_end = next.line_start.saturating_sub(1).max(h.line_start);
                break;
            }
        }

        let span = &markdown[h.byte_start..byte_end];
        let body_end = headings
            .get(idx + 1)
            .map_or(byte_end, |n| n.byte_start.min(byte_end));
        let body = if h.body_start <= body_end {
            &markdown[h.body_start..body_end]
        } else {
            ""
        };

        flat_nodes.push(PageIndexSection {
            id,
            level: h.level,
            heading: h.heading.clone(),
            path,
            byte_start: h.byte_start,
            byte_end,
            line_start: h.line_start,
            line_end,
            word_count: span.split_whitespace().count(),
            est_tokens: estimate_tokens(span),
            preview: make_preview(body, preview_chars),
            children: Vec::new(),
        });
    }

    let sections = nest_sections(flat_nodes);
    PageIndex {
        total_bytes,
        total_lines,
        total_words,
        total_est_tokens,
        sections,
    }
}

/// Returns a flat pre-order list of references to every section in `index`.
#[must_use]
pub fn flatten_sections(index: &PageIndex) -> Vec<&PageIndexSection> {
    fn walk<'a>(nodes: &'a [PageIndexSection], out: &mut Vec<&'a PageIndexSection>) {
        for n in nodes {
            out.push(n);
            walk(&n.children, out);
        }
    }
    let mut out = Vec::new();
    walk(&index.sections, &mut out);
    out
}

/// Searches sections in `index` by case-insensitive substring match against
/// `id`, `heading`, `path`, or `preview`. Exact id/heading matches rank first.
#[must_use]
#[optimize(speed)]
pub fn search_sections<'a>(index: &'a PageIndex, query: &str) -> Vec<&'a PageIndexSection> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return flatten_sections(index);
    }
    let mut scored: Vec<(u8, &'a PageIndexSection)> = Vec::new();
    for s in flatten_sections(index) {
        let heading_lc = s.heading.to_ascii_lowercase();
        let path_lc = s.path.to_ascii_lowercase();
        let preview_lc = s.preview.to_ascii_lowercase();
        let id_lc = s.id.to_ascii_lowercase();
        let rank = if id_lc == q || heading_lc == q {
            0
        } else if heading_lc.contains(&q) {
            1
        } else if path_lc.contains(&q) {
            2
        } else if preview_lc.contains(&q) {
            3
        } else {
            continue;
        };
        scored.push((rank, s));
    }
    scored.sort_by_key(|(r, s)| (*r, s.byte_start));
    scored.into_iter().map(|(_, s)| s).collect()
}

/// Slices the first matching section from `markdown` using `index`.
#[must_use]
pub fn extract_section<'a>(markdown: &'a str, index: &PageIndex, query: &str) -> Option<&'a str> {
    let section = search_sections(index, query).into_iter().next()?;
    markdown.get(section.byte_start..section.byte_end)
}

fn nest_sections(flat: Vec<PageIndexSection>) -> Vec<PageIndexSection> {
    let mut roots: Vec<PageIndexSection> = Vec::new();
    for node in flat {
        insert_node(&mut roots, node);
    }
    roots
}

fn insert_node(siblings: &mut Vec<PageIndexSection>, node: PageIndexSection) {
    if node.level == 0 {
        siblings.push(node);
        return;
    }
    if let Some(last) = siblings.last_mut()
        && last.level > 0
        && last.level < node.level
    {
        insert_node(&mut last.children, node);
        return;
    }
    siblings.push(node);
}

fn parse_atx_heading(line: &str) -> Option<(u8, &str)> {
    let trimmed = line.trim_start();
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    let text = rest.trim().trim_end_matches('#').trim();
    if text.is_empty() {
        return None;
    }
    Some((hashes as u8, text))
}

fn opening_fence_char(line: &str) -> Option<char> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("```") {
        Some('`')
    } else if trimmed.starts_with("~~~") {
        Some('~')
    } else {
        None
    }
}

fn is_closing_fence(line: &str, ch: char) -> bool {
    let trimmed = line.trim_start();
    let count = trimmed.chars().take_while(|&c| c == ch).count();
    count >= 3 && trimmed[count * ch.len_utf8()..].trim().is_empty()
}

fn estimate_tokens(text: &str) -> usize {
    let chars = text.chars().count();
    chars.div_ceil(4)
}

fn make_preview(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        return collapsed;
    }
    let mut out: String = collapsed
        .chars()
        .take(max_chars.saturating_sub(1))
        .collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_DOC: &str = r#"Intro paragraph before headings.

# Guide
Overview of the guide.

## Installation
Run this:
```bash
# Not a heading
cargo install bs
```

### Linux
Use the prebuilt binary.

## Usage
Pass `--json` for structured output.

# FAQ
Common questions and answers.
"#;

    #[test]
    fn builds_nested_tree_and_ignores_code_fences() {
        let index = build_page_index(SAMPLE_DOC, 60);
        assert_eq!(index.sections.len(), 3); // preamble, Guide, FAQ
        assert_eq!(index.sections[0].path, "(preamble)");
        let guide = &index.sections[1];
        assert_eq!(guide.id, "1");
        assert_eq!(guide.heading, "Guide");
        assert_eq!(guide.children.len(), 2); // Installation, Usage
        let install = &guide.children[0];
        assert_eq!(install.id, "1.1");
        assert_eq!(install.path, "Guide > Installation");
        assert_eq!(install.children.len(), 1); // Linux only; `# Not a heading` ignored
        assert_eq!(install.children[0].heading, "Linux");
        assert_eq!(install.children[0].id, "1.1.1");
        assert_eq!(index.sections[2].id, "2");
        assert_eq!(index.sections[2].heading, "FAQ");
    }

    #[test]
    fn extracts_section_by_heading_and_id() {
        let index = build_page_index_compact(SAMPLE_DOC);
        let faq = extract_section(SAMPLE_DOC, &index, "FAQ").expect("FAQ section");
        assert!(faq.starts_with("# FAQ"));
        assert!(faq.contains("Common questions"));

        let by_id = extract_section(SAMPLE_DOC, &index, "1.1.1").expect("Linux section");
        assert!(by_id.starts_with("### Linux"));
        assert!(!by_id.contains("## Usage"));
    }

    #[test]
    fn handles_document_without_headings() {
        let md = "Just a plain paragraph with no headings.";
        let index = build_page_index_compact(md);
        assert_eq!(index.sections.len(), 1);
        assert_eq!(index.sections[0].level, 0);
        assert_eq!(index.sections[0].byte_end, md.len());
    }

    #[test]
    fn empty_document_produces_empty_index() {
        let index = build_page_index_compact("   \n\n  ");
        assert!(index.sections.is_empty());
        assert_eq!(index.total_words, 0);
    }

    #[test]
    fn search_ranks_exact_heading_before_preview_match() {
        let index = build_page_index_compact(SAMPLE_DOC);
        let hits = search_sections(&index, "usage");
        assert!(!hits.is_empty());
        assert_eq!(hits[0].heading, "Usage");
    }
}

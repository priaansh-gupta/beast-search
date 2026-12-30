// SPDX-License-Identifier: AGPL-3.0-only
//! Extract quality and cleanup helpers for token-efficient agent ingestion.
//!
//! Includes:
//! - Boilerplate-removal scoring using block-density heuristics
//! - Cleaner Markdown table formatting inspired by Jina Reader
//! - Source-grounded structured extraction hints for source-grounded hints
//! - Lightweight PDF inspection hints complementing [`crate::docs_bin::classify_pdf`]

use std::sync::LazyLock;

use bs_core::compact::FenceMarker;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::docs_bin::{PdfClassification, classify_pdf};

static URL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[^\s<>)\]"']+"#).expect("valid URL regex"));
static EMAIL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b"#).expect("valid email regex")
});
static ISO_DATE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\b\d{4}-\d{2}-\d{2}\b"#).expect("valid date regex"));
static MONEY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:\$|€|£|¥)\s?\d{1,3}(?:,\d{3})*(?:\.\d{1,2})?"#).expect("valid money regex")
});
static PERCENT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\b\d{1,3}(?:\.\d+)?%"#).expect("valid percent regex"));

/// Boilerplate evaluation result for a single text block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockScore {
    /// Content quality score in `[0.0, 1.0]`; higher means more likely main content.
    pub score: f32,
    /// `true` when the block looks like navigation, cookie/consent, footer, or chrome.
    pub is_boilerplate: bool,
    /// Short human-readable signals that contributed to the score.
    pub reasons: Vec<String>,
    /// Trimmed character length of the evaluated block.
    pub text_len: usize,
    /// Ratio of link text length to total text length (`0.0..=1.0`).
    pub link_density: f32,
    /// Ratio of common English stopwords to total words (`0.0..=1.0`).
    pub stop_ratio: f32,
}

/// Source-grounded structured hint anchored to exact byte offsets and line number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroundedHint {
    /// Hint category (`"url"`, `"email"`, `"date"`, `"money"`, `"percent"`, or `"kv"`).
    pub label: String,
    /// Exact matched text slice from the source.
    pub value: String,
    /// Inclusive starting byte offset in the source text.
    pub byte_start: usize,
    /// Exclusive ending byte offset in the source text.
    pub byte_end: usize,
    /// 1-based line number containing `byte_start`.
    pub line: usize,
    /// Heuristic confidence in `[0.0, 1.0]`.
    pub confidence: f32,
}

/// Lightweight PDF inspection summary for routing decisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfInspectionHint {
    /// Classification from [`crate::docs_bin::classify_pdf`].
    pub classification: PdfClassification,
    /// Recommended next step for an AI agent or pipeline.
    pub recommended_action: String,
    /// Rough page count estimated from `/Type /Page` markers (excluding `/Pages`).
    pub est_pages: Option<usize>,
    /// Whether basic text-layer markers (`/Font`, `BT`/`ET`) were detected.
    pub has_text_layer: bool,
    /// Additional diagnostic notes (e.g. encryption detected).
    pub notes: Vec<String>,
}

const STOPWORDS: &[&str] = &[
    "the", "and", "for", "that", "this", "with", "from", "are", "was", "were", "have", "has",
    "not", "but", "you", "your", "can", "will", "about", "into", "more", "than", "their", "what",
    "which", "when", "where", "there", "also", "been", "some", "other", "could", "would",
];

const BOILERPLATE_PHRASES: &[&str] = &[
    "all rights reserved",
    "cookie policy",
    "accept cookies",
    "manage cookies",
    "privacy policy",
    "terms of service",
    "terms of use",
    "skip to content",
    "skip to main",
    "sign in to",
    "subscribe to our newsletter",
    "follow us on",
    "powered by",
    "© 20",
];

/// Scores a text block for boilerplate likelihood (using block-density heuristics).
#[must_use]
pub fn score_boilerplate(text: &str, link_text_len: usize, tag_hint: Option<&str>) -> BlockScore {
    let trimmed = text.trim();
    let text_len = trimmed.chars().count();
    let mut score: f32 = 0.6;
    let mut reasons = Vec::new();

    if text_len == 0 {
        return BlockScore {
            score: 0.0,
            is_boilerplate: true,
            reasons: vec!["empty".to_string()],
            text_len: 0,
            link_density: 0.0,
            stop_ratio: 0.0,
        };
    }

    let link_density = (link_text_len as f32 / text_len.max(1) as f32).clamp(0.0, 1.0);
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let stop_count = words
        .iter()
        .filter(|w| {
            let clean = w.trim_matches(|c: char| !c.is_ascii_alphanumeric());
            STOPWORDS.iter().any(|sw| sw.eq_ignore_ascii_case(clean))
        })
        .count();
    let stop_ratio = if words.is_empty() {
        0.0
    } else {
        stop_count as f32 / words.len() as f32
    };

    if let Some(tag) = tag_hint {
        match tag.to_ascii_lowercase().as_str() {
            "nav" | "footer" | "aside" | "header" => {
                score -= 0.45;
                reasons.push(format!("boilerplate_tag:{tag}"));
            }
            "article" | "main" => {
                score += 0.25;
                reasons.push(format!("content_tag:{tag}"));
            }
            _ => {}
        }
    }

    let lc = trimmed.to_ascii_lowercase();
    for phrase in BOILERPLATE_PHRASES {
        if lc.contains(phrase) {
            score -= 0.35;
            reasons.push(format!("phrase:{phrase}"));
            break;
        }
    }

    if link_density > 0.6 {
        score -= 0.4;
        reasons.push("high_link_density".to_string());
    } else if link_density > 0.35 {
        score -= 0.2;
        reasons.push("moderate_link_density".to_string());
    }

    if text_len >= 120 && stop_ratio >= 0.12 {
        score += 0.25;
        reasons.push("prose_like".to_string());
    } else if text_len < 40 && !trimmed.ends_with(['.', '!', '?']) {
        score -= 0.15;
        reasons.push("short_fragment".to_string());
    }

    let score = score.clamp(0.0, 1.0);
    BlockScore {
        score,
        is_boilerplate: score < 0.4,
        reasons,
        text_len,
        link_density,
        stop_ratio,
    }
}

/// Drops obvious boilerplate paragraphs from Markdown while preserving headings,
/// fenced code blocks, lists, and pipe tables.
#[must_use]
pub fn filter_boilerplate_markdown(markdown: &str, min_score: f32) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut fence: Option<FenceMarker> = None;

    for block in markdown.split("\n\n") {
        let trimmed = block.trim();
        if trimmed.is_empty() {
            continue;
        }
        let was_in_fence = fence.is_some();
        let mut saw_fence = false;
        for line in block.lines() {
            if FenceMarker::step(&mut fence, line) {
                saw_fence = true;
            }
        }
        if was_in_fence || saw_fence {
            push_block(&mut out, block);
            continue;
        }
        if trimmed.starts_with('#')
            || trimmed.starts_with('|')
            || trimmed.starts_with("- ")
            || trimmed.starts_with("* ")
            || trimmed.starts_with("> ")
        {
            push_block(&mut out, block);
            continue;
        }

        let link_text_len = estimate_markdown_link_text_len(trimmed);
        let scored = score_boilerplate(trimmed, link_text_len, None);
        if scored.score >= min_score {
            push_block(&mut out, block);
        }
    }

    out
}

fn push_block(out: &mut String, block: &str) {
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(block.trim_end());
}

fn estimate_markdown_link_text_len(text: &str) -> usize {
    let mut total = 0;
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find("](") else {
            break;
        };
        total += after_open[..close].chars().count();
        rest = &after_open[close + 2..];
        if let Some(end_paren) = rest.find(')') {
            rest = &rest[end_paren + 1..];
        } else {
            break;
        }
    }
    total
}

/// Normalizes Markdown pipe tables for cleaner rendering and lower token noise
/// (inspired by Jina Reader): trims cells, adds outer pipes, aligns separator
/// rows to `---`, and pads ragged rows to the widest column count.
#[must_use]
pub fn normalize_markdown_tables(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;
    let mut fence: Option<FenceMarker> = None;

    while i < lines.len() {
        let line = lines[i];
        if FenceMarker::step(&mut fence, line) {
            out.push(line.to_string());
            i += 1;
            continue;
        }

        if fence.is_none() && looks_like_table_row(line) {
            let start = i;
            while i < lines.len() && looks_like_table_row(lines[i]) {
                i += 1;
            }
            let table_lines = &lines[start..i];
            if table_lines.len() >= 2 && is_separator_row(table_lines[1]) {
                out.extend(format_table(table_lines));
            } else {
                for l in table_lines {
                    out.push((*l).to_string());
                }
            }
            continue;
        }

        out.push(line.to_string());
        i += 1;
    }

    let mut result = out.join("\n");
    if markdown.ends_with('\n') {
        result.push('\n');
    }
    result
}

fn looks_like_table_row(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && t.contains('|')
}

fn split_table_cells(line: &str) -> Vec<String> {
    let mut t = line.trim();
    if let Some(stripped) = t.strip_prefix('|') {
        t = stripped;
    }
    if let Some(stripped) = t.strip_suffix('|') {
        t = stripped;
    }
    t.split('|').map(|c| c.trim().to_string()).collect()
}

fn is_separator_row(line: &str) -> bool {
    let cells = split_table_cells(line);
    !cells.is_empty()
        && cells.iter().all(|c| {
            let s = c.trim();
            !s.is_empty()
                && s.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ')
                && s.contains('-')
        })
}

fn format_table(table_lines: &[&str]) -> Vec<String> {
    let rows: Vec<Vec<String>> = table_lines.iter().map(|l| split_table_cells(l)).collect();
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut formatted = Vec::with_capacity(rows.len());

    for (idx, mut row) in rows.into_iter().enumerate() {
        row.resize(cols, String::new());
        if idx == 1 {
            let sep: Vec<String> = row
                .iter()
                .map(|c| {
                    let left = c.starts_with(':');
                    let right = c.ends_with(':');
                    match (left, right) {
                        (true, true) => ":---:".to_string(),
                        (true, false) => ":---".to_string(),
                        (false, true) => "---:".to_string(),
                        (false, false) => "---".to_string(),
                    }
                })
                .collect();
            formatted.push(format!("| {} |", sep.join(" | ")));
        } else {
            formatted.push(format!("| {} |", row.join(" | ")));
        }
    }
    formatted
}

/// Clamps a confidence score into `[0.0, 1.0]`, mapping `NaN` to `0.0`.
#[must_use]
pub fn clamp_confidence(score: f32) -> f32 {
    if score.is_nan() {
        0.0
    } else {
        score.clamp(0.0, 1.0)
    }
}

/// Extracts source-grounded structured hints (URLs, emails, ISO dates, currency,
/// percentages) anchored to exact byte offsets and 1-based line numbers
/// (for source-grounded hints).
#[must_use]
pub fn extract_grounded_hints(text: &str) -> Vec<GroundedHint> {
    let mut hints = Vec::new();
    let line_starts = compute_line_starts(text);

    for (label, re, confidence) in [
        ("url", &*URL_RE, 0.95_f32),
        ("email", &*EMAIL_RE, 0.95_f32),
        ("date", &*ISO_DATE_RE, 0.90_f32),
        ("money", &*MONEY_RE, 0.90_f32),
        ("percent", &*PERCENT_RE, 0.85_f32),
    ] {
        for m in re.find_iter(text) {
            let byte_start = m.start();
            let line = line_number_for(&line_starts, byte_start);
            hints.push(GroundedHint {
                label: label.to_string(),
                value: m.as_str().to_string(),
                byte_start,
                byte_end: m.end(),
                line,
                confidence: clamp_confidence(confidence),
            });
        }
    }

    hints.sort_by_key(|h| (h.byte_start, h.byte_end));
    hints
}

fn compute_line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

fn line_number_for(line_starts: &[usize], byte_offset: usize) -> usize {
    match line_starts.binary_search(&byte_offset) {
        Ok(idx) => idx + 1,
        Err(idx) => idx,
    }
}

/// Inspects raw PDF bytes and returns lightweight routing hints without
/// pulling any external OCR or PDF engine.
#[must_use]
pub fn inspect_pdf_hints(bytes: &[u8]) -> PdfInspectionHint {
    let classification = classify_pdf(bytes);
    let hay = String::from_utf8_lossy(bytes);
    let has_encrypt = hay.contains("/Encrypt");
    let has_font = hay.contains("/Font");
    let has_bt = hay.contains("BT") && hay.contains("ET");
    let has_text_layer = has_font || has_bt;

    let total_page_markers = hay.matches("/Type /Page").count();
    let pages_dict_markers = hay.matches("/Type /Pages").count();
    let est_pages = total_page_markers
        .checked_sub(pages_dict_markers)
        .filter(|&n| n > 0);

    let mut notes = Vec::new();
    if !bytes.starts_with(b"%PDF-") {
        notes.push("missing_pdf_header".to_string());
    }
    if has_encrypt {
        notes.push("encrypted_pdf_detected".to_string());
    }
    if has_text_layer {
        notes.push("text_layer_markers_present".to_string());
    }

    let recommended_action = if has_encrypt {
        "decrypt_before_extract".to_string()
    } else {
        match classification {
            PdfClassification::TextBased => "extract_text_directly".to_string(),
            PdfClassification::Scanned => "route_to_ocr".to_string(),
        }
    };

    PdfInspectionHint {
        classification,
        recommended_action,
        est_pages,
        has_text_layer,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boilerplate_scoring_distinguishes_footer_from_prose() {
        let footer = score_boilerplate(
            "© 2026 Example Corp. All rights reserved. Privacy Policy.",
            14,
            Some("footer"),
        );
        assert!(footer.is_boilerplate);
        assert!(footer.score < 0.4);

        let prose = score_boilerplate(
            "Rust provides memory safety without garbage collection, and this architecture allows Beast Search to extract clean Markdown for AI agents quickly.",
            0,
            Some("article"),
        );
        assert!(!prose.is_boilerplate);
        assert!(prose.score > 0.7);
    }

    #[test]
    fn filter_boilerplate_markdown_keeps_headings_and_code() {
        let md = "# Title\n\nAll rights reserved. Privacy policy.\n\nThis is a longer paragraph with real content about search engines and how they index documents for fast retrieval by agents.\n\n```rust\nlet x = 1;\n```";
        let cleaned = filter_boilerplate_markdown(md, 0.4);
        assert!(cleaned.contains("# Title"));
        assert!(cleaned.contains("longer paragraph"));
        assert!(cleaned.contains("let x = 1;"));
        assert!(!cleaned.contains("All rights reserved"));
    }

    #[test]
    fn normalizes_ragged_markdown_tables() {
        let raw = "Name | Score\n--- | ---:\nAlice | 98\nBob |\n";
        let norm = normalize_markdown_tables(raw);
        let expected = "| Name | Score |\n| --- | ---: |\n| Alice | 98 |\n| Bob |  |\n";
        assert_eq!(norm, expected);
    }

    #[test]
    fn extracts_source_grounded_hints_with_exact_spans() {
        let text = "Report 2026-05-01\nContact ops@example.com or https://example.com/r\nRevenue $1,250.50 (+12.5%)\n";
        let hints = extract_grounded_hints(text);
        let labels: Vec<&str> = hints.iter().map(|h| h.label.as_str()).collect();
        assert_eq!(labels, vec!["date", "email", "url", "money", "percent"]);
        for h in &hints {
            assert_eq!(&text[h.byte_start..h.byte_end], h.value);
        }
        assert_eq!(hints[0].line, 1);
        assert_eq!(hints[1].line, 2);
        assert_eq!(hints[3].line, 3);
    }

    #[test]
    fn inspects_pdf_hints_without_external_deps() {
        let sample = b"%PDF-1.4\n1 0 obj << /Type /Pages /Count 2 >> endobj\n2 0 obj << /Type /Page /Font <<>> >> endobj\n3 0 obj << /Type /Page >> endobj\nBT (Hello) Tj ET\n";
        let hint = inspect_pdf_hints(sample);
        assert_eq!(hint.est_pages, Some(2));
        assert!(hint.has_text_layer);
        assert!(!hint.notes.iter().any(|n| n == "encrypted_pdf_detected"));
    }

    #[test]
    fn quality_helpers_respect_nested_and_tilde_fences() {
        let md = "````md\n```rust\nlet a = 1;\n```\n\nAll rights reserved. Privacy policy.\n````\n\n~~~txt\nA | B\n--- | ---\n1 | 2\n~~~";
        let cleaned = filter_boilerplate_markdown(md, 0.4);
        assert!(
            cleaned.contains("All rights reserved"),
            "boilerplate inside 4-backtick fence must be preserved: {cleaned:?}"
        );
        let tables = normalize_markdown_tables(md);
        assert!(
            tables.contains("A | B\n--- | ---\n1 | 2"),
            "table inside tilde fence must not be reformatted: {tables:?}"
        );
    }

    #[test]
    fn clamp_confidence_handles_bounds_and_nan() {
        assert_eq!(clamp_confidence(0.75), 0.75);
        assert_eq!(clamp_confidence(-0.5), 0.0);
        assert_eq!(clamp_confidence(1.5), 1.0);
        assert_eq!(clamp_confidence(f32::NAN), 0.0);
        assert_eq!(clamp_confidence(f32::NEG_INFINITY), 0.0);
        assert_eq!(clamp_confidence(f32::INFINITY), 1.0);
    }
}

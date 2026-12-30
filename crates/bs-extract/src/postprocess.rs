//! Post-processing helpers for Markdown extraction: H1–H3 outline generation
//! and fence-safe `max_chars` truncation.

use std::collections::HashSet;

use bs_core::compact::FenceMarker;
use ego_tree::NodeRef;
use url::Url;

use crate::markdown_fmt::resolve_url;
use crate::parser::DomNode;

/// Order-preserving deduplicated collector for outbound `<a href>` / `<area href>` URLs.
#[derive(Default)]
pub(crate) struct LinkCollector {
    seen: HashSet<String>,
    pub(crate) links: Vec<String>,
}

impl LinkCollector {
    pub(crate) fn push_raw(&mut self, base_url: &str, base_parsed: Option<&Url>, raw_href: &str) {
        let trimmed = raw_href.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return;
        }
        let Some(resolved) = resolve_url(base_url, base_parsed, trimmed) else {
            return;
        };
        if !resolved.starts_with("http://") && !resolved.starts_with("https://") {
            return;
        }
        if self.seen.insert(resolved.clone()) {
            self.links.push(resolved);
        }
    }
}

pub(crate) fn collect_links_subtree(
    root: NodeRef<'_, DomNode>,
    base_url: &str,
    base_parsed: Option<&Url>,
    out: &mut LinkCollector,
) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(el) = node.value().as_element() {
            let tag = el.tag();
            if matches!(tag, "script" | "style" | "noscript" | "svg" | "template") {
                continue;
            }
            if matches!(tag, "a" | "area")
                && let Some(href) = el.attr("href")
            {
                out.push_raw(base_url, base_parsed, href);
            }
            let start = stack.len();
            stack.extend(node.children());
            stack[start..].reverse();
        }
    }
}

/// Prepends an H1–H3 heading tree with 0-based character offsets into `body`
/// when at least one H1–H3 heading is present outside code fences.
#[must_use]
pub fn prepend_outline(body: &str) -> String {
    let mut entries: Vec<(u8, String, usize)> = Vec::new();
    let mut fence: Option<FenceMarker> = None;
    let mut char_offset = 0usize;

    for line in body.split('\n') {
        let trimmed = line.trim();
        if !FenceMarker::step(&mut fence, line)
            && fence.is_none()
            && let Some((level, title)) = parse_h1_to_h3(trimmed)
        {
            entries.push((level, title.to_string(), char_offset));
        }
        char_offset += line.chars().count() + 1;
    }

    if entries.is_empty() {
        return body.to_string();
    }

    let mut out = String::with_capacity(body.len() + entries.len() * 32);
    out.push_str("## Outline\n");
    for (level, title, offset) in entries {
        for _ in 1..level {
            out.push_str("  ");
        }
        out.push_str("- ");
        out.push_str(&title);
        out.push_str(" (@");
        out.push_str(&offset.to_string());
        out.push_str(")\n");
    }
    out.push('\n');
    out.push_str(body);
    out
}

fn parse_h1_to_h3(trimmed: &str) -> Option<(u8, &str)> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if !(1..=3).contains(&hashes) {
        return None;
    }
    let rest = trimmed[hashes..].strip_prefix(' ')?;
    let title = rest.trim();
    if title.is_empty() {
        return None;
    }
    Some((hashes as u8, title))
}

/// Truncates `text` to at most `max_chars` Unicode scalar values while ensuring
/// any opened Markdown ```` ``` ```` code fence is cleanly closed.
#[must_use]
pub fn truncate_fence_safe(text: &str, max_chars: usize) -> String {
    bs_core::compact::truncate_fence_safe(text, max_chars)
}

const HMT_MARKER: &str = "\n...\n";
const HMT_MARKER_CHARS: usize = 5;

fn char_byte_offset(text: &str, target_chars: usize) -> usize {
    text.char_indices()
        .nth(target_chars)
        .map_or(text.len(), |(idx, _)| idx)
}

/// Samples a long string using a 40% head / 30% middle / 30% tail budget with
/// `\n...\n` markers so conclusions and benchmarks at the end are preserved.
///
/// Always splits on valid UTF-8 scalar value boundaries and returns `text`
/// unchanged when `text.chars().count() <= max_chars`.
#[must_use]
pub fn sample_head_middle_tail(text: &str, max_chars: usize) -> String {
    let total_chars = text.chars().count();
    if total_chars <= max_chars {
        return text.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }

    let markers_total = HMT_MARKER_CHARS * 2;
    if max_chars < markers_total + 4 {
        return text.chars().take(max_chars).collect();
    }

    let budget = max_chars - markers_total;
    let head_len = (budget * 4) / 10;
    let middle_len = (budget * 3) / 10;
    let tail_len = budget.saturating_sub(head_len + middle_len);

    let gap_len = total_chars - head_len - tail_len;
    let mid_start = head_len + (gap_len - middle_len) / 2;
    let mid_end = mid_start + middle_len;
    let tail_start = total_chars - tail_len;

    let head = &text[..char_byte_offset(text, head_len)];
    let middle = &text[char_byte_offset(text, mid_start)..char_byte_offset(text, mid_end)];
    let tail = &text[char_byte_offset(text, tail_start)..];

    let mut out =
        String::with_capacity(head.len() + middle.len() + tail.len() + HMT_MARKER.len() * 2);
    out.push_str(head);
    out.push_str(HMT_MARKER);
    out.push_str(middle);
    out.push_str(HMT_MARKER);
    out.push_str(tail);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_tracks_h1_to_h3_with_offsets_and_skips_fences() {
        let md = "# Intro\n\nHello\n\n```\n# NotHeading\n```\n\n## Details\n\n### Sub";
        let outlined = prepend_outline(md);
        assert!(outlined.starts_with("## Outline\n- Intro (@0)\n  - Details (@"));
        assert!(outlined.contains("    - Sub (@"));
        assert!(!outlined.contains("NotHeading (@"));
    }

    #[test]
    fn truncate_fence_safe_closes_open_code_block() {
        let md = "Intro\n\n```\nline one\nline two\nline three\n```\n\nAfter";
        let truncated = truncate_fence_safe(md, 24);
        assert!(truncated.chars().count() <= 24);
        let fence_count = truncated.lines().filter(|l| l.trim() == "```").count();
        assert_eq!(fence_count % 2, 0, "unclosed fence in: {truncated:?}");
    }

    #[test]
    fn outline_respects_dynamic_backtick_and_tilde_fences() {
        let md = "# Top\n\n````md\n```rust\n# NotHeadingA\n```\n# NotHeadingB\n````\n\n~~~\n# NotHeadingC\n~~~\n\n## Real";
        let outlined = prepend_outline(md);
        assert!(outlined.contains("- Top (@0)"));
        assert!(outlined.contains("  - Real (@"));
        assert!(!outlined.contains("NotHeadingA (@"));
        assert!(!outlined.contains("NotHeadingB (@"));
        assert!(!outlined.contains("NotHeadingC (@"));
    }

    #[test]
    fn sample_head_middle_tail_short_passthrough() {
        let short = "Hello, world!";
        assert_eq!(sample_head_middle_tail(short, 13), short);
        assert_eq!(sample_head_middle_tail(short, 100), short);
    }

    #[test]
    fn sample_head_middle_tail_long_40_30_30() {
        let mut text = String::new();
        text.push_str(&"H".repeat(200));
        text.push_str(&"M".repeat(200));
        text.push_str(&"T".repeat(200));

        // 110 total chars => 10 chars for two "\n...\n" markers + 100 budget (40/30/30).
        let sampled = sample_head_middle_tail(&text, 110);
        assert_eq!(sampled.chars().count(), 110);
        let parts: Vec<&str> = sampled.split("\n...\n").collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].chars().count(), 40);
        assert_eq!(parts[1].chars().count(), 30);
        assert_eq!(parts[2].chars().count(), 30);
        assert!(parts[0].chars().all(|c| c == 'H'));
        assert!(parts[1].chars().all(|c| c == 'M'));
        assert!(parts[2].chars().all(|c| c == 'T'));
    }

    #[test]
    fn sample_head_middle_tail_multibyte_utf8() {
        let unit = "🚀日本語é";
        let text = unit.repeat(50);
        let sampled = sample_head_middle_tail(&text, 60);
        assert_eq!(sampled.chars().count(), 60);
        assert_eq!(sampled.matches("\n...\n").count(), 2);
        assert!(sampled.starts_with("🚀日本語é"));
        assert!(sampled.ends_with("🚀日本語é"));

        let tiny = sample_head_middle_tail(&text, 5);
        assert_eq!(tiny.chars().count(), 5);
    }
}

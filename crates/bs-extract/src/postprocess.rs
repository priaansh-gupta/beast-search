//! Post-processing helpers for Markdown extraction: H1–H3 outline generation
//! and fence-safe `max_chars` truncation.

use std::collections::HashSet;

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
    let mut in_fence = false;
    let mut char_offset = 0usize;

    for line in body.split('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
        } else if !in_fence && let Some((level, title)) = parse_h1_to_h3(trimmed) {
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
    let total_chars = text.chars().count();
    if total_chars <= max_chars {
        return text.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }

    let mut in_fence = false;
    let mut last_fence_open_byte = None;
    let mut byte_pos = 0usize;

    for line in text.split('\n') {
        if line.trim().starts_with("```") {
            in_fence = !in_fence;
            if in_fence {
                last_fence_open_byte = Some(byte_pos);
            }
        }
        let next_pos = (byte_pos + line.len() + 1).min(text.len());
        if text[..next_pos].chars().count() > max_chars {
            break;
        }
        byte_pos = next_pos;
    }

    let closing_reserve = "\n```".chars().count();
    if in_fence {
        if max_chars <= closing_reserve
            && let Some(open_b) = last_fence_open_byte
        {
            return slice_chars(text, text[..open_b].chars().count().min(max_chars)).to_string();
        }
        let budget = max_chars.saturating_sub(closing_reserve);
        let prefix = slice_chars(text, budget).trim_end();
        if let Some(open_b) = last_fence_open_byte
            && prefix.len() <= open_b
        {
            return prefix.to_string();
        }
        let mut out = String::with_capacity(prefix.len() + 4);
        out.push_str(prefix);
        out.push_str("\n```");
        return out;
    }

    slice_chars(text, max_chars).trim_end().to_string()
}

fn slice_chars(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => &s[..idx],
        None => s,
    }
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
}

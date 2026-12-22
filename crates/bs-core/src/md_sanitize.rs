#![forbid(unsafe_code)]
//! Prefix sniffing and sanitization for negotiated `Content-Type: text/markdown` responses.

/// Returns `true` when `body` starts with an HTML preamble (`<!doctype`, `<html`, `<script`)
/// after skipping any UTF-8 BOM and leading ASCII whitespace.
#[must_use]
pub fn looks_like_html_prefix(body: &[u8]) -> bool {
    let without_bom = body.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(body);
    let trimmed = without_bom.trim_ascii_start();
    let prefix = &trimmed[..trimmed.len().min(512)];
    starts_with_ascii_ci(prefix, b"<!doctype")
        || starts_with_ascii_ci(prefix, b"<html")
        || starts_with_ascii_ci(prefix, b"<script")
}

/// Strips raw `<script>`, `<style>`, `<iframe>`, `<object>`, and `<embed>` blocks,
/// HTML comments, and unsafe `javascript:` / `vbscript:` / `data:` / `file:` URIs
/// from a negotiated `text/markdown` payload.
#[must_use]
pub fn sanitize_markdown(input: &str) -> String {
    let no_scripts = strip_tag_block_ci(input, "<script", "</script>");
    let no_styles = strip_tag_block_ci(&no_scripts, "<style", "</style>");
    let no_iframes = strip_tag_block_ci(&no_styles, "<iframe", "</iframe>");
    let no_objects = strip_tag_block_ci(&no_iframes, "<object", "</object>");
    let no_embeds = strip_tag_block_ci(&no_objects, "<embed", "</embed>");
    let no_comments = strip_delimited(&no_embeds, "<!--", "-->");
    neutralize_unsafe_uris(&no_comments)
}

fn starts_with_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.len() >= needle.len() && haystack[..needle.len()].eq_ignore_ascii_case(needle)
}

fn strip_tag_block_ci(input: &str, open_prefix: &str, close_tag: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut idx = 0usize;

    while let Some(rel) = lower[idx..].find(open_prefix) {
        let start = idx + rel;
        let next_b = lower.as_bytes().get(start + open_prefix.len()).copied();
        if !matches!(
            next_b,
            Some(b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/') | None
        ) {
            out.push_str(&input[idx..start + open_prefix.len()]);
            idx = start + open_prefix.len();
            continue;
        }
        out.push_str(&input[idx..start]);
        if let Some(end_rel) = lower[start..].find(close_tag) {
            idx = start + end_rel + close_tag.len();
        } else {
            idx = input.len();
            break;
        }
    }
    if idx < input.len() {
        out.push_str(&input[idx..]);
    }
    out
}

fn strip_delimited(input: &str, open: &str, close: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut idx = 0usize;
    while let Some(rel) = input[idx..].find(open) {
        let start = idx + rel;
        out.push_str(&input[idx..start]);
        if let Some(end_rel) = input[start + open.len()..].find(close) {
            idx = start + open.len() + end_rel + close.len();
        } else {
            idx = input.len();
            break;
        }
    }
    if idx < input.len() {
        out.push_str(&input[idx..]);
    }
    out
}

fn neutralize_unsafe_uris(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b']' && i + 1 < bytes.len() && bytes[i + 1] == b'(' {
            if let Some(close_rel) = find_paren_close(&input[i + 2..]) {
                let raw_target = &input[i + 2..i + 2 + close_rel];
                if is_unsafe_uri_target(raw_target) {
                    out.push_str("](#)");
                    i += 2 + close_rel + 1;
                    continue;
                }
            }
        } else if bytes[i] == b'<'
            && let Some(close_rel) = input[i + 1..].find('>')
        {
            let inner = &input[i + 1..i + 1 + close_rel];
            if !inner.contains('\n') && is_unsafe_uri_target(inner) {
                i += 1 + close_rel + 1;
                continue;
            }
        }

        let ch = input[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }

    strip_unsafe_scheme_tokens(&out)
}

fn find_paren_close(rest: &str) -> Option<usize> {
    let mut depth = 1usize;
    for (idx, ch) in rest.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx);
                }
            }
            '\n' | '\r' => return None,
            _ => {}
        }
    }
    None
}

fn is_unsafe_uri_target(raw: &str) -> bool {
    let trimmed = raw
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim();
    let compact: String = trimmed
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .take(16)
        .flat_map(char::to_lowercase)
        .collect();
    compact.starts_with("javascript:")
        || compact.starts_with("vbscript:")
        || compact.starts_with("data:")
        || compact.starts_with("file:")
}

fn strip_unsafe_scheme_tokens(input: &str) -> String {
    const SCHEMES: [&str; 4] = ["javascript:", "vbscript:", "data:", "file:"];
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut idx = 0usize;

    while idx < input.len() {
        let next = SCHEMES
            .iter()
            .filter_map(|&scheme| lower[idx..].find(scheme).map(|rel| (rel, scheme)))
            .min_by_key(|(rel, _)| *rel);
        let Some((rel, scheme)) = next else {
            out.push_str(&input[idx..]);
            break;
        };
        let hit = idx + rel;
        let after = hit + scheme.len();
        let next_char = input[after..].chars().next();
        // Preserve ordinary prose like "data: 42" or "file: main.rs" while stripping URI payloads.
        if matches!(scheme, "data:" | "file:") && next_char.is_none_or(char::is_whitespace) {
            out.push_str(&input[idx..after]);
            idx = after;
            continue;
        }
        out.push_str(&input[idx..hit]);
        let end_rel = input[after..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | '>'))
            .unwrap_or(input.len() - after);
        idx = after + end_rel;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_html_prefixes_case_insensitively() {
        assert!(looks_like_html_prefix(b"  \n<!DOCTYPE html><html>"));
        assert!(looks_like_html_prefix(b"\xEF\xBB\xBF<HTML><body>"));
        assert!(looks_like_html_prefix(b"<script>alert(1)</script>"));
        assert!(!looks_like_html_prefix(b"# Markdown Title\n\nBody"));
    }

    #[test]
    fn sanitizes_scripts_comments_and_unsafe_uris() {
        let md = "# Title\n<!-- hidden -->\n<SCRIPT src=x>evil()</script>\n<style>body{display:none}</style><iframe src=evil></iframe>\n[Click](javascript:alert(1)) and [Vb](vbscript:msg) and [F](file:///etc/passwd) and ![img](data:text/html,<script>1</script>) and <javascript:foo> and data: 42 and file: note.md";
        let clean = sanitize_markdown(md);
        let lower = clean.to_ascii_lowercase();
        assert!(!clean.contains("hidden"));
        assert!(!lower.contains("<script"));
        assert!(!lower.contains("<style"));
        assert!(!lower.contains("<iframe"));
        assert!(!lower.contains("javascript:"));
        assert!(!lower.contains("vbscript:"));
        assert!(!lower.contains("file:///etc"));
        assert!(!lower.contains("data:text/html"));
        assert!(clean.contains("[Click](#)"));
        assert!(clean.contains("data: 42"));
        assert!(clean.contains("file: note.md"));
    }
}

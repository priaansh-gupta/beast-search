//! Signature-only `--compress` skeletonizer for Rust, TypeScript/JavaScript,
//! Python, and Go source files. Drops function bodies to cut LLM token usage
//! while keeping declarations, types, imports, and signatures intact.

/// Skeletonizes source code based on the file path extension.
#[must_use]
pub fn skeletonize_source(path: &str, source: &str) -> String {
    let ext = path.rsplit('.').next().unwrap_or("");
    skeletonize_for_ext(ext, source)
}

/// Skeletonizes source code for a given file extension.
#[must_use]
pub fn skeletonize_for_ext(ext: &str, source: &str) -> String {
    match ext.to_ascii_lowercase().as_str() {
        "rs" => skeletonize_brace_lang(source, BraceLang::Rust),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => {
            skeletonize_brace_lang(source, BraceLang::JsTs)
        }
        "go" => skeletonize_brace_lang(source, BraceLang::Go),
        "py" | "pyi" => skeletonize_python(source),
        _ => strip_blank_lines(source),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BraceLang {
    Rust,
    JsTs,
    Go,
}

fn skeletonize_brace_lang(source: &str, lang: BraceLang) -> String {
    let mut out = Vec::new();
    let mut brace_depth = 0usize;
    let mut skipping_body = false;
    let mut skip_start_depth = 0usize;

    for raw_line in source.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let (opens, closes) = count_braces_outside_strings(trimmed);

        if skipping_body {
            brace_depth = brace_depth.saturating_add(opens);
            if closes >= brace_depth.saturating_sub(skip_start_depth)
                && brace_depth > skip_start_depth
            {
                // Closing brace(s) may end the skipped function body on this line.
                let new_depth = brace_depth.saturating_sub(closes);
                brace_depth = new_depth;
                if new_depth <= skip_start_depth {
                    skipping_body = false;
                }
            } else {
                brace_depth = brace_depth.saturating_sub(closes);
                if brace_depth <= skip_start_depth {
                    skipping_body = false;
                }
            }
            continue;
        }

        // Skip standalone line comments when compressing.
        if trimmed.starts_with("//") && !trimmed.starts_with("///") && !trimmed.starts_with("//!") {
            continue;
        }

        if is_function_header(trimmed, lang)
            && opens > 0
            && let Some(brace_pos) = trimmed.find('{')
        {
            let sig = trimmed[..brace_pos].trim_end();
            let indent = leading_ws(raw_line);
            let after = brace_depth.saturating_add(opens).saturating_sub(closes);
            if after > brace_depth {
                out.push(format!("{indent}{sig} {{ ... }}"));
                skipping_body = true;
                skip_start_depth = brace_depth;
                brace_depth = after;
            } else {
                out.push(format!("{indent}{sig} {{ ... }}"));
            }
            continue;
        }

        out.push(raw_line.trim_end().to_string());
        brace_depth = brace_depth.saturating_add(opens).saturating_sub(closes);
    }

    out.join("\n")
}

fn is_function_header(trimmed: &str, lang: BraceLang) -> bool {
    match lang {
        BraceLang::Rust => {
            trimmed.contains("fn ")
                && (trimmed.starts_with("fn ")
                    || trimmed.starts_with("pub fn ")
                    || trimmed.starts_with("pub(crate) fn ")
                    || trimmed.starts_with("async fn ")
                    || trimmed.starts_with("pub async fn ")
                    || trimmed.starts_with("const fn ")
                    || trimmed.starts_with("pub const fn ")
                    || trimmed.starts_with("unsafe fn ")
                    || trimmed.starts_with("pub unsafe fn "))
        }
        BraceLang::JsTs => {
            trimmed.starts_with("function ")
                || trimmed.starts_with("export function ")
                || trimmed.starts_with("async function ")
                || trimmed.starts_with("export async function ")
                || trimmed.starts_with("export default function ")
                || (trimmed.contains("=> {")
                    && (trimmed.starts_with("const ")
                        || trimmed.starts_with("export const ")
                        || trimmed.starts_with("let ")))
        }
        BraceLang::Go => trimmed.starts_with("func "),
    }
}

fn skeletonize_python(source: &str) -> String {
    let mut out = Vec::new();
    let mut skipping_body = false;
    let mut def_indent = 0usize;
    let mut in_def_signature = false;

    for raw_line in source.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw_line.len() - raw_line.trim_start().len();

        if skipping_body {
            if indent > def_indent {
                continue;
            }
            skipping_body = false;
        }

        if in_def_signature {
            out.push(raw_line.trim_end().to_string());
            if trimmed.ends_with(':') {
                in_def_signature = false;
                skipping_body = true;
                out.push(format!("{}    ...", " ".repeat(def_indent)));
            }
            continue;
        }

        if trimmed.starts_with("def ") || trimmed.starts_with("async def ") {
            out.push(raw_line.trim_end().to_string());
            def_indent = indent;
            if trimmed.ends_with(':') {
                skipping_body = true;
                out.push(format!("{}    ...", " ".repeat(def_indent)));
            } else {
                in_def_signature = true;
            }
            continue;
        }

        out.push(raw_line.trim_end().to_string());
    }

    out.join("\n")
}

fn strip_blank_lines(source: &str) -> String {
    source
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn leading_ws(line: &str) -> &str {
    let len = line.len() - line.trim_start().len();
    &line[..len]
}

fn count_braces_outside_strings(line: &str) -> (usize, usize) {
    let mut opens = 0usize;
    let mut closes = 0usize;
    let mut in_quote: Option<char> = None;
    let mut escape = false;

    for ch in line.chars() {
        if escape {
            escape = false;
            continue;
        }
        if let Some(q) = in_quote {
            if ch == '\\' {
                escape = true;
            } else if ch == q {
                in_quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' | '`' => in_quote = Some(ch),
            '{' => opens += 1,
            '}' => closes += 1,
            _ => {}
        }
    }
    (opens, closes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skeletonizes_rust_ts_go_and_python() {
        let rs = r#"
use std::fmt;

pub struct User {
    pub name: String,
}

impl User {
    pub fn greet(&self, prefix: &str) -> String {
        let msg = format!("{prefix} {}", self.name);
        msg
    }
}
"#;
        let rs_skel = skeletonize_source("src/user.rs", rs);
        assert!(rs_skel.contains("pub struct User"));
        assert!(rs_skel.contains("pub fn greet(&self, prefix: &str) -> String { ... }"));
        assert!(!rs_skel.contains("let msg = format!"));

        let py = r#"
class Service:
    def run(self, x: int) -> int:
        a = x + 1
        b = a * 2
        return b

    def stop(self):
        self.running = False
"#;
        let py_skel = skeletonize_source("app/service.py", py);
        assert!(py_skel.contains("class Service:"));
        assert!(py_skel.contains("def run(self, x: int) -> int:"));
        assert!(py_skel.contains("def stop(self):"));
        assert!(!py_skel.contains("a = x + 1"));
        assert!(!py_skel.contains("self.running = False"));

        let go = r#"
package main

func Add(a int, b int) int {
    sum := a + b
    return sum
}
"#;
        let go_skel = skeletonize_source("main.go", go);
        assert!(go_skel.contains("func Add(a int, b int) int { ... }"));
        assert!(!go_skel.contains("sum := a + b"));

        let ts = r#"
export interface Item { id: string; }
export async function fetchItem(id: string): Promise<Item> {
  const res = await fetch(`/items/${id}`);
  return res.json();
}
"#;
        let ts_skel = skeletonize_source("src/api.ts", ts);
        assert!(ts_skel.contains("export interface Item"));
        assert!(
            ts_skel.contains("export async function fetchItem(id: string): Promise<Item> { ... }")
        );
        assert!(!ts_skel.contains("await fetch"));
    }
}

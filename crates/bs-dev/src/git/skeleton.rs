//! Signature-only `--compress` skeletonizer for Rust, TypeScript/JavaScript,
//! Python, and Go source files. Drops function bodies to cut LLM token usage
//! while keeping declarations, types, imports, and signatures intact.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Semantic entity-level diff summary comparing two source snapshots.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityDiffSummary {
    /// Sorted symbol names added in the new snapshot.
    pub added: Vec<String>,
    /// Sorted symbol names removed from the old snapshot.
    pub removed: Vec<String>,
    /// Sorted symbol names present in both snapshots with changed signatures.
    pub changed: Vec<String>,
}

/// Extracts top-level and member symbol signatures from `source` using [`skeletonize_source`].
///
/// Returns a sorted map of `symbol_name -> normalized_signature`.
#[must_use]
pub fn extract_skeleton_symbols(path: &str, source: &str) -> BTreeMap<String, String> {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let skeleton = skeletonize_source(path, source);
    let mut symbols = BTreeMap::new();

    for raw_line in skeleton.lines() {
        let trimmed = raw_line.trim();
        if let Some(name) = extract_symbol_name_for_ext(&ext, trimmed) {
            symbols.insert(name, trimmed.to_string());
        }
    }

    symbols
}

/// Computes added, removed, and changed symbol names between two source snapshots
/// using [`skeletonize_source`] (pure Rust, zero Tree-sitter C FFI).
#[must_use]
pub fn diff_source_entities(path: &str, before: &str, after: &str) -> EntityDiffSummary {
    let old_syms = extract_skeleton_symbols(path, before);
    let new_syms = extract_skeleton_symbols(path, after);

    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = Vec::new();

    for (name, new_sig) in &new_syms {
        match old_syms.get(name) {
            None => added.push(name.clone()),
            Some(old_sig) if old_sig != new_sig => changed.push(name.clone()),
            Some(_) => {}
        }
    }
    for name in old_syms.keys() {
        if !new_syms.contains_key(name) {
            removed.push(name.clone());
        }
    }

    EntityDiffSummary {
        added,
        removed,
        changed,
    }
}

fn extract_symbol_name_for_ext(ext: &str, trimmed: &str) -> Option<String> {
    match ext {
        "rs" => {
            let rest = trimmed
                .strip_prefix("pub(crate) ")
                .or_else(|| trimmed.strip_prefix("pub(super) "))
                .or_else(|| trimmed.strip_prefix("pub "))
                .unwrap_or(trimmed);
            let mut rest = rest;
            while let Some(after) = rest
                .strip_prefix("async ")
                .or_else(|| rest.strip_prefix("const "))
                .or_else(|| rest.strip_prefix("unsafe "))
            {
                rest = after;
            }
            for kw in [
                "fn ", "struct ", "enum ", "trait ", "type ", "const ", "static ",
            ] {
                if let Some(after) = rest.strip_prefix(kw) {
                    let name = take_ident(after);
                    if !name.is_empty() {
                        return Some(name);
                    }
                }
            }
            None
        }
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => {
            let rest = trimmed.strip_prefix("export ").unwrap_or(trimmed);
            let rest = rest.strip_prefix("default ").unwrap_or(rest);
            let rest = rest.strip_prefix("declare ").unwrap_or(rest);
            let rest = rest.strip_prefix("abstract ").unwrap_or(rest);
            let rest = rest.strip_prefix("async ").unwrap_or(rest);
            for kw in [
                "function ",
                "class ",
                "interface ",
                "enum ",
                "type ",
                "const ",
                "let ",
            ] {
                if let Some(after) = rest.strip_prefix(kw) {
                    let name = take_ident(after);
                    if !name.is_empty() {
                        return Some(name);
                    }
                }
            }
            None
        }
        "go" => {
            if let Some(after) = trimmed.strip_prefix("func ") {
                let after = if after.starts_with('(') {
                    after.split_once(')')?.1.trim_start()
                } else {
                    after
                };
                let name = take_ident(after);
                return (!name.is_empty()).then_some(name);
            }
            if let Some(after) = trimmed.strip_prefix("type ") {
                let name = take_ident(after);
                return (!name.is_empty()).then_some(name);
            }
            None
        }
        "py" | "pyi" => {
            let rest = trimmed.strip_prefix("async ").unwrap_or(trimmed);
            for kw in ["def ", "class "] {
                if let Some(after) = rest.strip_prefix(kw) {
                    let name = take_ident(after);
                    if !name.is_empty() {
                        return Some(name);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn take_ident(s: &str) -> String {
    s.chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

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
                    || trimmed.starts_with("pub(super) fn ")
                    || trimmed.starts_with("async fn ")
                    || trimmed.starts_with("pub async fn ")
                    || trimmed.starts_with("pub async unsafe fn ")
                    || trimmed.starts_with("const fn ")
                    || trimmed.starts_with("pub const fn ")
                    || trimmed.starts_with("pub const unsafe fn ")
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

    #[test]
    fn diffs_source_entities_added_removed_and_changed() {
        let before = r#"
pub struct Config { pub port: u16 }
pub fn start(port: u16) {
    let _ = port;
}
pub fn legacy() {}
"#;
        let after = r#"
pub struct Config { pub port: u16 }
pub fn start(port: u16, host: &str) {
    let _ = (port, host);
}
pub fn stop() {}
"#;
        let diff = diff_source_entities("src/server.rs", before, after);
        assert_eq!(diff.added, vec!["stop"]);
        assert_eq!(diff.removed, vec!["legacy"]);
        assert_eq!(diff.changed, vec!["start"]);

        let py_diff = diff_source_entities(
            "app.py",
            "def old():\n    pass\n\ndef keep(a):\n    return a\n",
            "def new():\n    pass\n\ndef keep(a, b):\n    return a + b\n",
        );
        assert_eq!(py_diff.added, vec!["new"]);
        assert_eq!(py_diff.removed, vec!["old"]);
        assert_eq!(py_diff.changed, vec!["keep"]);
    }

    #[test]
    fn diffs_go_ts_and_rust_modifier_entities_without_false_changes() {
        let go_before = "func (s *Srv) Start(port int) error {\n    return nil\n}\nfunc Old() {}\n";
        let go_after = "func (s *Srv) Start(port int, host string) error {\n    return nil\n}\nfunc New() {}\n";
        let go_diff = diff_source_entities("server.go", go_before, go_after);
        assert_eq!(go_diff.added, vec!["New"]);
        assert_eq!(go_diff.removed, vec!["Old"]);
        assert_eq!(go_diff.changed, vec!["Start"]);

        let ts_before = "export enum Mode { A }\nexport abstract class Base {}\n";
        let ts_after = "export enum Mode { A, B }\nexport interface Config { ok: boolean; }\n";
        let ts_diff = diff_source_entities("types.ts", ts_before, ts_after);
        assert_eq!(ts_diff.added, vec!["Config"]);
        assert_eq!(ts_diff.removed, vec!["Base"]);
        assert_eq!(ts_diff.changed, vec!["Mode"]);

        let rs_before = "pub(super) async unsafe fn exec(x: u8) {\n    let _ = x;\n}\n";
        let rs_after_body_only =
            "pub(super) async unsafe fn exec(x: u8) {\n    let y = x + 1;\n    let _ = y;\n}\n";
        let rs_same = diff_source_entities("lib.rs", rs_before, rs_after_body_only);
        assert!(rs_same.added.is_empty());
        assert!(rs_same.removed.is_empty());
        assert!(rs_same.changed.is_empty());

        let rs_after_sig = "pub(super) async unsafe fn exec(x: u16) {\n    let _ = x;\n}\n";
        let rs_diff = diff_source_entities("lib.rs", rs_before, rs_after_sig);
        assert_eq!(rs_diff.changed, vec!["exec"]);
    }
}

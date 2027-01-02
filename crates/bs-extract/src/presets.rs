//! Zero-LLM structured extraction presets and table-to-JSON helpers.
//!
//! Provides deterministic JSON extraction for common scraping tasks without
//! invoking any language model or external runtime.

use std::collections::{BTreeMap, HashSet};

use bs_core::traits::ExtractOptions;
use ego_tree::NodeRef;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use url::Url;

use crate::markdown::{extract_document, is_element_hidden};
use crate::markdown_fmt::resolve_url;
use crate::parser::{Document, DomNode, collect_descendant_text, push_collapsed_inline};

/// Built-in zero-LLM structured extraction presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionPreset {
    /// Main article prose, title, word count, and summary metadata.
    Article,
    /// Structured JSON objects extracted from HTML tables (expanding `colspan`/`rowspan`).
    Tables,
    /// Deduplicated visible hyperlinks with resolved URLs and internal/external flags.
    Links,
    /// Parsed `<script type="application/ld+json">` payloads.
    JsonLd,
    /// OpenGraph, Twitter Card, and standard `<meta>` tags.
    Og,
    /// Detected prices with currency, numeric amount, and billing period context.
    Pricing,
    /// HTML forms and their visible input/select/textarea fields.
    Forms,
    /// Visible heading outline (`h1`–`h6`).
    Headings,
}

impl ExtractionPreset {
    /// Parses a preset name case-insensitively (accepts `json-ld` and `json_ld`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "article" => Some(Self::Article),
            "tables" | "table" => Some(Self::Tables),
            "links" | "link" => Some(Self::Links),
            "jsonld" | "json_ld" => Some(Self::JsonLd),
            "og" | "opengraph" | "meta" => Some(Self::Og),
            "pricing" | "price" | "prices" => Some(Self::Pricing),
            "forms" | "form" => Some(Self::Forms),
            "headings" | "heading" => Some(Self::Headings),
            _ => None,
        }
    }

    /// Returns the canonical snake-case preset name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Article => "article",
            Self::Tables => "tables",
            Self::Links => "links",
            Self::JsonLd => "json_ld",
            Self::Og => "og",
            Self::Pricing => "pricing",
            Self::Forms => "forms",
            Self::Headings => "headings",
        }
    }
}

/// Executes a zero-LLM [`ExtractionPreset`] on a parsed [`Document`].
#[must_use]
pub fn extract_preset(doc: &Document, preset: ExtractionPreset) -> Value {
    match preset {
        ExtractionPreset::Article => extract_article(doc),
        ExtractionPreset::Tables => Value::Array(extract_tables_json(doc)),
        ExtractionPreset::Links => Value::Array(extract_links_json(doc)),
        ExtractionPreset::JsonLd => Value::Array(extract_json_ld(doc)),
        ExtractionPreset::Og => extract_og(doc),
        ExtractionPreset::Pricing => Value::Array(extract_pricing(doc)),
        ExtractionPreset::Forms => Value::Array(extract_forms(doc)),
        ExtractionPreset::Headings => Value::Array(extract_headings(doc)),
    }
}

fn extract_article(doc: &Document) -> Value {
    let mut scratch = String::new();
    let opts = ExtractOptions::markdown(&doc.base_url);
    let page = extract_document(doc, &opts, &mut scratch).unwrap_or_else(|_| {
        bs_core::traits::ExtractedPage {
            url: doc.base_url.clone(),
            title: doc.title(),
            text: String::new(),
            link_count: doc.link_count(),
        }
    });
    let word_count = page.text.split_whitespace().count();
    let description = extract_meta_value(doc, &["og:description", "description"]);

    json!({
        "url": page.url,
        "title": page.title,
        "description": description,
        "word_count": word_count,
        "link_count": page.link_count,
        "text": page.text,
    })
}

/// Extracts all visible HTML `<table>` elements into structured JSON objects
/// mapping column headers to row cell values, safely expanding `colspan`/`rowspan`.
#[must_use]
pub fn extract_tables_json(doc: &Document) -> Vec<Value> {
    let mut tables = Vec::new();
    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        if el.tag() != "table" || is_element_hidden(el) || has_hidden_ancestor(node) {
            continue;
        }
        // Reject explicit layout tables and wrappers containing nested tables.
        if is_presentation_table(node) || has_descendant_table(node) {
            continue;
        }
        let grid = expand_table_grid(node);
        if grid.is_empty() {
            continue;
        }
        let max_cols = grid.iter().map(Vec::len).max().unwrap_or(0);
        // Reject empty tables and trivial 1-column wrapper tables.
        if max_cols <= 1 {
            continue;
        }

        let (header_rows, has_explicit_header) = detect_header_rows(node, &grid);
        let headers: Vec<String> = (0..max_cols)
            .map(|col| {
                let combined = if has_explicit_header {
                    combine_header_column(&grid, &header_rows, col)
                } else {
                    String::new()
                };
                if combined.is_empty() {
                    format!("col_{}", col + 1)
                } else {
                    combined
                }
            })
            .collect();

        let skip_rows: HashSet<usize> = if has_explicit_header {
            header_rows.into_iter().collect()
        } else {
            HashSet::new()
        };

        let mut rows = Vec::new();
        for (idx, row) in grid.iter().enumerate() {
            if skip_rows.contains(&idx) || row.iter().all(|c| c.trim().is_empty()) {
                continue;
            }
            let mut obj = Map::new();
            for (col, header) in headers.iter().enumerate() {
                let val = row.get(col).map_or("", String::as_str);
                obj.insert(header.clone(), Value::String(val.to_owned()));
            }
            rows.push(Value::Object(obj));
        }

        tables.push(json!({
            "headers": headers,
            "rows": rows,
        }));
    }
    tables
}

/// Maximum character count duplicated across subsequent `rowspan` rows.
const MAX_ROWSPAN_REPEAT_CHARS: usize = 200;

pub(crate) fn expand_table_grid(table: NodeRef<'_, DomNode>) -> Vec<Vec<String>> {
    let mut tr_nodes = Vec::new();
    collect_direct_table_rows(table, &mut tr_nodes);

    let mut grid: Vec<Vec<String>> = Vec::with_capacity(tr_nodes.len());
    // Pending rowspans: (remaining_rows, cell_text)
    let mut pending: Vec<Option<(usize, String)>> = Vec::new();

    for tr in tr_nodes {
        let mut row = Vec::new();
        let mut col = 0usize;

        let cells: Vec<NodeRef<'_, DomNode>> = tr
            .children()
            .filter(|c| {
                c.value()
                    .as_element()
                    .is_some_and(|el| matches!(el.tag(), "td" | "th") && !is_element_hidden(el))
            })
            .collect();

        let mut cell_iter = cells.into_iter().peekable();
        while cell_iter.peek().is_some() || col < pending.len() {
            if let Some(Some((rem, text))) = pending.get_mut(col) {
                row.push(text.clone());
                if *rem <= 1 {
                    pending[col] = None;
                } else {
                    *rem -= 1;
                }
                col += 1;
                continue;
            }
            if let Some(cell) = cell_iter.next() {
                let el = cell.value().as_element();
                let colspan = el
                    .and_then(|e| e.attr("colspan"))
                    .and_then(|s| s.trim().parse::<usize>().ok())
                    .unwrap_or(1)
                    .clamp(1, 32);
                let rowspan = el
                    .and_then(|e| e.attr("rowspan"))
                    .and_then(|s| s.trim().parse::<usize>().ok())
                    .unwrap_or(1)
                    .clamp(1, 64);

                let text = collapse_node_text(cell);
                for offset in 0..colspan {
                    let target = col + offset;
                    let cell_val = if offset == 0 {
                        text.clone()
                    } else {
                        String::new()
                    };
                    row.push(cell_val.clone());
                    if rowspan > 1 {
                        if pending.len() <= target {
                            pending.resize(target + 1, None);
                        }
                        let repeat_val = if cell_val.chars().count() <= MAX_ROWSPAN_REPEAT_CHARS {
                            cell_val
                        } else {
                            String::new()
                        };
                        pending[target] = Some((rowspan - 1, repeat_val));
                    }
                }
                col += colspan;
            } else {
                row.push(String::new());
                col += 1;
            }
        }
        grid.push(row);
    }

    grid
}

fn collect_direct_table_rows<'a>(node: NodeRef<'a, DomNode>, out: &mut Vec<NodeRef<'a, DomNode>>) {
    for child in node.children() {
        let Some(el) = child.value().as_element() else {
            continue;
        };
        if is_element_hidden(el) {
            continue;
        }
        match el.tag() {
            "tr" => out.push(child),
            "thead" | "tbody" | "tfoot" => collect_direct_table_rows(child, out),
            _ => {}
        }
    }
}

const MAX_THEAD_HEADER_ROWS: usize = 3;

fn detect_header_rows(table: NodeRef<'_, DomNode>, grid: &[Vec<String>]) -> (Vec<usize>, bool) {
    let mut rows = Vec::new();
    collect_direct_table_rows(table, &mut rows);
    let thead_indices: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, tr)| is_in_thead(**tr))
        .take(MAX_THEAD_HEADER_ROWS)
        .map(|(idx, _)| idx)
        .collect();
    if !thead_indices.is_empty() {
        return (thead_indices, true);
    }
    if let Some(first_tr) = rows.first() {
        let has_th = first_tr
            .children()
            .any(|c| c.value().as_element().is_some_and(|el| el.tag() == "th"));
        if has_th {
            return (vec![0], true);
        }
    }
    if grid.len() >= 2 {
        return (vec![0], true);
    }
    (Vec::new(), false)
}

fn combine_header_column(grid: &[Vec<String>], header_rows: &[usize], col: usize) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for &row_idx in header_rows {
        let raw = grid
            .get(row_idx)
            .and_then(|row| row.get(col))
            .map(String::as_str)
            .unwrap_or("")
            .trim();
        if raw.is_empty() {
            continue;
        }
        if parts.last().copied() != Some(raw) {
            parts.push(raw);
        }
    }
    parts.join(" ")
}

fn is_in_thead(tr: NodeRef<'_, DomNode>) -> bool {
    tr.parent()
        .and_then(|p| p.value().as_element())
        .is_some_and(|el| el.tag() == "thead")
}

fn is_presentation_table(node: NodeRef<'_, DomNode>) -> bool {
    let Some(el) = node.value().as_element() else {
        return false;
    };
    if el.attr("datatable").is_some_and(|v| v.trim() == "0") {
        return true;
    }
    el.attr("role").is_some_and(|role| {
        let trimmed = role.trim();
        trimmed.eq_ignore_ascii_case("presentation") || trimmed.eq_ignore_ascii_case("none")
    })
}

fn has_descendant_table(node: NodeRef<'_, DomNode>) -> bool {
    let mut stack: Vec<NodeRef<'_, DomNode>> = node.children().collect();
    while let Some(cur) = stack.pop() {
        if let Some(el) = cur.value().as_element() {
            if el.tag() == "table" {
                return true;
            }
            stack.extend(cur.children());
        }
    }
    false
}

fn extract_links_json(doc: &Document) -> Vec<Value> {
    let base_parsed = Url::parse(&doc.base_url).ok();
    let base_host = base_parsed.as_ref().and_then(Url::host_str);
    let mut seen = HashSet::new();
    let mut links = Vec::new();

    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        if !matches!(el.tag(), "a" | "area") || is_element_hidden(el) || has_hidden_ancestor(node) {
            continue;
        }
        let Some(raw_href) = el.attr("href").map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(resolved) = resolve_url(&doc.base_url, base_parsed.as_ref(), raw_href) else {
            continue;
        };
        let lower = resolved.to_ascii_lowercase();
        let is_contact = lower.starts_with("mailto:") || lower.starts_with("tel:");
        if !lower.starts_with("http://") && !lower.starts_with("https://") && !is_contact {
            continue;
        }
        if !seen.insert(resolved.clone()) {
            continue;
        }
        let internal = base_host.is_some_and(|host| {
            Url::parse(&resolved)
                .ok()
                .and_then(|u| u.host_str().map(|h| h == host))
                .unwrap_or(false)
        });
        let text = collapse_node_text(node);
        links.push(json!({
            "text": text,
            "href": resolved,
            "rel": el.attr("rel"),
            "internal": internal,
        }));
    }

    links
}

fn extract_json_ld(doc: &Document) -> Vec<Value> {
    let mut payloads = Vec::new();
    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        if el.tag() == "script"
            && el
                .attr("type")
                .is_some_and(|t| t.eq_ignore_ascii_case("application/ld+json"))
        {
            let mut raw = String::new();
            collect_descendant_text(node, &mut raw);
            if let Ok(val) = serde_json::from_str::<Value>(raw.trim()) {
                payloads.push(val);
            }
        }
    }
    payloads
}

fn extract_og(doc: &Document) -> Value {
    let mut map = BTreeMap::new();
    let title = doc.title();
    if !title.is_empty() {
        map.insert("title".to_owned(), title);
    }

    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        match el.tag() {
            "meta" => {
                let key = el
                    .attr("property")
                    .or_else(|| el.attr("name"))
                    .map(|k| k.trim().to_ascii_lowercase());
                let content = el.attr("content").map(str::trim).filter(|s| !s.is_empty());
                if let (Some(k), Some(c)) = (key, content)
                    && (k.starts_with("og:")
                        || k.starts_with("twitter:")
                        || matches!(k.as_str(), "description" | "author" | "keywords" | "robots"))
                {
                    map.entry(k).or_insert_with(|| c.to_owned());
                }
            }
            "link" => {
                if el
                    .attr("rel")
                    .is_some_and(|r| r.eq_ignore_ascii_case("canonical"))
                    && let Some(href) = el.attr("href").map(str::trim).filter(|s| !s.is_empty())
                {
                    map.entry("canonical".to_owned())
                        .or_insert_with(|| href.to_owned());
                }
            }
            _ => {}
        }
    }

    serde_json::to_value(map).unwrap_or(Value::Object(Map::new()))
}

fn extract_pricing(doc: &Document) -> Vec<Value> {
    let re = Regex::new(
        r"(?i)(?P<sym>[$€£¥])\s*(?P<num>\d{1,3}(?:[.,]\d{3})*(?:[.,]\d{1,2})?|\d+(?:[.,]\d{1,2})?)(?:\s*(?:/|per\s+)(?P<period>mo(?:nth)?|yr|year|wk|week|day|user|seat))?"
    )
    .expect("valid pricing regex");

    let mut seen = HashSet::new();
    let mut results = Vec::new();

    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        if !matches!(
            el.tag(),
            "p" | "span" | "div" | "li" | "td" | "th" | "h2" | "h3" | "h4" | "strong" | "b"
        ) || is_element_hidden(el)
            || has_hidden_ancestor(node)
        {
            continue;
        }
        // Inspect leaf-ish elements so containers don't duplicate child prices.
        if node.children().any(|c| {
            c.value().as_element().is_some_and(|ce| {
                matches!(
                    ce.tag(),
                    "div" | "section" | "article" | "table" | "ul" | "ol" | "tr"
                )
            })
        }) {
            continue;
        }
        let text = collapse_node_text(node);
        if text.is_empty() || text.len() > 240 {
            continue;
        }
        for cap in re.captures_iter(&text) {
            let raw = cap.get(0).map_or("", |m| m.as_str()).trim().to_owned();
            if !seen.insert(format!("{raw}|{text}")) {
                continue;
            }
            let sym = cap.name("sym").map_or("", |m| m.as_str());
            let currency = match sym {
                "$" => "USD",
                "€" => "EUR",
                "£" => "GBP",
                "¥" => "JPY",
                _ => sym,
            };
            let amount = cap.name("num").map_or("", |m| m.as_str());
            let period = cap.name("period").map(|m| m.as_str().to_ascii_lowercase());
            results.push(json!({
                "currency": currency,
                "amount": amount,
                "period": period,
                "raw": raw,
                "context": text,
            }));
        }
    }

    results
}

fn extract_forms(doc: &Document) -> Vec<Value> {
    let base_parsed = Url::parse(&doc.base_url).ok();
    let mut labels_by_for: BTreeMap<String, String> = BTreeMap::new();
    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        if el.tag() != "label" || is_element_hidden(el) || has_hidden_ancestor(node) {
            continue;
        }
        let Some(target_id) = el.attr("for").map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let text = collapse_node_text(node);
        if !text.is_empty() {
            labels_by_for.entry(target_id.to_owned()).or_insert(text);
        }
    }

    let mut forms = Vec::new();

    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        if el.tag() != "form" || is_element_hidden(el) {
            continue;
        }
        let action = el
            .attr("action")
            .and_then(|a| resolve_url(&doc.base_url, base_parsed.as_ref(), a.trim()));
        let method = el
            .attr("method")
            .map(|m| m.trim().to_ascii_uppercase())
            .unwrap_or_else(|| "GET".to_owned());
        let enctype = el.attr("enctype").map(|e| e.trim().to_ascii_lowercase());
        let autocomplete = el
            .attr("autocomplete")
            .map(|a| a.trim().to_ascii_lowercase());

        let mut fields = Vec::new();
        let mut submit_buttons = Vec::new();
        let mut stack: Vec<NodeRef<'_, DomNode>> = node.children().collect();
        stack.reverse();
        while let Some(cur) = stack.pop() {
            let Some(fel) = cur.value().as_element() else {
                continue;
            };
            if is_element_hidden(fel) {
                continue;
            }
            match fel.tag() {
                "button" => {
                    let btn_type = fel.attr("type").map(|t| t.trim().to_ascii_lowercase());
                    if btn_type.as_deref().is_none()
                        || matches!(btn_type.as_deref(), Some("") | Some("submit"))
                    {
                        submit_buttons.push(json!({
                            "tag": "button",
                            "type": btn_type.unwrap_or_else(|| "submit".to_owned()),
                            "name": fel.attr("name"),
                            "value": fel.attr("value"),
                            "text": collapse_node_text(cur),
                        }));
                    }
                }
                "input" | "select" | "textarea" => {
                    let input_type = fel.attr("type").map(|t| t.trim().to_ascii_lowercase());
                    if fel.tag() == "input" && input_type.as_deref() == Some("hidden") {
                        continue;
                    }
                    if fel.tag() == "input"
                        && matches!(input_type.as_deref(), Some("submit") | Some("image"))
                    {
                        let text = fel
                            .attr("value")
                            .or_else(|| fel.attr("alt"))
                            .map(str::trim)
                            .unwrap_or("")
                            .to_owned();
                        submit_buttons.push(json!({
                            "tag": "input",
                            "type": input_type,
                            "name": fel.attr("name"),
                            "value": fel.attr("value"),
                            "text": text,
                        }));
                    }
                    let mut options = Vec::new();
                    let mut option_items = Vec::new();
                    if fel.tag() == "select" {
                        let mut opt_stack: Vec<NodeRef<'_, DomNode>> = cur.children().collect();
                        opt_stack.reverse();
                        while let Some(opt_node) = opt_stack.pop() {
                            let Some(oel) = opt_node.value().as_element() else {
                                continue;
                            };
                            if is_element_hidden(oel) {
                                continue;
                            }
                            if oel.tag() == "option" {
                                let text = collapse_node_text(opt_node);
                                let value = oel
                                    .attr("value")
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| text.clone());
                                let label = oel
                                    .attr("label")
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| text.clone());
                                if !text.is_empty() {
                                    options.push(text);
                                }
                                option_items.push(json!({
                                    "value": value,
                                    "label": label,
                                }));
                            } else if oel.tag() == "optgroup" {
                                let start = opt_stack.len();
                                opt_stack.extend(opt_node.children());
                                opt_stack[start..].reverse();
                            }
                        }
                    }
                    let label = fel
                        .attr("aria-label")
                        .map(str::to_owned)
                        .or_else(|| fel.id().and_then(|id| labels_by_for.get(id).cloned()));
                    let minlength = fel
                        .attr("minlength")
                        .and_then(|v| v.trim().parse::<u64>().ok());
                    let maxlength = fel
                        .attr("maxlength")
                        .and_then(|v| v.trim().parse::<u64>().ok());
                    fields.push(json!({
                        "tag": fel.tag(),
                        "type": input_type,
                        "name": fel.attr("name"),
                        "id": fel.id(),
                        "placeholder": fel.attr("placeholder"),
                        "label": label,
                        "autocomplete": fel.attr("autocomplete").map(|a| a.trim().to_ascii_lowercase()),
                        "required": fel.has_attr("required"),
                        "minlength": minlength,
                        "maxlength": maxlength,
                        "min": fel.attr("min").map(str::trim),
                        "max": fel.attr("max").map(str::trim),
                        "pattern": fel.attr("pattern"),
                        "options": options,
                        "option_items": option_items,
                    }));
                }
                _ => {
                    let start = stack.len();
                    stack.extend(cur.children());
                    stack[start..].reverse();
                }
            }
        }

        forms.push(json!({
            "id": el.id(),
            "name": el.attr("name"),
            "action": action,
            "method": method,
            "enctype": enctype,
            "autocomplete": autocomplete,
            "fields": fields,
            "submit_buttons": submit_buttons,
        }));
    }

    forms
}

fn extract_headings(doc: &Document) -> Vec<Value> {
    let mut headings = Vec::new();
    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        let tag = el.tag();
        if !matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
            || is_element_hidden(el)
            || has_hidden_ancestor(node)
        {
            continue;
        }
        let text = collapse_node_text(node);
        if text.is_empty() {
            continue;
        }
        let level = tag.as_bytes()[1].saturating_sub(b'0');
        headings.push(json!({
            "level": level,
            "text": text,
            "id": el.id(),
        }));
    }
    headings
}

fn extract_meta_value(doc: &Document, keys: &[&str]) -> Option<String> {
    for target in keys {
        for node in doc.tree.nodes() {
            let Some(el) = node.value().as_element() else {
                continue;
            };
            if el.tag() == "meta" {
                let key = el.attr("property").or_else(|| el.attr("name"));
                if key.is_some_and(|k| k.eq_ignore_ascii_case(target))
                    && let Some(content) =
                        el.attr("content").map(str::trim).filter(|s| !s.is_empty())
                {
                    return Some(content.to_owned());
                }
            }
        }
    }
    None
}

fn has_hidden_ancestor(node: NodeRef<'_, DomNode>) -> bool {
    let mut cur = node.parent();
    while let Some(parent) = cur {
        if let Some(el) = parent.value().as_element()
            && is_element_hidden(el)
        {
            return true;
        }
        cur = parent.parent();
    }
    false
}

fn collapse_node_text(node: NodeRef<'_, DomNode>) -> String {
    let mut raw = String::new();
    collect_descendant_text(node, &mut raw);
    let mut collapsed = String::with_capacity(raw.len());
    push_collapsed_inline(&raw, &mut collapsed);
    collapsed.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tables_json_with_colspan_and_rowspan() {
        let html = br#"
        <html><body>
          <table>
            <thead><tr><th>Plan</th><th>Price</th><th>Notes</th></tr></thead>
            <tbody>
              <tr><td rowspan="2">Pro</td><td>$29/mo</td><td>Standard</td></tr>
              <tr><td>$290/yr</td><td>Annual</td></tr>
              <tr><td colspan="2">Enterprise</td><td>Contact sales</td></tr>
            </tbody>
          </table>
        </body></html>"#;

        let doc = Document::parse(html, "https://example.com/", Some("utf-8"));
        let tables = extract_tables_json(&doc);
        assert_eq!(tables.len(), 1);
        let rows = tables[0]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["Plan"], "Pro");
        assert_eq!(rows[1]["Plan"], "Pro");
        assert_eq!(rows[1]["Price"], "$290/yr");
        assert_eq!(rows[2]["Plan"], "Enterprise");
        assert_eq!(rows[2]["Price"], "");
        assert_eq!(rows[2]["Notes"], "Contact sales");
    }

    #[test]
    fn rejects_layout_and_single_column_tables() {
        let html = br#"
        <html><body>
          <table role="presentation"><tr><td>A</td><td>B</td></tr></table>
          <table role="NONE"><tr><td>C</td><td>D</td></tr></table>
          <table><tr><td>Single wrapper cell</td></tr><tr><td>Row 2</td></tr></table>
          <table>
            <thead><tr><td>Name</td><td>Value</td></tr></thead>
            <tbody><tr><td>Alpha</td><td>42</td></tr></tbody>
          </table>
        </body></html>"#;

        let doc = Document::parse(html, "https://example.com/", Some("utf-8"));
        let tables = extract_tables_json(&doc);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0]["headers"], json!(["Name", "Value"]));
        assert_eq!(tables[0]["rows"][0]["Name"], "Alpha");
        assert_eq!(tables[0]["rows"][0]["Value"], "42");
    }

    #[test]
    fn recognizes_thead_headers_even_after_tbody() {
        let html = br#"
        <html><body>
          <table>
            <tbody><tr><td>Beta</td><td>99</td></tr></tbody>
            <thead><tr><th>Key</th><th>Score</th></tr></thead>
          </table>
        </body></html>"#;

        let doc = Document::parse(html, "https://example.com/", Some("utf-8"));
        let tables = extract_tables_json(&doc);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0]["headers"], json!(["Key", "Score"]));
        assert_eq!(tables[0]["rows"].as_array().unwrap().len(), 1);
        assert_eq!(tables[0]["rows"][0]["Key"], "Beta");
        assert_eq!(tables[0]["rows"][0]["Score"], "99");
    }

    #[test]
    fn caps_rowspan_text_duplication_over_200_chars() {
        let long_text = "x".repeat(201);
        let html = format!(
            r#"<html><body><table>
              <thead><tr><th>Long</th><th>Col</th></tr></thead>
              <tbody>
                <tr><td rowspan="2">{long_text}</td><td>First</td></tr>
                <tr><td>Second</td></tr>
              </tbody>
            </table></body></html>"#
        );

        let doc = Document::parse(html.as_bytes(), "https://example.com/", Some("utf-8"));
        let tables = extract_tables_json(&doc);
        assert_eq!(tables.len(), 1);
        let rows = tables[0]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["Long"], long_text);
        assert_eq!(rows[1]["Long"], "");
        assert_eq!(rows[1]["Col"], "Second");
    }

    #[test]
    fn combines_multi_row_thead_and_rejects_datatable_zero() {
        let html = br#"
        <html><body>
          <table datatable="0">
            <thead><tr><th>Ignored</th><th>Layout</th></tr></thead>
            <tbody><tr><td>A</td><td>B</td></tr></tbody>
          </table>
          <table>
            <thead>
              <tr><th>Plan</th><th colspan="2">Sales</th></tr>
              <tr><th></th><th>Q1</th><th>Q2</th></tr>
            </thead>
            <tbody>
              <tr><td>Pro</td><td>100</td><td>140</td></tr>
            </tbody>
          </table>
        </body></html>"#;

        let doc = Document::parse(html, "https://example.com/", Some("utf-8"));
        let tables = extract_tables_json(&doc);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0]["headers"], json!(["Plan", "Sales Q1", "Q2"]));
        let rows = tables[0]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["Plan"], "Pro");
        assert_eq!(rows[0]["Sales Q1"], "100");
        assert_eq!(rows[0]["Q2"], "140");
    }

    #[test]
    fn extracts_all_presets() {
        let html = br#"
        <html>
          <head>
            <title>Acme Pricing</title>
            <meta property="og:title" content="Acme OG">
            <meta name="description" content="Fast widgets">
            <script type="application/ld+json">{"@type":"Product","name":"Acme"}</script>
          </head>
          <body>
            <main>
              <h1>Plans</h1>
              <p>Starter plan is $19/mo for small teams.</p>
              <a href="/buy">Buy now</a>
              <form name="signup" action="/signup" method="post">
                <input type="email" name="email" required placeholder="Work email">
                <select name="size"><option>1-10</option><option>11-50</option></select>
              </form>
            </main>
          </body>
        </html>"#;

        let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
        assert_eq!(
            ExtractionPreset::parse("json-ld"),
            Some(ExtractionPreset::JsonLd)
        );
        assert_eq!(
            extract_preset(&doc, ExtractionPreset::Og)["og:title"],
            "Acme OG"
        );
        assert_eq!(
            extract_preset(&doc, ExtractionPreset::JsonLd)[0]["name"],
            "Acme"
        );
        assert_eq!(
            extract_preset(&doc, ExtractionPreset::Headings)[0]["text"],
            "Plans"
        );
        assert_eq!(
            extract_preset(&doc, ExtractionPreset::Links)[0]["href"],
            "https://acme.test/buy"
        );
        assert_eq!(
            extract_preset(&doc, ExtractionPreset::Pricing)[0]["currency"],
            "USD"
        );
        assert_eq!(
            extract_preset(&doc, ExtractionPreset::Pricing)[0]["amount"],
            "19"
        );
        assert_eq!(
            extract_preset(&doc, ExtractionPreset::Pricing)[0]["period"],
            "mo"
        );
        assert_eq!(
            extract_preset(&doc, ExtractionPreset::Forms)[0]["method"],
            "POST"
        );
        assert_eq!(
            extract_preset(&doc, ExtractionPreset::Article)["title"],
            "Acme Pricing"
        );
    }

    #[test]
    fn links_preset_preserves_mailto_and_tel_links() {
        let html = br#"<html><body>
            <a href="https://acme.test/docs">Docs</a>
            <a href="mailto:support@acme.test">Support</a>
            <a href="tel:+1-555-0199">Phone</a>
            <a href="javascript:alert(1)">Bad</a>
        </body></html>"#;
        let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
        let links = extract_preset(&doc, ExtractionPreset::Links);
        let arr = links.as_array().unwrap();
        let hrefs: Vec<&str> = arr.iter().filter_map(|v| v["href"].as_str()).collect();
        assert!(hrefs.contains(&"https://acme.test/docs"));
        assert!(hrefs.contains(&"mailto:support@acme.test"));
        assert!(hrefs.contains(&"tel:+1-555-0199"));
        assert!(!hrefs.iter().any(|h| h.starts_with("javascript:")));
    }

    #[test]
    fn extract_forms_enriches_labels_constraints_options_and_submits() {
        let html = br#"<html><body>
          <label for="user-email">Email Address</label>
          <form id="login" action="/auth" method="post" enctype="multipart/form-data" autocomplete="on">
            <input id="user-email" name="email" type="email" autocomplete="email" required minlength="5" maxlength="120" pattern=".+@.+\..+">
            <input id="age" name="age" type="number" min="18" max="99">
            <select name="role" id="role">
              <optgroup label="Staff">
                <option value="eng">Engineer</option>
                <option value="ops" label="Operations">Ops Team</option>
              </optgroup>
            </select>
            <button type="submit" name="action" value="go">Sign in</button>
            <input type="submit" name="alt" value="Quick Login">
          </form>
        </body></html>"#;

        let doc = Document::parse(html, "https://acme.test/", Some("utf-8"));
        let forms = extract_forms(&doc);
        assert_eq!(forms.len(), 1);
        let form = &forms[0];
        assert_eq!(form["enctype"], "multipart/form-data");
        assert_eq!(form["autocomplete"], "on");

        let fields = form["fields"].as_array().unwrap();
        let email = &fields[0];
        assert_eq!(email["label"], "Email Address");
        assert_eq!(email["autocomplete"], "email");
        assert_eq!(email["required"], true);
        assert_eq!(email["minlength"], 5);
        assert_eq!(email["maxlength"], 120);
        assert_eq!(email["pattern"], ".+@.+\\..+");

        let age = &fields[1];
        assert_eq!(age["min"], "18");
        assert_eq!(age["max"], "99");

        let role = &fields[2];
        assert_eq!(role["options"], json!(["Engineer", "Ops Team"]));
        assert_eq!(
            role["option_items"],
            json!([
                {"value": "eng", "label": "Engineer"},
                {"value": "ops", "label": "Operations"}
            ])
        );

        let submits = form["submit_buttons"].as_array().unwrap();
        assert_eq!(submits.len(), 2);
        assert_eq!(submits[0]["text"], "Sign in");
        assert_eq!(submits[0]["name"], "action");
        assert_eq!(submits[0]["value"], "go");
        assert_eq!(submits[1]["tag"], "input");
        assert_eq!(submits[1]["value"], "Quick Login");
    }
}

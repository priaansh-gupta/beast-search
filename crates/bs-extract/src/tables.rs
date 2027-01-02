#![forbid(unsafe_code)]
//! Automatic HTML `<table>`, JSON-LD repeated list, and repeating card-grid extractor.
//!
//! Uses `bs-extract`'s built-in `O(n)` `ego-tree` DOM parser (zero extra dependencies)
//! and exports clean rows as JSON, RFC-4180 CSV, or aligned Markdown tables with semantic
//! column naming, deduplication, relative URL resolution, and `>70%` sparsity warnings.

use std::collections::{BTreeMap, HashSet};

use ego_tree::NodeRef;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::parser::{Document, DomNode, collect_descendant_text};

/// Source structure detected by [`extract_tables`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableSourceKind {
    /// Standard HTML `<table>` with rows and columns.
    HtmlTable,
    /// Repeated `schema.org` / JSON-LD entity list.
    JsonLdList,
    /// Repeated sibling DOM card/list items.
    CardGrid,
}

/// Structured table extracted from a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedTable {
    /// Which structural detector produced this table.
    pub kind: TableSourceKind,
    /// Ordered semantic column names.
    pub headers: Vec<String>,
    /// Extracted row records keyed by header name.
    pub rows: Vec<BTreeMap<String, String>>,
    /// Warnings such as columns empty in `>70%` of rows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Extracts structured tables, JSON-LD lists, and repeating card grids from HTML.
#[must_use]
pub fn extract_tables(html: &str, base_url: Option<&str>) -> Vec<ExtractedTable> {
    let doc = Document::parse_str(html, base_url.unwrap_or(""));
    let mut tables = Vec::new();

    extract_html_tables(&doc, base_url, &mut tables);
    extract_json_ld_lists(&doc, &mut tables);
    if tables.is_empty() {
        extract_card_grids(&doc, base_url, &mut tables);
    }

    tables
}

/// Computes `>70%` empty column sparsity warnings for a table.
#[must_use]
pub fn compute_sparsity_warnings(
    headers: &[String],
    rows: &[BTreeMap<String, String>],
) -> Vec<String> {
    if rows.is_empty() {
        return Vec::new();
    }
    let total = rows.len() as f64;
    let mut warnings = Vec::new();
    for h in headers {
        let empty = rows
            .iter()
            .filter(|r| r.get(h).is_none_or(|v| v.trim().is_empty()))
            .count();
        let ratio = (empty as f64) / total;
        if ratio > 0.70 {
            warnings.push(format!(
                "sparse column '{h}': {empty}/{} rows ({:.0}%) empty",
                rows.len(),
                ratio * 100.0
            ));
        }
    }
    warnings
}

/// Renders an [`ExtractedTable`] as RFC-4180 CSV.
#[must_use]
pub fn table_to_csv(table: &ExtractedTable) -> String {
    let mut out = String::new();
    out.push_str(
        &table
            .headers
            .iter()
            .map(|h| csv_escape(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push('\n');
    for row in &table.rows {
        let line = table
            .headers
            .iter()
            .map(|h| csv_escape(row.get(h).map_or("", String::as_str)))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Renders an [`ExtractedTable`] as a Markdown table.
#[must_use]
pub fn table_to_markdown(table: &ExtractedTable) -> String {
    if table.headers.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    out.push_str("| ");
    out.push_str(
        &table
            .headers
            .iter()
            .map(|h| h.replace(['\n', '\r'], " ").replace('|', "\\|"))
            .collect::<Vec<_>>()
            .join(" | "),
    );
    out.push_str(" |\n| ");
    out.push_str(
        &table
            .headers
            .iter()
            .map(|_| "---")
            .collect::<Vec<_>>()
            .join(" | "),
    );
    out.push_str(" |\n");
    for row in &table.rows {
        out.push_str("| ");
        out.push_str(
            &table
                .headers
                .iter()
                .map(|h| {
                    row.get(h)
                        .map_or("", String::as_str)
                        .replace(['\n', '\r'], " ")
                        .replace('|', "\\|")
                })
                .collect::<Vec<_>>()
                .join(" | "),
        );
        out.push_str(" |\n");
    }
    out
}

fn csv_escape(field: &str) -> String {
    let safe = if field.starts_with(['=', '+', '-', '@', '\t', '\r'])
        || field.trim_start().starts_with(['=', '+', '-', '@'])
    {
        format!("'{field}")
    } else {
        field.to_string()
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn normalize_ws(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn node_text(node: NodeRef<'_, DomNode>) -> String {
    let mut raw = String::new();
    collect_descendant_text(node, &mut raw);
    normalize_ws(&raw)
}

fn resolve_href(href: &str, base_url: Option<&str>) -> String {
    let trimmed = href.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(base) = base_url
        && let Ok(base_parsed) = url::Url::parse(base)
        && let Ok(joined) = base_parsed.join(trimmed)
    {
        return joined.to_string();
    }
    trimmed.to_string()
}

fn first_href(node: NodeRef<'_, DomNode>, base_url: Option<&str>) -> String {
    for desc in node.descendants() {
        if let Some(el) = desc.value().as_element()
            && el.tag() == "a"
            && let Some(href) = el.attr("href")
        {
            let resolved = resolve_href(href, base_url);
            if !resolved.is_empty() {
                return resolved;
            }
        }
    }
    String::new()
}

fn first_heading_text(node: NodeRef<'_, DomNode>) -> Option<String> {
    for desc in node.descendants() {
        if let Some(el) = desc.value().as_element()
            && matches!(el.tag(), "h1" | "h2" | "h3" | "h4")
        {
            let text = node_text(desc);
            if !text.is_empty() {
                return Some(text);
            }
        }
    }
    None
}

fn infer_column_name(sample: &str, idx: usize) -> String {
    let lower = sample.trim().to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        if lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".png")
            || lower.ends_with(".webp")
        {
            return format!("image_url_{}", idx + 1);
        }
        return format!("url_{}", idx + 1);
    }
    if sample.starts_with(['$', '€', '£', '₹', '¥']) {
        return "price".to_string();
    }
    format!("field_{}", idx + 1)
}

fn dedup_headers(raw: Vec<String>) -> Vec<String> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    raw.into_iter()
        .map(|h| {
            let base = if h.trim().is_empty() {
                "field".to_string()
            } else {
                h.trim().to_string()
            };
            let count = seen.entry(base.clone()).or_insert(0);
            *count += 1;
            if *count == 1 {
                base
            } else {
                format!("{base}_{count}")
            }
        })
        .collect()
}

fn collect_table_rows<'a>(node: NodeRef<'a, DomNode>, out: &mut Vec<NodeRef<'a, DomNode>>) {
    for child in node.children() {
        let Some(el) = child.value().as_element() else {
            continue;
        };
        match el.tag() {
            "tr" => out.push(child),
            "thead" | "tbody" | "tfoot" => collect_table_rows(child, out),
            _ => {}
        }
    }
}

fn is_in_thead(tr: NodeRef<'_, DomNode>) -> bool {
    tr.parent()
        .and_then(|p| p.value().as_element())
        .is_some_and(|el| el.tag() == "thead")
}

fn is_all_th_row(tr: NodeRef<'_, DomNode>) -> bool {
    let mut saw_th = false;
    for c in tr.children() {
        if let Some(el) = c.value().as_element() {
            if el.tag() == "th" {
                saw_th = true;
            } else if el.tag() == "td" {
                return false;
            }
        }
    }
    saw_th
}

fn parse_table_span(val: &str, max: usize) -> usize {
    let s = val.trim();
    let end = s.bytes().take_while(u8::is_ascii_digit).count();
    if end == 0 {
        return 1;
    }
    s[..end].parse::<usize>().unwrap_or(1).clamp(1, max)
}

fn expand_rows_with_spans(
    tr_nodes: &[NodeRef<'_, DomNode>],
    repeat_colspan: &[bool],
) -> Vec<Vec<String>> {
    let mut grid: Vec<Vec<String>> = Vec::with_capacity(tr_nodes.len());
    let mut pending: Vec<Option<(usize, String)>> = Vec::new();

    for (r_idx, &tr) in tr_nodes.iter().enumerate() {
        let repeat_cs = repeat_colspan.get(r_idx).copied().unwrap_or(false);
        let mut row = Vec::new();
        let mut col = 0usize;
        let cells: Vec<NodeRef<'_, DomNode>> = tr
            .children()
            .filter(|c| {
                c.value()
                    .as_element()
                    .is_some_and(|e| matches!(e.tag(), "th" | "td"))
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
                    .map_or(1, |s| parse_table_span(s, 32));
                let rowspan = el
                    .and_then(|e| e.attr("rowspan"))
                    .map_or(1, |s| parse_table_span(s, 64));
                let text = node_text(cell);
                for offset in 0..colspan {
                    let target = col + offset;
                    let val = if offset == 0 || repeat_cs {
                        text.clone()
                    } else {
                        String::new()
                    };
                    row.push(val.clone());
                    if rowspan > 1 {
                        if pending.len() <= target {
                            pending.resize(target + 1, None);
                        }
                        pending[target] = Some((rowspan - 1, val));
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

fn combine_header_cols(grid: &[Vec<String>], header_indices: &[usize], col: usize) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for &idx in header_indices {
        let raw = grid
            .get(idx)
            .and_then(|r| r.get(col))
            .map_or("", String::as_str)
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

fn extract_html_tables(doc: &Document, base_url: Option<&str>, out: &mut Vec<ExtractedTable>) {
    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        if el.tag() != "table" {
            continue;
        }
        if el
            .attr("role")
            .is_some_and(|r| r.eq_ignore_ascii_case("presentation"))
        {
            continue;
        }

        let mut tr_nodes = Vec::new();
        collect_table_rows(node, &mut tr_nodes);
        if tr_nodes.is_empty() {
            continue;
        }

        let thead_indices: Vec<usize> = tr_nodes
            .iter()
            .enumerate()
            .filter(|(_, tr)| is_in_thead(**tr))
            .map(|(i, _)| i)
            .collect();

        let header_indices: Vec<usize> = if !thead_indices.is_empty() {
            thead_indices
        } else {
            tr_nodes
                .iter()
                .take_while(|tr| is_all_th_row(**tr))
                .enumerate()
                .map(|(i, _)| i)
                .collect()
        };
        let header_set: HashSet<usize> = header_indices.iter().copied().collect();
        let repeat_colspan: Vec<bool> = (0..tr_nodes.len())
            .map(|i| header_set.contains(&i))
            .collect();

        let grid = expand_rows_with_spans(&tr_nodes, &repeat_colspan);
        let mut raw_rows: Vec<Vec<String>> = Vec::new();
        let mut row_links: Vec<String> = Vec::new();
        let mut has_links = false;

        for (r_idx, cells) in grid.iter().enumerate() {
            if header_set.contains(&r_idx) {
                continue;
            }
            if cells.len() < 2 {
                continue;
            }
            let link = first_href(tr_nodes[r_idx], base_url);
            if !link.is_empty() {
                has_links = true;
            }
            row_links.push(link);
            raw_rows.push(cells.clone());
        }

        if raw_rows.is_empty() {
            continue;
        }
        let max_cols = raw_rows
            .iter()
            .chain(header_indices.iter().filter_map(|&i| grid.get(i)))
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        if max_cols < 2 {
            continue;
        }

        let mut headers: Vec<String> = if !header_indices.is_empty() {
            (0..max_cols)
                .map(|col| {
                    let combined = combine_header_cols(&grid, &header_indices, col);
                    if combined.is_empty() {
                        let sample = raw_rows[0].get(col).map_or("", String::as_str);
                        infer_column_name(sample, col)
                    } else {
                        combined
                    }
                })
                .collect()
        } else {
            Vec::new()
        };

        if headers.len() < max_cols {
            let first = &raw_rows[0];
            for i in headers.len()..max_cols {
                let sample = first.get(i).map_or("", String::as_str);
                headers.push(infer_column_name(sample, i));
            }
        }
        if has_links {
            headers.push("url".to_string());
        }
        let headers = dedup_headers(headers);

        let mut seen_rows = HashSet::new();
        let mut rows = Vec::new();
        for (idx, vals) in raw_rows.into_iter().enumerate() {
            let mut map = BTreeMap::new();
            for (c_idx, h) in headers.iter().enumerate() {
                if has_links && c_idx + 1 == headers.len() {
                    map.insert(h.clone(), row_links.get(idx).cloned().unwrap_or_default());
                } else {
                    map.insert(h.clone(), vals.get(c_idx).cloned().unwrap_or_default());
                }
            }
            let key = serde_json::to_string(&map).unwrap_or_default();
            if seen_rows.insert(key) {
                rows.push(map);
            }
        }

        let warnings = compute_sparsity_warnings(&headers, &rows);
        out.push(ExtractedTable {
            kind: TableSourceKind::HtmlTable,
            headers,
            rows,
            warnings,
        });
    }
}

fn extract_json_ld_lists(doc: &Document, out: &mut Vec<ExtractedTable>) {
    let mut items: Vec<BTreeMap<String, String>> = Vec::new();
    for node in doc.tree.nodes() {
        let Some(el) = node.value().as_element() else {
            continue;
        };
        if el.tag() != "script" {
            continue;
        }
        if !el
            .attr("type")
            .is_some_and(|t| t.eq_ignore_ascii_case("application/ld+json"))
        {
            continue;
        }
        let mut raw = String::new();
        collect_descendant_text(node, &mut raw);
        let Ok(val) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        collect_schema_items(&val, &mut items);
    }
    if items.len() < 2 {
        return;
    }
    let mut header_set = HashSet::new();
    let mut headers = Vec::new();
    for row in &items {
        for k in row.keys() {
            if header_set.insert(k.clone()) {
                headers.push(k.clone());
            }
        }
    }
    let warnings = compute_sparsity_warnings(&headers, &items);
    out.push(ExtractedTable {
        kind: TableSourceKind::JsonLdList,
        headers,
        rows: items,
        warnings,
    });
}

fn collect_schema_items(val: &Value, out: &mut Vec<BTreeMap<String, String>>) {
    match val {
        Value::Array(arr) => {
            for item in arr {
                collect_schema_items(item, out);
            }
        }
        Value::Object(map) => {
            let ty = map.get("@type").and_then(Value::as_str).unwrap_or("");
            if matches!(
                ty,
                "Product" | "JobPosting" | "Event" | "Recipe" | "Review" | "ListItem"
            ) {
                let mut row = BTreeMap::new();
                row.insert("type".to_string(), ty.to_string());
                for (k, v) in map {
                    if k.starts_with('@') {
                        continue;
                    }
                    if let Some(s) = v.as_str() {
                        row.insert(k.clone(), s.trim().to_string());
                    } else if let Some(n) = v.as_f64() {
                        row.insert(k.clone(), n.to_string());
                    } else if let Some(obj) = v.as_object()
                        && let Some(price) = obj.get("price")
                    {
                        row.insert(
                            "price".to_string(),
                            price.to_string().trim_matches('"').to_string(),
                        );
                    }
                }
                if row.len() > 1 {
                    out.push(row);
                }
                return;
            }
            if let Some(list) = map.get("itemListElement") {
                collect_schema_items(list, out);
            }
            if let Some(graph) = map.get("@graph") {
                collect_schema_items(graph, out);
            }
        }
        _ => {}
    }
}

fn extract_card_grids(doc: &Document, base_url: Option<&str>, out: &mut Vec<ExtractedTable>) {
    for parent in doc.tree.nodes() {
        let Some(p_el) = parent.value().as_element() else {
            continue;
        };
        if !matches!(p_el.tag(), "main" | "section" | "ul" | "ol" | "div") {
            continue;
        }
        let children: Vec<NodeRef<'_, DomNode>> = parent
            .children()
            .filter(|c| {
                c.value()
                    .as_element()
                    .is_some_and(|e| matches!(e.tag(), "article" | "li" | "div"))
            })
            .collect();
        if children.len() < 3 {
            continue;
        }
        let mut by_sig: BTreeMap<String, Vec<NodeRef<'_, DomNode>>> = BTreeMap::new();
        for ch in children {
            let Some(el) = ch.value().as_element() else {
                continue;
            };
            let mut classes: Vec<&str> =
                el.attr("class").unwrap_or("").split_whitespace().collect();
            classes.sort_unstable();
            let sig = format!("{}:{}", el.tag(), classes.join("."));
            by_sig.entry(sig).or_default().push(ch);
        }
        let Some((_, group)) = by_sig.into_iter().max_by_key(|(_, v)| v.len()) else {
            continue;
        };
        if group.len() < 3 {
            continue;
        }

        let mut rows = Vec::new();
        let mut seen = HashSet::new();
        for card in group {
            let summary = node_text(card);
            let title = first_heading_text(card).unwrap_or_else(|| summary.clone());
            let url = first_href(card, base_url);
            if title.is_empty() && url.is_empty() {
                continue;
            }
            let mut row = BTreeMap::new();
            row.insert("title".to_string(), title);
            row.insert("summary".to_string(), summary);
            row.insert("url".to_string(), url);
            let key = serde_json::to_string(&row).unwrap_or_default();
            if seen.insert(key) {
                rows.push(row);
            }
        }
        if rows.len() >= 3 {
            let headers = vec![
                "title".to_string(),
                "summary".to_string(),
                "url".to_string(),
            ];
            let warnings = compute_sparsity_warnings(&headers, &rows);
            out.push(ExtractedTable {
                kind: TableSourceKind::CardGrid,
                headers,
                rows,
                warnings,
            });
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_html_table_with_links_csv_and_markdown() {
        let html = r#"
        <table>
          <tr><th>Name</th><th>Price</th></tr>
          <tr><td><a href="/item/1">Widget</a></td><td>$10</td></tr>
          <tr><td><a href="/item/2">Gadget</a></td><td>$20</td></tr>
        </table>"#;
        let tables = extract_tables(html, Some("https://example.com/shop/"));
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].kind, TableSourceKind::HtmlTable);
        assert_eq!(tables[0].rows.len(), 2);
        assert_eq!(
            tables[0].rows[0].get("url").map(String::as_str),
            Some("https://example.com/item/1")
        );
        assert!(table_to_csv(&tables[0]).contains("Name,Price,url"));
        assert!(table_to_markdown(&tables[0]).contains("| Widget | $10 |"));
    }

    #[test]
    fn extracts_repeating_card_grid_and_warns_on_sparse_columns() {
        let html = r#"
        <div class="grid">
          <article class="card"><h3>One</h3><p>Desc 1</p><a href="/1">Read</a></article>
          <article class="card"><h3>Two</h3><p>Desc 2</p><a href="/2">Read</a></article>
          <article class="card"><h3>Three</h3><p>Desc 3</p><a href="/3">Read</a></article>
        </div>"#;
        let tables = extract_tables(html, Some("https://example.com/"));
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].kind, TableSourceKind::CardGrid);
        assert_eq!(tables[0].rows.len(), 3);

        let rows = vec![
            BTreeMap::from([
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), String::new()),
            ]),
            BTreeMap::from([
                ("a".to_string(), "2".to_string()),
                ("b".to_string(), String::new()),
            ]),
            BTreeMap::from([
                ("a".to_string(), "3".to_string()),
                ("b".to_string(), String::new()),
            ]),
            BTreeMap::from([
                ("a".to_string(), "4".to_string()),
                ("b".to_string(), "ok".to_string()),
            ]),
        ];
        let warnings = compute_sparsity_warnings(&["a".to_string(), "b".to_string()], &rows);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("sparse column 'b'"));
    }

    #[test]
    fn expands_multi_row_colspan_and_rowspan_headers_without_leaking_row() {
        let html = r#"
        <table>
          <thead>
            <tr><th rowspan="2">Browser</th><th colspan="2">Engine</th></tr>
            <tr><th>Layout</th><th>JS</th></tr>
          </thead>
          <tbody>
            <tr><td>Chrome</td><td>Blink</td><td>V8</td></tr>
            <tr><td>Firefox</td><td>Gecko</td><td>SpiderMonkey</td></tr>
          </tbody>
        </table>"#;
        let tables = extract_tables(html, None);
        assert_eq!(tables.len(), 1);
        assert_eq!(
            tables[0].headers,
            vec!["Browser", "Engine Layout", "Engine JS"]
        );
        assert_eq!(tables[0].rows.len(), 2);
        assert_eq!(
            tables[0].rows[0].get("Browser").map(String::as_str),
            Some("Chrome")
        );
        assert_eq!(
            tables[0].rows[0].get("Engine Layout").map(String::as_str),
            Some("Blink")
        );
        assert_eq!(
            tables[0].rows[0].get("Engine JS").map(String::as_str),
            Some("V8")
        );

        // Also works for bare leading <tr><th> rows without <thead>.
        let bare = r#"
        <table>
          <tr><th rowspan="2">Name</th><th colspan="2">Score</th></tr>
          <tr><th>Min</th><th>Max</th></tr>
          <tr><td>Alpha</td><td>10</td><td>20</td></tr>
        </table>"#;
        let bare_tables = extract_tables(bare, None);
        assert_eq!(bare_tables.len(), 1);
        assert_eq!(
            bare_tables[0].headers,
            vec!["Name", "Score Min", "Score Max"]
        );
        assert_eq!(bare_tables[0].rows.len(), 1);
        assert_eq!(
            bare_tables[0].rows[0].get("Name").map(String::as_str),
            Some("Alpha")
        );
    }
}

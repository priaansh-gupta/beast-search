//! Answer Engine Optimization (AEO): `Schema.org`/JSON-LD, question headings,
//! snippet readiness, and `keywords` analysis.

use bs_extract::Selector;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Extracted `Schema.org` / JSON-LD structured data summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaOrgReport {
    /// Whether at least one valid JSON-LD block was found.
    pub found: bool,
    /// Distinct `@type` values discovered (including inside `@graph`).
    pub types: Vec<String>,
    /// Whether `FAQPage` schema is present.
    pub has_faq_schema: bool,
    /// Whether `HowTo` schema is present.
    pub has_howto_schema: bool,
    /// Whether `QAPage` schema is present.
    pub has_qa_schema: bool,
    /// `datePublished` value if present.
    pub date_published: Option<String>,
    /// `dateModified` value if present.
    pub date_modified: Option<String>,
    /// Extracted author names.
    pub authors: Vec<String>,
}

/// Complete AEO visibility report for a page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AeoReport {
    /// Structured JSON-LD / Schema.org summary.
    pub schema_org: SchemaOrgReport,
    /// Question-style headings (`h1..h6`) suitable for answer engines.
    pub question_headings: Vec<String>,
    /// Snippet readiness score in `[0.0, 1.0]`.
    pub snippet_readiness: f32,
    /// Meta `keywords` or extracted top keywords.
    pub keywords: Vec<String>,
}

/// Extracts AEO signals (`Schema.org`, question headings, snippet readiness, `keywords`).
#[must_use]
pub fn analyze_aeo(sel: &Selector) -> AeoReport {
    let schema_org = extract_schema_org(sel);
    let question_headings = extract_question_headings(sel);
    let keywords = extract_keywords(sel);

    let mut readiness = 0.0_f32;
    if schema_org.found {
        readiness += 0.35;
    }
    if schema_org.has_faq_schema || schema_org.has_howto_schema || schema_org.has_qa_schema {
        readiness += 0.25;
    }
    if !question_headings.is_empty() {
        readiness += 0.20;
    }
    if !keywords.is_empty() {
        readiness += 0.10;
    }
    if schema_org.date_modified.is_some() || schema_org.date_published.is_some() {
        readiness += 0.10;
    }

    AeoReport {
        schema_org,
        question_headings,
        snippet_readiness: readiness.min(1.0),
        keywords,
    }
}

fn extract_schema_org(sel: &Selector) -> SchemaOrgReport {
    let mut report = SchemaOrgReport::default();
    let Ok(elements) = sel.css("script[type='application/ld+json']") else {
        return report;
    };

    for el in elements {
        let raw = el.text();
        let Ok(val) = serde_json::from_str::<Value>(raw.trim()) else {
            continue;
        };
        report.found = true;
        collect_json_ld_node(&val, &mut report);
    }
    report
}

fn collect_json_ld_node(val: &Value, report: &mut SchemaOrgReport) {
    match val {
        Value::Array(items) => {
            for item in items {
                collect_json_ld_node(item, report);
            }
        }
        Value::Object(map) => {
            if let Some(graph) = map.get("@graph") {
                collect_json_ld_node(graph, report);
            }
            if let Some(t) = map.get("@type") {
                collect_types(t, report);
            }
            if report.date_published.is_none()
                && let Some(dp) = map.get("datePublished").and_then(Value::as_str)
            {
                report.date_published = Some(dp.to_string());
            }
            if report.date_modified.is_none()
                && let Some(dm) = map.get("dateModified").and_then(Value::as_str)
            {
                report.date_modified = Some(dm.to_string());
            }
            if let Some(author) = map.get("author") {
                collect_authors(author, &mut report.authors);
            }
        }
        _ => {}
    }
}

fn collect_types(val: &Value, report: &mut SchemaOrgReport) {
    match val {
        Value::String(s) => push_type(s, report),
        Value::Array(arr) => {
            for item in arr {
                if let Some(s) = item.as_str() {
                    push_type(s, report);
                }
            }
        }
        _ => {}
    }
}

fn push_type(t: &str, report: &mut SchemaOrgReport) {
    if !report.types.iter().any(|x| x == t) {
        report.types.push(t.to_string());
    }
    match t {
        "FAQPage" => report.has_faq_schema = true,
        "HowTo" => report.has_howto_schema = true,
        "QAPage" => report.has_qa_schema = true,
        _ => {}
    }
}

fn collect_authors(val: &Value, out: &mut Vec<String>) {
    match val {
        Value::String(s) if !s.trim().is_empty() => {
            if !out.iter().any(|x| x == s) {
                out.push(s.to_string());
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_authors(item, out);
            }
        }
        Value::Object(map) => {
            if let Some(name) = map.get("name").and_then(Value::as_str)
                && !name.trim().is_empty()
                && !out.iter().any(|x| x == name)
            {
                out.push(name.to_string());
            }
        }
        _ => {}
    }
}

fn extract_question_headings(sel: &Selector) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(elements) = sel.css("h1, h2, h3, h4, h5, h6") else {
        return out;
    };
    for el in elements {
        let text = el.text().trim().to_string();
        if text.is_empty() {
            continue;
        }
        let lower = text.to_ascii_lowercase();
        let is_question = text.ends_with('?')
            || lower.starts_with("what ")
            || lower.starts_with("how ")
            || lower.starts_with("why ")
            || lower.starts_with("when ")
            || lower.starts_with("where ")
            || lower.starts_with("who ")
            || lower.starts_with("can ")
            || lower.starts_with("does ")
            || lower.starts_with("is ");
        if is_question {
            out.push(text);
        }
    }
    out
}

fn extract_keywords(sel: &Selector) -> Vec<String> {
    let Ok(elements) = sel.css("meta[name='keywords']") else {
        return Vec::new();
    };
    for el in elements {
        if let Some(content) = el.attr("content") {
            return content
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
    }
    Vec::new()
}

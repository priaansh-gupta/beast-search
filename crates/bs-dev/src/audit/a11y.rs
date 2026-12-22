#![forbid(unsafe_code)]
//! Static HTML accessibility checks (`--a11y`).
//!
//! Zero headless browser required. Checks:
//! - Missing `alt` attribute on `<img>`
//! - Heading level skips (e.g. `<h1>` -> `<h3>`)
//! - Unlabeled form inputs (`<input>`, `<select>`, `<textarea>`)
//! - Missing `<html lang="...">`
//! - Duplicate element `id` attributes

use std::collections::{BTreeMap, BTreeSet};

use bs_extract::Selector;
use serde::{Deserialize, Serialize};

/// Static accessibility check category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum A11yIssueKind {
    MissingImgAlt,
    HeadingLevelSkip,
    UnlabeledFormInput,
    MissingHtmlLang,
    DuplicateId,
}

/// Single static accessibility finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct A11yFinding {
    /// Finding kind.
    pub kind: A11yIssueKind,
    /// Element or selector summary.
    pub element: String,
    /// Human-readable description and fix guidance.
    pub message: String,
}

/// Summary report from static HTML accessibility evaluation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct A11yReport {
    /// Whether `<html lang="...">` is present and non-empty.
    pub has_html_lang: bool,
    /// Number of `<img>` tags missing an `alt` attribute.
    pub missing_alt_count: usize,
    /// Number of heading level skips (e.g. `h1` -> `h3`).
    pub heading_skip_count: usize,
    /// Number of unlabeled form controls.
    pub unlabeled_input_count: usize,
    /// Duplicate `id` values found in the document.
    pub duplicate_ids: Vec<String>,
    /// Detailed findings list.
    pub findings: Vec<A11yFinding>,
}

impl A11yReport {
    /// Returns `true` when zero accessibility issues were found.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }
}

/// Runs all static HTML accessibility checks on a parsed document.
#[must_use]
pub fn check_a11y(sel: &Selector) -> A11yReport {
    let mut report = A11yReport::default();

    // 1. Missing <html lang>
    let has_lang = sel.css("html").is_ok_and(|els| {
        els.into_iter()
            .any(|el| el.attr("lang").is_some_and(|v| !v.trim().is_empty()))
    });
    report.has_html_lang = has_lang;
    if !has_lang {
        report.findings.push(A11yFinding {
            kind: A11yIssueKind::MissingHtmlLang,
            element: "<html>".to_string(),
            message: "Missing non-empty lang attribute on <html> element.".to_string(),
        });
    }

    // 2. Missing alt on <img>
    if let Ok(imgs) = sel.css("img") {
        for img in imgs {
            if img.attr("alt").is_none() {
                report.missing_alt_count += 1;
                let src = img.attr("src").unwrap_or("<no src>");
                report.findings.push(A11yFinding {
                    kind: A11yIssueKind::MissingImgAlt,
                    element: format!("img[src='{src}']"),
                    message: "Image is missing an alt attribute.".to_string(),
                });
            }
        }
    }

    // 3. Heading level skips (h1 -> h3, etc.)
    if let Ok(headings) = sel.css("h1, h2, h3, h4, h5, h6") {
        let mut prev_level: Option<u8> = None;
        for h in headings {
            let level = heading_level(h.tag());
            if let (Some(prev), Some(curr)) = (prev_level, level)
                && curr > prev + 1
            {
                report.heading_skip_count += 1;
                report.findings.push(A11yFinding {
                    kind: A11yIssueKind::HeadingLevelSkip,
                    element: format!("h{curr}"),
                    message: format!(
                        "Heading level skipped from <h{prev}> to <h{curr}> ('{}').",
                        h.text().trim()
                    ),
                });
            }
            if level.is_some() {
                prev_level = level;
            }
        }
    }

    // 4. Unlabeled form inputs
    let mut label_for_ids: BTreeSet<String> = BTreeSet::new();
    if let Ok(labels) = sel.css("label[for]") {
        for lbl in labels {
            if let Some(for_id) = lbl.attr("for").map(str::trim)
                && !for_id.is_empty()
            {
                label_for_ids.insert(for_id.to_string());
            }
        }
    }
    let wrapped_control_ids: BTreeSet<String> = sel
        .css("label input[id], label select[id], label textarea[id]")
        .map(|els| {
            els.into_iter()
                .filter_map(|el| el.attr("id").map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    if let Ok(controls) = sel.css("input, select, textarea") {
        for ctrl in controls {
            let tag = ctrl.tag().to_ascii_lowercase();
            if tag == "input" {
                let kind = ctrl
                    .attr("type")
                    .unwrap_or("text")
                    .trim()
                    .to_ascii_lowercase();
                if matches!(
                    kind.as_str(),
                    "hidden" | "submit" | "reset" | "button" | "image"
                ) {
                    continue;
                }
            }
            let has_aria_label = ctrl
                .attr("aria-label")
                .is_some_and(|v| !v.trim().is_empty());
            let has_aria_labelledby = ctrl
                .attr("aria-labelledby")
                .is_some_and(|v| !v.trim().is_empty());
            let has_title = ctrl.attr("title").is_some_and(|v| !v.trim().is_empty());
            let id_opt = ctrl.attr("id").map(str::trim).filter(|s| !s.is_empty());
            let has_label_for = id_opt.is_some_and(|id| label_for_ids.contains(id));
            let is_wrapped = id_opt.is_some_and(|id| wrapped_control_ids.contains(id));

            if !(has_aria_label || has_aria_labelledby || has_title || has_label_for || is_wrapped)
            {
                report.unlabeled_input_count += 1;
                let name = ctrl.attr("name").or(id_opt).unwrap_or("<unnamed>");
                report.findings.push(A11yFinding {
                    kind: A11yIssueKind::UnlabeledFormInput,
                    element: format!("{tag}[name='{name}']"),
                    message: format!("Form control <{tag}> has no associated label or aria-label."),
                });
            }
        }
    }

    // 5. Duplicate element IDs
    let mut id_counts: BTreeMap<String, usize> = BTreeMap::new();
    if let Ok(els) = sel.css("[id]") {
        for el in els {
            if let Some(id) = el.attr("id").map(str::trim)
                && !id.is_empty()
            {
                *id_counts.entry(id.to_string()).or_insert(0) += 1;
            }
        }
    }
    for (id, count) in id_counts {
        if count > 1 {
            report.duplicate_ids.push(id.clone());
            report.findings.push(A11yFinding {
                kind: A11yIssueKind::DuplicateId,
                element: format!("#{id}"),
                message: format!("Duplicate element id '{id}' appears {count} times."),
            });
        }
    }

    report
}

fn heading_level(tag: &str) -> Option<u8> {
    match tag.to_ascii_lowercase().as_str() {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        "h4" => Some(4),
        "h5" => Some(5),
        "h6" => Some(6),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_html_passes_a11y_checks() {
        let html = r#"
            <html lang="en"><body>
                <h1>Title</h1>
                <h2>Section</h2>
                <img src="/logo.png" alt="Logo">
                <label for="email">Email</label>
                <input id="email" type="email">
                <input type="hidden" name="csrf" value="abc">
                <input type="text" aria-label="Search">
            </body></html>
        "#;
        let sel = Selector::parse_bytes(html.as_bytes(), "https://example.com/", None);
        let report = check_a11y(&sel);
        assert!(report.is_clean(), "expected clean report: {report:?}");
        assert!(report.has_html_lang);
    }

    #[test]
    fn detects_all_five_static_a11y_issues() {
        let html = r#"
            <html><body>
                <h1>Main</h1>
                <h3>Skipped</h3>
                <img src="/hero.jpg">
                <input name="q" type="text">
                <div id="dup"></div>
                <span id="dup"></span>
            </body></html>
        "#;
        let sel = Selector::parse_bytes(html.as_bytes(), "https://example.com/", None);
        let report = check_a11y(&sel);
        assert!(!report.has_html_lang);
        assert_eq!(report.missing_alt_count, 1);
        assert_eq!(report.heading_skip_count, 1);
        assert_eq!(report.unlabeled_input_count, 1);
        assert_eq!(report.duplicate_ids, vec!["dup"]);
        assert_eq!(report.findings.len(), 5);
    }
}
